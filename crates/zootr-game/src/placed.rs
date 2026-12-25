//! What each map places, read from its banc files: every placement with its
//! pose and what it exists by, and the few facts of one a warp, a plan or a
//! drawn map asks for.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;
use zootr_raw::placement::{list, vec3};
pub use zootr_raw::{maps::*, placement::LABEL, pose::*};

use crate::checks::{self, GYAML, actors, banc_area, banc_files, hash_of, load_banc, str_field};
use crate::known::{ActorName, AreaName, MapName, actor, field};
use crate::world::{Presence, presence_of};

/// Each map that places `actor`, a name or a placement hash, with its first
/// placement there. Maps are named by banc file: a `_Static` file
/// is the map without that suffix.
pub fn placements(romfs: &Romfs, actor: &str) -> Result<BTreeMap<MapName, Placement>> {
    let hash = actor.parse::<u64>().ok();
    first_where(romfs, |a| {
        str_field(a, GYAML) == Some(actor) || hash.is_some() && hash_of(a) == hash
    })
}

/// Each map with an `EventRequestActor` that starts `event`, with its
/// placement.
pub fn requested(romfs: &Romfs, event: &str) -> Result<BTreeMap<MapName, Placement>> {
    first_where(romfs, |a| {
        let dynamic = a.look(checks::DYNAMIC);
        str_field(a, GYAML) == Some(REQUEST)
            && dynamic.and_then(|d| str_field(d, field::REQUEST_EVENT_NAME)) == Some(event)
    })
}

/// The actor that starts an event its placement names.
const REQUEST: &ActorName = actor::EVENT_REQUEST_ACTOR;

/// Each map with a placement `pick` takes, with the first one.
fn first_where(
    romfs: &Romfs,
    pick: impl Fn(&Byml) -> bool,
) -> Result<BTreeMap<MapName, Placement>> {
    let mut found = BTreeMap::new();
    for rel in banc_files(romfs)? {
        let doc = load_banc(romfs, &rel)?;
        if let Some(a) = actors(&doc.root)?.iter().find(|a| pick(a)) {
            found
                .entry(MapName::of(map_of(&rel)))
                .or_insert_with(|| Placement::read(a));
        }
    }
    Ok(found)
}

/// One placement: its actor's name, its instance hash, its pose and the
/// flag it exists by.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub name: String,
    pub hash: Option<u64>,
    /// The `Name` it carries apart from its actor's, like a sign's
    /// `GoronCity_000`.
    pub label: Option<String>,
    pub pose: Pose,
    /// `None` when it's always there.
    pub presence: Option<Presence>,
}

impl Placement {
    /// The placement the banc entry `a` is.
    fn read(a: &Byml) -> Self {
        Self {
            name: str_field(a, GYAML).unwrap_or_default().to_owned(),
            hash: hash_of(a),
            label: str_field(a, LABEL).map(str::to_owned),
            pose: pose_of(a),
            presence: presence_of(a),
        }
    }
}

/// Every placement of the banc files `keep` picks, by map. A placement in
/// both of a map's files keeps the first.
pub fn placed_by_map(
    romfs: &Romfs,
    keep: impl Fn(&str) -> bool,
) -> Result<BTreeMap<MapName, Vec<Placement>>> {
    let mut found: BTreeMap<MapName, Vec<Placement>> = BTreeMap::new();
    let files = banc_files(romfs)?;
    let mut seen = HashSet::new();
    for rel in files.iter().filter(|rel| keep(rel)) {
        let map = map_of(rel);
        let doc = load_banc(romfs, rel)?;
        let new: Vec<_> = (actors(&doc.root)?.iter())
            .filter(|a| hash_of(a).is_none_or(|h| seen.insert((map, h))))
            .map(Placement::read)
            .collect();
        if !new.is_empty() {
            found.entry(MapName::of(map)).or_default().extend(new);
        }
    }
    Ok(found)
}

/// The placements the placement `hash` in `map` links to, by links of
/// the name `named` if one is given.
pub fn linked(romfs: &Romfs, map: &MapName, hash: u64, named: Option<&str>) -> Result<Vec<u64>> {
    for doc in docs_of(romfs, map)? {
        let doc = doc?;
        let Some(actor) = actors(&doc.root)?.iter().find(|a| hash_of(a) == Some(hash)) else {
            continue;
        };
        let to = |link: &Byml| match named {
            Some(want) if str_field(link, "Name") != Some(want) => None,
            _ => checks::dst(link),
        };
        return Ok(checks::links(actor).iter().filter_map(to).collect());
    }
    Ok(vec![])
}

/// The dungeon room each placement of `map` names, by hash, for those
/// that name one (`DefaultDungeonRoomIndex`).
pub fn rooms_in(romfs: &Romfs, map: &MapName) -> Result<HashMap<u64, u32>> {
    let mut rooms = HashMap::new();
    for doc in docs_of(romfs, map)? {
        let doc = doc?;
        let named = actors(&doc.root)?
            .iter()
            .filter_map(|a| Some((hash_of(a)?, checks::room_of(a)?)));
        rooms.extend(named);
    }
    Ok(rooms)
}

/// The Song of Time blocks of `map` by hash, each with whether it stands
/// from the start: its sign's (the sign whose `Links` name it)
/// `isDefaultActive`, true unless the sign says false. The song flips a
/// sign, so a block that stands clears and a hidden one appears; a swap
/// pair's signs link each other as well as their blocks.
pub fn song_blocks(romfs: &Romfs, map: &MapName) -> Result<HashMap<u64, bool>> {
    let (mut signed, mut blocks) = (HashMap::new(), HashSet::new());
    for doc in docs_of(romfs, map)? {
        let doc = doc?;
        for a in actors(&doc.root)? {
            let name = str_field(a, GYAML).unwrap_or_default();
            if name.contains(field::SONG_OF_TIME_BLOCK.get()) {
                blocks.extend(hash_of(a));
            }
            if name != actor::OBJ_SONG_OF_TIME_SIGN_A_01.get() {
                continue;
            }
            let dynamic = a.look(checks::DYNAMIC);
            let active = dynamic
                .and_then(|d| d.flag(field::IS_DEFAULT_ACTIVE))
                .unwrap_or(true);
            signed.extend(checks::linked(a).map(|h| (h, active)));
        }
    }
    signed.retain(|h, _| blocks.contains(h));
    Ok(signed)
}

/// The gold skulltulas of `map` that pop out of what hides them (a tree
/// Link rolls into, a soil he drops bugs on) and drop to the floor, by
/// hash.
pub fn pops_out(romfs: &Romfs, map: &MapName) -> Result<HashSet<u64>> {
    let mut out = HashSet::new();
    for doc in docs_of(romfs, map)? {
        let doc = doc?;
        let pops = |a: &&Byml| {
            let dynamic = a.look(checks::DYNAMIC)?;
            dynamic.flag(field::ENEMY_SKULLTULA_GOLD_APPEAR_POP_OUT)
        };
        let popped = actors(&doc.root)?.iter().filter(|a| pops(a) == Some(true));
        out.extend(popped.filter_map(hash_of));
    }
    Ok(out)
}

/// The half of `map` whose placements stay put, in folder `area`.
pub fn static_file(area: &AreaName, map: &MapName) -> String {
    zootr_raw::maps::static_file(area, map)
}

/// The half of `map` whose placements come and go, in folder `area`.
pub fn dynamic_file(area: &AreaName, map: &MapName) -> String {
    zootr_raw::maps::dynamic_file(area, map)
}

/// The area `map` is in by the game's files, the folder they're in: Kokiri
/// Forest's for either age's map of it. A map the game doesn't have is an
/// error. `zootr_logic`'s `entrances::shared_area` goes by the name alone.
pub fn area_of(romfs: &Romfs, map: &MapName) -> Result<AreaName> {
    let files = files_of(romfs, map)?;
    let area = files.first().and_then(|rel| banc_area(rel));
    area.map(AreaName::of)
        .with_context(|| format!("no map {map}"))
}

/// Every placement of `map`.
pub fn placements_in(romfs: &Romfs, map: &MapName) -> Result<Vec<Placement>> {
    let mut found = placed_by_map(romfs, |rel| map_of(rel) == map)?;
    Ok(found.remove(map).unwrap_or_default())
}

/// Each map of `area` with the pose of every actor it places, by instance
/// hash.
pub fn poses_in(romfs: &Romfs, area: &AreaName) -> Result<BTreeMap<MapName, HashMap<u64, Pose>>> {
    let found = placed_by_map(romfs, |rel| banc_area(rel) == Some(area.get()))?;
    Ok(found
        .into_iter()
        .map(|(map, placed)| {
            let poses = placed.into_iter().filter_map(|p| Some((p.hash?, p.pose)));
            (map, poses.collect())
        })
        .collect())
}

/// Where each placement of any of `actors` stands in `area`'s maps, by map.
pub fn spots_in(
    romfs: &Romfs,
    area: &AreaName,
    actors: &[&ActorName],
) -> Result<BTreeMap<MapName, Vec<[f32; 3]>>> {
    spots_where(romfs, area, |p| actors.iter().any(|a| **a == p.name))
}

/// Where each placement `keep` keeps stands in `area`'s maps, by map.
pub fn spots_where(
    romfs: &Romfs,
    area: &AreaName,
    keep: impl Fn(&Placement) -> bool,
) -> Result<BTreeMap<MapName, Vec<[f32; 3]>>> {
    let found = placed_by_map(romfs, |rel| banc_area(rel) == Some(area.get()))?;
    Ok(found
        .into_iter()
        .map(|(map, placed)| {
            let of = placed.into_iter().filter(|p| keep(p));
            (map, of.map(|p| p.pose.at).collect())
        })
        .collect())
}

/// Every named placement of `map` with a hash, by actor, then label, then
/// hash: each one its own warp, since a warp by actor name takes the first
/// (the maintainer, 2026-11-15: Goron City's signs were one entry).
pub fn actors_in(romfs: &Romfs, map: &MapName) -> Result<Vec<Placement>> {
    let mut found: Vec<Placement> = placements_in(romfs, map)?
        .into_iter()
        .filter(|p| !p.name.is_empty() && p.hash.is_some())
        .collect();
    found.sort_by(|a, b| (&a.name, &a.label, a.hash).cmp(&(&b.name, &b.label, b.hash)));
    Ok(found)
}

/// Where a flag moves a placement: the game moves its whole group at once,
/// like the Spirit Temple's platform with the targets round it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shift {
    /// The flag that moves it once set.
    pub flag: String,
    /// How far it goes, from where the map places it.
    pub by: [f32; 3],
}

/// Each placement of `map` a flag moves, by hash: one in a group the map's
/// file ties to a yes-or-no flag. A group tied to a number (the Water
/// Temple's water) has more than two stops and isn't here.
pub fn shifts_in(romfs: &Romfs, map: &MapName) -> Result<HashMap<u64, Shift>> {
    let mut found = HashMap::new();
    for doc in docs_of(romfs, map)? {
        let doc = doc?;
        let groups = shifts(&doc.root);
        if groups.is_empty() {
            continue;
        }
        let moved = |a: &Byml| {
            let group = a.look("Phive")?.look("Placement")?.look("GroupGUID")?;
            let group = groups.get(&group.as_int::<u64>().ok()?)?;
            Some((hash_of(a)?, group.clone()))
        };
        found.extend(actors(&doc.root)?.iter().filter_map(moved));
    }
    Ok(found)
}

/// Each group of the map `root` a yes-or-no flag moves, by its id: from its
/// first stop to its second.
fn shifts(root: &Byml) -> HashMap<u64, Shift> {
    let id = |of: &Byml, key: &str| of.look(key)?.as_int::<u64>().ok();
    let flags: HashMap<u64, &str> = (list(root, "PlgGdTable").iter())
        .filter(|row| str_field(row, "GameDataType") == Some("Bool"))
        .filter_map(|row| {
            let flag = str_field(row, "GameDataPath")?.rsplit('?').next()?;
            Some((id(row, "PlgGuid")?, flag))
        })
        .collect();
    let groups = root.look("PhiveHeader").map(|h| list(h, "PlacementGroups"));
    (groups.unwrap_or_default().iter())
        .filter_map(|group| {
            let guid = id(group, "GroupGUID")?;
            let stops = list(group.look("TypeData")?, "Transforms");
            let stop = |i: usize| vec3(stops.get(i)?, "Trans");
            let (from, to) = (stop(0)?, stop(1)?);
            let moved = Shift {
                flag: (*flags.get(&guid)?).to_owned(),
                by: std::array::from_fn(|k| to[k] - from[k]),
            };
            Some((guid, moved))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::game::{dev_dump, dev_dump_maps};
    use crate::known::{area, flag, map};

    #[test]
    fn kakarikos_tree_skulltula_pops_out_and_the_watchtowers_does_not() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let popped = pops_out(&romfs, map::KAKARIKO_VILLAGE_CHILD).unwrap();
        assert!(popped.contains(&Check::KakGSTree.hash()), "{popped:?}");
        assert!(
            !popped.contains(&Check::KakGSWatchtower.hash()),
            "{popped:?}"
        );
    }

    #[test]
    fn a_flag_lowers_the_spirit_temples_platform() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let moved = shifts_in(&romfs, map::SPIRIT_TEMPLE).unwrap();
        let lift = flag::SPIRIT_TEMPLE_ROOM31_LIFT_ON.get();
        let down: Vec<_> = moved.values().filter(|m| m.flag == lift).collect();
        // The platform and the four targets round it, at least.
        assert!(down.len() >= 5, "{down:?}");
        assert!(
            down.iter().all(|m| (m.by[1] + 19.2).abs() < 0.05),
            "{down:?}"
        );
    }

    #[test]
    fn a_banc_file_names_its_map() {
        needs_names!();
        let at = |rel: &str| map_of(rel).to_owned();
        assert_eq!(
            at(&static_file(area::KOKIRI_FOREST, map::KOKIRI_FOREST_CHILD)),
            map::KOKIRI_FOREST_CHILD
        );
        assert_eq!(
            at(&dynamic_file(area::HYRULE_CASTLE, map::HYRULE_CASTLE)),
            map::HYRULE_CASTLE
        );
    }

    #[test]
    fn a_maps_files_are_its_own_and_a_made_up_map_has_none() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let forest = map::KOKIRI_FOREST_CHILD.get();
        let files = files_of(&romfs, forest).unwrap();
        assert!(!files.is_empty());
        assert!(files.iter().all(|rel| map_of(rel) == forest), "{files:?}");
        assert_eq!(docs_of(&romfs, forest).unwrap().count(), files.len());
        assert!(files_of(&romfs, "FakeHill_Child").unwrap().is_empty());
    }

    #[test]
    fn a_map_names_its_age_when_it_has_one() {
        needs_names!();
        assert_eq!(era(map::KOKIRI_FOREST_CHILD), Some(true));
        assert_eq!(era(map::KAKARIKO_VILLAGE_ADULT), Some(false));
        assert_eq!(era(map::HYRULE_CASTLE), None);
    }

    #[test]
    fn a_folders_actors_are_found_by_hash_in_each_map() {
        let Some((_dir, romfs)) = dev_dump_maps("placed-castle", &[area::HYRULE_CASTLE]) else {
            return;
        };
        let zelda = actor::NPC_HYLIA_ZELDA_CHILD;
        let maps = poses_in(&romfs, area::HYRULE_CASTLE).unwrap();
        let poses = &maps[map::HYRULE_CASTLE];
        let shown = [5.1, 127.8, -256.5];
        let at = |p: &Pose| p.at.iter().zip(shown).all(|(a, b)| (a - b).abs() < 0.1);
        assert!(poses.values().any(at));
        let found = placements(&romfs, zelda).unwrap();
        let placed = found[map::HYRULE_CASTLE].pose;
        assert!(poses.values().any(|p| *p == placed));
        assert!(
            poses_in(&romfs, &AreaName::of("Nowhere"))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn an_actor_is_found_by_its_placement_hash() {
        let areas = [area::BOTTOM_OF_THE_WELL, area::HYRULE_CASTLE];
        let Some((_dir, romfs)) = dev_dump_maps("placed-hash", &areas) else {
            return;
        };
        // The Bottom of the Well's Blue Rupee chest.
        let found = placements(&romfs, "631709185320708287").unwrap();
        assert_eq!(found.keys().collect::<Vec<_>>(), [map::BOTTOM_OF_THE_WELL]);
        assert!(placements(&romfs, "1").unwrap().is_empty());
    }

    #[test]
    fn a_map_lists_each_placement_of_an_actor_apart() {
        let Some(romfs) = dev_dump() else { return };
        let city = actors_in(&romfs, map::GORON_CITY_CHILD).unwrap();
        let signs: Vec<_> = (city.iter())
            .filter(|p| p.name == actor::OBJ_SIGN_BOARD_A_01)
            .collect();
        assert!(signs.len() > 1, "{signs:?}");
        let hole = signs
            .iter()
            .find(|p| p.label.as_deref() == Some(field::GORON_CITY_000));
        assert_eq!(hole.unwrap().hash, Some(Check::GCNearLostWoodsSign2.hash()));
        assert!(
            actors_in(&romfs, &MapName::of("FakeHill_Child"))
                .unwrap()
                .is_empty()
        );
    }

    /// A block's start is its sign's: the Ice Cavern's sign starts its
    /// steps hidden; the Fire Temple's swap pair stands one and hides the
    /// other, and the signs it links are no blocks.
    #[test]
    fn a_song_of_time_block_starts_as_its_sign_says() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let ice = song_blocks(&romfs, map::ICE_CAVERN).unwrap();
        assert_eq!(ice.len(), 3);
        assert!(ice.values().all(|stands| !stands), "{ice:?}");
        let fire = song_blocks(&romfs, map::FIRE_TEMPLE).unwrap();
        assert_eq!(
            fire.get(&oot_api::Placement::FireTempleLavaRoomUpperTimeBlock.hash()),
            Some(&true)
        );
        assert_eq!(
            fire.get(&oot_api::Placement::FireTempleLavaRoomLowerTimeBlock.hash()),
            Some(&false)
        );
        assert_eq!(
            fire.get(&oot_api::Placement::FireTempleFlameMazeTimeBlock.hash()),
            Some(&true)
        );
        assert!(
            !fire.contains_key(&oot_api::Placement::FireTempleLavaRoomTimeSign.hash()),
            "a sign"
        );
    }
}

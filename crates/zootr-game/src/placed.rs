//! What each map places, read from its banc files: every placement with its
//! pose and what it exists by, and the few facts of one a warp, a plan or a
//! drawn map asks for.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, Fields, paths};
use ounce_romfs::Romfs;

use crate::checks::{
    self, GYAML, actors, banc_area, banc_files, hash_of, load_banc, str_field, vec3,
};
use crate::known::{ActorName, actor, field};
use crate::world::{Presence, presence_of};

/// Where a placed actor stands, its `Rotate` angles in radians, and its
/// `Scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: [f32; 3],
    pub rotate: [f32; 3],
    pub scale: [f32; 3],
}

/// Each map that places `actor`, a name or a placement hash, with its first
/// placement there. Maps are named by banc file: a `_Static` file
/// is the map without that suffix.
pub fn placements(romfs: &Romfs, actor: &str) -> Result<BTreeMap<String, Pose>> {
    let hash = actor.parse::<u64>().ok();
    let found = first_where(romfs, |a| {
        str_field(a, GYAML) == Some(actor) || hash.is_some() && hash_of(a) == hash
    })?;
    Ok(found
        .into_iter()
        .map(|(map, (_, pose))| (map, pose))
        .collect())
}

/// Each map with an `EventRequestActor` that starts `event`, with its
/// placement hash and pose.
pub fn requested(romfs: &Romfs, event: &str) -> Result<BTreeMap<String, (Option<u64>, Pose)>> {
    first_where(romfs, |a| {
        let dynamic = a.look(checks::DYNAMIC);
        str_field(a, GYAML) == Some(REQUEST)
            && dynamic.and_then(|d| str_field(d, field::REQUEST_EVENT_NAME)) == Some(event)
    })
}

/// The actor that starts an event its placement names.
const REQUEST: &ActorName = actor::EVENT_REQUEST_ACTOR;

/// Each map with a placement `pick` takes, with the first one's hash and
/// pose.
fn first_where(
    romfs: &Romfs,
    pick: impl Fn(&Byml) -> bool,
) -> Result<BTreeMap<String, (Option<u64>, Pose)>> {
    let mut found = BTreeMap::new();
    for rel in banc_files(romfs)? {
        let doc = load_banc(romfs, &rel)?;
        if let Some(a) = actors(&doc.root)?.iter().find(|a| pick(a)) {
            found
                .entry(map_of(&rel).to_owned())
                .or_insert((hash_of(a), pose_of(a)));
        }
    }
    Ok(found)
}

/// Where the placement `actor` stands. A turn it leaves out is none, and
/// a scale it leaves out is its own size.
pub fn pose_of(actor: &Byml) -> Pose {
    Pose {
        at: vec3(actor, "Translate").unwrap_or_default(),
        rotate: vec3(actor, "Rotate").unwrap_or_default(),
        scale: vec3(actor, "Scale").unwrap_or([1.0; 3]),
    }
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

/// Every placement of the banc files `keep` picks, by map. A placement in
/// both of a map's files keeps the first.
pub fn placed_by_map(
    romfs: &Romfs,
    keep: impl Fn(&str) -> bool,
) -> Result<BTreeMap<String, Vec<Placement>>> {
    let mut found: BTreeMap<String, Vec<Placement>> = BTreeMap::new();
    let mut seen = HashSet::new();
    for rel in banc_files(romfs)?.iter().filter(|rel| keep(rel)) {
        let map = map_of(rel);
        let doc = load_banc(romfs, rel)?;
        for a in actors(&doc.root)? {
            let hash = hash_of(a);
            if hash.is_none_or(|h| seen.insert((map.to_owned(), h))) {
                found.entry(map.to_owned()).or_default().push(Placement {
                    name: str_field(a, GYAML).unwrap_or_default().to_owned(),
                    hash,
                    label: str_field(a, LABEL).map(str::to_owned),
                    pose: pose_of(a),
                    presence: presence_of(a),
                });
            }
        }
    }
    Ok(found)
}

/// The placements the placement `hash` in `map` links to, by links of
/// the name `named` if one is given.
pub fn linked(romfs: &Romfs, map: &str, hash: u64, named: Option<&str>) -> Result<Vec<u64>> {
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
pub fn rooms_in(romfs: &Romfs, map: &str) -> Result<HashMap<u64, u32>> {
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
pub fn song_blocks(romfs: &Romfs, map: &str) -> Result<HashMap<u64, bool>> {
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
pub fn pops_out(romfs: &Romfs, map: &str) -> Result<HashSet<u64>> {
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

/// The Banc folder `map` sits in, its area: Kokiri Forest's for either
/// age's map of it.
pub fn area_of(romfs: &Romfs, map: &str) -> Result<String> {
    let files = files_of(romfs, map)?;
    let area = files.first().and_then(|rel| banc_area(rel));
    Ok(area.with_context(|| format!("no map {map}"))?.to_owned())
}

/// Every placement of `map`.
pub fn placements_in(romfs: &Romfs, map: &str) -> Result<Vec<Placement>> {
    let mut found = placed_by_map(romfs, |rel| map_of(rel) == map)?;
    Ok(found.remove(map).unwrap_or_default())
}

/// Each map of the Banc folder `area` with the pose of every actor it
/// places, by instance hash.
pub fn poses_in(romfs: &Romfs, area: &str) -> Result<BTreeMap<String, HashMap<u64, Pose>>> {
    let found = placed_by_map(romfs, |rel| banc_area(rel) == Some(area))?;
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
    area: &str,
    actors: &[&ActorName],
) -> Result<BTreeMap<String, Vec<[f32; 3]>>> {
    spots_where(romfs, area, |p| actors.iter().any(|a| **a == p.name))
}

/// Where each placement `keep` keeps stands in `area`'s maps, by map.
pub fn spots_where(
    romfs: &Romfs,
    area: &str,
    keep: impl Fn(&Placement) -> bool,
) -> Result<BTreeMap<String, Vec<[f32; 3]>>> {
    let found = placed_by_map(romfs, |rel| banc_area(rel) == Some(area))?;
    Ok(found
        .into_iter()
        .map(|(map, placed)| {
            let of = placed.into_iter().filter(|p| keep(p));
            (map, of.map(|p| p.pose.at).collect())
        })
        .collect())
}

/// A placement's own name field.
pub const LABEL: &str = "Name";

/// Every named placement of `map` with a hash, by actor, then label, then
/// hash: each one its own warp, since a warp by actor name takes the first
/// (the maintainer, 2026-11-15: Goron City's signs were one entry).
pub fn actors_in(romfs: &Romfs, map: &str) -> Result<Vec<Placement>> {
    let mut found: Vec<Placement> = placements_in(romfs, map)?
        .into_iter()
        .filter(|p| !p.name.is_empty() && p.hash.is_some())
        .collect();
    found.sort_by(|a, b| (&a.name, &a.label, a.hash).cmp(&(&b.name, &b.label, b.hash)));
    Ok(found)
}

/// The suffix of a map's child copy.
pub const CHILD: &str = "_Child";
/// The suffix of a map's adult copy.
pub const ADULT: &str = "_Adult";

/// Whether `map` is a child copy, an adult copy, or neither.
pub fn era(map: &str) -> Option<bool> {
    if map.ends_with(CHILD) {
        Some(true)
    } else {
        map.ends_with(ADULT).then_some(false)
    }
}

/// The map the banc file `rel` is a half of: its name less the `_Static`
/// or `_Dynamic` it ends in.
pub fn map_of(rel: &str) -> &str {
    let stem = paths::stem(rel);
    stem.rsplit_once('_').map_or(stem, |(map, _)| map)
}

/// The banc files `map` is made of, none for a map there isn't.
pub fn files_of(romfs: &Romfs, map: &str) -> Result<Vec<String>> {
    let mut files = banc_files(romfs)?;
    files.retain(|rel| map_of(rel) == map);
    Ok(files)
}

/// The docs of [`files_of`], each read as it's reached.
pub fn docs_of(romfs: &Romfs, map: &str) -> Result<impl Iterator<Item = Result<BymlDoc>>> {
    let files = files_of(romfs, map)?;
    Ok(files.into_iter().map(move |rel| load_banc(romfs, &rel)))
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::map;

    #[test]
    fn kakarikos_tree_skulltula_pops_out_and_the_watchtowers_does_not() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let popped = pops_out(&romfs, map::KAKARIKO_VILLAGE_CHILD.get()).unwrap();
        assert!(popped.contains(&Check::KakGSTree.hash()), "{popped:?}");
        assert!(
            !popped.contains(&Check::KakGSWatchtower.hash()),
            "{popped:?}"
        );
    }

    #[test]
    fn a_banc_file_names_its_map() {
        needs_names!();
        let at = |rel: &str| map_of(rel).to_owned();
        assert_eq!(
            at(&format!(
                "Banc/{}/{}_Static.bcett.byml.zs",
                map::KOKIRI_FOREST,
                map::KOKIRI_FOREST_CHILD
            )),
            map::KOKIRI_FOREST_CHILD
        );
        assert_eq!(
            at(&format!(
                "Banc/{}/{}_Dynamic.bcett.byml.zs",
                map::HYRULE_CASTLE,
                map::HYRULE_CASTLE
            )),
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
        let Some(romfs) = dev_dump() else { return };
        let zelda = actor::NPC_HYLIA_ZELDA_CHILD;
        let maps = poses_in(&romfs, map::HYRULE_CASTLE).unwrap();
        let poses = &maps[map::HYRULE_CASTLE.get()];
        let shown = [5.1, 127.8, -256.5];
        let at = |p: &Pose| p.at.iter().zip(shown).all(|(a, b)| (a - b).abs() < 0.1);
        assert!(poses.values().any(at));
        let found = placements(&romfs, zelda).unwrap();
        assert!(
            poses
                .values()
                .any(|p| *p == found[map::HYRULE_CASTLE.get()])
        );
        assert!(poses_in(&romfs, "Nowhere").unwrap().is_empty());
    }

    #[test]
    fn an_actor_is_found_by_its_placement_hash() {
        let Some(romfs) = dev_dump() else { return };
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
        assert!(actors_in(&romfs, "Nowhere").unwrap().is_empty());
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

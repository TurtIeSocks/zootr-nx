//! What a derive reads from the game: its scope's maps, and every check
//! with its name in words.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result};
use ounce_formats::par_join;
use ounce_romfs::Romfs;

use super::ride;
use super::tuning::SHUTTER;
use zootr_game::checks::{ItemCheck, banc_area, banc_files};
use zootr_game::gamedata::GameData;
use zootr_game::known::MapName;
use zootr_game::per_dump::PerDump;
use zootr_game::world::Exit;
use zootr_ids::dungeon::Dungeon;
use zootr_logic::gates::{self, Gate};
use zootr_logic::rules::rooms::{Place, folder, place_of, tree};

/// What one derive covers: a dungeon's maps, or an overworld area's.
pub struct Scope {
    /// Its node, which names its folder and its confirmed files.
    pub node: String,
    pub label: String,
    /// Its maps, each with the room its placements seed when the game
    /// numbers none there: an overworld map is one room.
    pub maps: Vec<(MapName, Option<u32>)>,
    /// Its boss's map, whose exit the rule files add.
    pub boss: Option<MapName>,
}

impl Scope {
    /// `dungeon`'s own maps, by either age, never its boss's: the game
    /// numbers their rooms.
    pub fn dungeon(romfs: &Romfs, dungeon: Dungeon) -> Result<Self> {
        let node = dungeon.name().get();
        let boss = dungeon.boss().copied();
        let maps = (map_names(romfs)?.into_iter())
            .filter(|m| m.starts_with(node) && boss.is_none_or(|b| !m.starts_with(b.get())))
            .map(|m| (m, None))
            .collect();
        Ok(Self {
            node: node.to_owned(),
            label: dungeon.label().to_owned(),
            maps,
            boss,
        })
    }

    /// A dungeon by its id (`deku-tree`), or an overworld area by its
    /// folder (`kokiri-forest`).
    pub fn of(romfs: &Romfs, id: &str) -> Result<Self> {
        if let Some(dungeon) = Dungeon::from_word(id) {
            return Self::dungeon(romfs, dungeon);
        }
        let files = banc_files(romfs)?;
        let area = (files.iter())
            .filter_map(|rel| banc_area(rel))
            .find(|a| folder(a) == id)
            .with_context(|| format!("no dungeon or area `{id}`"))?;
        Self::area(&files, area)
    }

    /// The scopes a derive is asked for, each once: every dungeon
    /// (`dungeons`) in [`Dungeon`]'s order, with `all` every overworld area
    /// after them in name order, then each of `ids` as named.
    pub fn asked(romfs: &Romfs, ids: &[String], dungeons: bool, all: bool) -> Result<Vec<Self>> {
        let mut scopes = vec![];
        if dungeons || all {
            for &dungeon in Dungeon::ALL {
                scopes.push(Self::dungeon(romfs, dungeon)?);
            }
        }
        if all {
            let files = banc_files(romfs)?;
            let folders: BTreeSet<&str> = files.iter().filter_map(|rel| banc_area(rel)).collect();
            // A dungeon's folder is its own scope, and one with no map of
            // its own (shared resources, a cutscene's stage) is no area.
            let areas = (folders.into_iter())
                .filter(|a| Dungeon::from_name(a).is_none())
                .filter(|a| files.iter().any(|rel| own_map(rel, a).is_some()));
            for area in areas {
                scopes.push(Self::area(&files, area)?);
            }
        }
        for id in ids {
            scopes.push(Self::of(romfs, id)?);
        }
        let mut seen = HashSet::new();
        scopes.retain(|s| seen.insert(s.node.clone()));
        Ok(scopes)
    }

    /// Whether it's an overworld area, whose maps are one room each.
    pub fn is_area(&self) -> bool {
        self.maps.iter().any(|(_, seed)| seed.is_some())
    }

    /// Whether its room files are written, to drive logic: a dungeon's
    /// are, and an overworld area's once its place in `places` is derived.
    /// Until then an area's derive is a report, as a drawn place's always
    /// is: its rooms are the maintainer's drawing (drawn rooms spec).
    pub fn written(&self, places: &[Place]) -> bool {
        match self.place(places) {
            Some(p) => !p.drawn && (p.derived || !self.is_area()),
            None => !self.is_area(),
        }
    }

    /// Its place in `places`: a dungeon's by its map, an area's by its
    /// maps.
    pub fn place<'p>(&self, places: &'p [Place]) -> Option<&'p Place> {
        let maps = self.maps.iter().map(|(m, _)| m.get());
        std::iter::once(self.node.as_str())
            .chain(maps)
            .find_map(|n| place_of(places, n))
    }

    /// Its place's folder under the data root. A scope no `place.toml`
    /// holds is reported only: its folder is its place word's, or its own.
    pub fn place_path(&self, places: &[Place]) -> String {
        match self.place(places) {
            Some(p) => p.path(),
            None => {
                let word = zootr_ids::vocab::Place::from_name(&self.node);
                format!(
                    "{}{}",
                    tree::AREAS,
                    word.map_or_else(|| folder(&self.node), |w| w.to_string())
                )
            }
        }
    }

    /// The overworld `area` (its Banc folder, `KokiriForest`) among the
    /// Banc `files`: each of its age maps is one room, numbered in name
    /// order. Demo maps (cutscene stages) are left out.
    fn area(files: &[String], area: &str) -> Result<Self> {
        let names: BTreeSet<&str> = (files.iter())
            .filter_map(|rel| own_map(rel, area))
            .collect();
        anyhow::ensure!(!names.is_empty(), "no maps in the area `{area}`");
        let maps = (names.into_iter().zip(1..))
            .map(|(m, n)| (MapName::of(m), Some(n)))
            .collect();
        Ok(Self {
            node: area.to_owned(),
            label: crate::derive::words(area),
            maps,
            boss: None,
        })
    }
}

/// The map Banc file `rel` places, when it's one of `area`'s own: in its
/// folder and under its name.
fn own_map<'a>(rel: &'a str, area: &str) -> Option<&'a str> {
    let map = zootr_game::placed::map_of(rel);
    (banc_area(rel) == Some(area) && map.starts_with(area)).then_some(map)
}

/// Every map the Banc files place.
fn map_names(romfs: &Romfs) -> Result<BTreeSet<MapName>> {
    let files = banc_files(romfs)?;
    Ok((files.iter())
        .map(|rel| MapName::of(zootr_game::placed::map_of(rel)))
        .collect())
}

/// The placements standing for a check in each map it's in, by its hash.
type StandIns = HashMap<u64, Vec<u64>>;

/// Every check, every pickup kind, every fairy and every shop slot
/// included whatever the settings deal, with the placements standing for
/// each shop slot. A check left out here gets no part, and logic would ask
/// for every obstacle in its map.
fn checks(romfs: &Romfs) -> Result<(Vec<ItemCheck>, StandIns)> {
    let mut checks = zootr_logic::holders::roster::all(romfs)?;
    checks.extend(zootr_edits::pickups::every(romfs)?);
    let signs = zootr_edits::signs::find(romfs)?;
    checks.extend(zootr_edits::signs::checks(&signs));
    let fairies = zootr_edits::fairies::find(romfs)?;
    checks.extend(zootr_edits::fairies::checks(&fairies));
    let slots = zootr_edits::shops::slots(romfs)?;
    checks.extend(zootr_edits::shops::checks(
        &slots,
        zootr_edits::shops::Counts::EVERY,
    ));
    let stand_ins = (slots.into_iter())
        .map(|s| (s.hash(), s.placements))
        .collect();
    Ok((checks, stand_ins))
}

/// What a derive reads of the whole game, the same for every scope: read
/// once a dump, its parts side by side.
pub(super) struct Whole {
    /// What opens each shutter, what starts each lift, and what each chest
    /// waits on.
    pub shutters: Vec<Gate>,
    pub lifts: Vec<Gate>,
    pub chest_gates: Vec<Gate>,
    /// Every check.
    pub checks: Vec<ItemCheck>,
    /// The placements standing for a check in each map it's in (a shop
    /// slot's goods in each age's), by its hash.
    stand_ins: StandIns,
    /// Each silver rupee spot's check, by its hash: the rupee it copies,
    /// which stands for it, and the rupee's puzzle number.
    copies: HashMap<u64, (u64, usize)>,
    /// The Gossip Stone each stone's spirit is called at, by its hash.
    stones: HashMap<u64, u64>,
    pub game_data: GameData,
    pub exits: BTreeSet<Exit>,
    /// What breaks each breakable holder, from the damage model.
    pub breaks: zootr_logic::damage::breaks::Words,
    /// What kills each enemy, from the damage model.
    pub kills: zootr_logic::damage::breaks::Words,
}

impl Whole {
    /// The placements standing for check `hash`: its own, else those of
    /// its shop slot, the silver rupee its spot copies, or the Gossip
    /// Stone its fairy is called at.
    pub fn placements(&self, hash: u64) -> Vec<u64> {
        if let Some((rupee, _)) = self.copies.get(&hash) {
            return vec![*rupee];
        }
        if let Some(stone) = self.stones.get(&hash) {
            return vec![*stone];
        }
        (self.stand_ins.get(&hash)).map_or_else(|| vec![hash], Vec::clone)
    }

    /// The silver rupee check `hash` stands at, with its puzzle's number.
    pub fn rupee(&self, hash: u64) -> Option<(u64, usize)> {
        self.copies.get(&hash).copied()
    }

    /// Whether check `hash` is a shop slot, sold over a counter.
    pub fn sold(&self, hash: u64) -> bool {
        self.stand_ins.contains_key(&hash)
    }

    /// The dump's, read the first time it's asked.
    pub fn of(romfs: &Romfs) -> Result<Arc<Self>> {
        static KEPT: PerDump<Arc<Whole>> = PerDump::new();
        KEPT.get(romfs, || Self::read(romfs).map(Arc::new))
    }

    fn read(romfs: &Romfs) -> Result<Self> {
        let logic = || {
            let shutters = || gates::trace_inputs(romfs, SHUTTER, &["Open"]);
            let lifts = || gates::trace_inputs(romfs, ride::LIFT, &[ride::STARTS]);
            par_join(shutters, || par_join(lifts, || gates::trace(romfs)))
        };
        let rest = || {
            let exits = || zootr_game::world::exits(romfs);
            par_join(exits, || (checks(romfs), GameData::load(romfs)))
        };
        let ((shutters, (lifts, chest_gates)), (exits, (checks, game_data))) =
            par_join(logic, rest);
        let (checks, stand_ins) = checks?;
        let copies = (zootr_edits::silver::sets(romfs)?.into_iter())
            .map(|(_, nn, h)| (zootr_edits::silver::spot_hash(h), (h, nn)))
            .collect();
        Ok(Self {
            shutters: shutters?,
            lifts: lifts?,
            chest_gates: chest_gates?,
            checks,
            stand_ins,
            copies,
            stones: zootr_edits::fairies::stones(romfs)?,
            game_data: game_data?,
            exits: exits?,
            breaks: crate::derive::breakables(romfs)?,
            kills: crate::derive::killers(romfs)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_logic::rules::rooms::areas;

    /// Each derived area's derive id: its scope's folder, the game's
    /// spelling.
    fn derived_areas() -> Vec<String> {
        let book = zootr_logic::rules::Book::load().unwrap();
        (book.places.iter())
            .filter(|p| p.derives() && p.rooms.is_none())
            .map(|p| areas::area(&p.maps[0].1))
            .collect()
    }

    /// An overworld area's derive id, drawn or not: a scope is asked for
    /// by name whatever its place, and every area moves to drawn.
    fn an_area() -> String {
        let book = zootr_logic::rules::Book::load().unwrap();
        (book.places.iter())
            .find(|p| p.rooms.is_none() && !p.maps.is_empty())
            .map(|p| areas::area(&p.maps[0].1))
            .unwrap()
    }

    /// The scopes asked for.
    fn asked(ids: &[&str], dungeons: bool, all: bool) -> Option<Vec<Scope>> {
        let romfs = zootr_game::game::dev_dump()?;
        let ids: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
        Some(Scope::asked(&romfs, &ids, dungeons, all).unwrap())
    }

    fn nodes(scopes: &[Scope]) -> Vec<&str> {
        scopes.iter().map(|s| s.node.as_str()).collect()
    }

    fn dungeon_nodes() -> Vec<&'static str> {
        Dungeon::ALL.iter().map(|d| d.name().get()).collect()
    }

    #[test]
    fn named_scopes_come_in_the_order_named() {
        needs_names!();
        let [first, second] = [Dungeon::ForestTemple, Dungeon::DekuTree];
        let area = an_area();
        let Some(scopes) = asked(&[first.word(), &area, second.word()], false, false) else {
            return;
        };
        let nodes = nodes(&scopes);
        assert_eq!(nodes[0], first.name().get());
        assert_eq!(folder(nodes[1]), area);
        assert_eq!(nodes[2], second.name().get());
    }

    #[test]
    fn every_dungeon_comes_first_and_a_scope_named_twice_once() {
        needs_names!();
        let area = an_area();
        let Some(scopes) = asked(&[Dungeon::WaterTemple.word(), &area], true, false) else {
            return;
        };
        let nodes = nodes(&scopes);
        let (dungeons, rest) = nodes.split_at(Dungeon::ALL.len());
        assert_eq!(dungeons, dungeon_nodes());
        assert_eq!(rest.len(), 1, "{rest:?}");
        assert_eq!(folder(rest[0]), area);
    }

    #[test]
    fn all_is_every_dungeon_then_every_area_with_maps_of_its_own() {
        needs_names!();
        let Some(scopes) = asked(&[], false, true) else {
            return;
        };
        let nodes = nodes(&scopes);
        let (dungeons, rest) = nodes.split_at(Dungeon::ALL.len());
        assert_eq!(dungeons, dungeon_nodes());
        assert!(rest.is_sorted(), "{rest:?}");
        assert!(rest.iter().all(|a| !dungeons.contains(a)), "{rest:?}");
        for live in derived_areas() {
            assert!(rest.iter().any(|a| folder(a) == *live), "{live}: {rest:?}");
        }
        // A folder with no map of its own is no area.
        assert!(scopes.iter().all(|s| !s.maps.is_empty()));
        assert!(scopes[Dungeon::ALL.len()..].iter().all(Scope::is_area));
    }

    #[test]
    fn a_dungeon_and_a_live_area_are_written_and_another_area_reported() {
        needs_names!();
        let Some(scopes) = asked(&[], false, true) else {
            return;
        };
        let (dungeons, rest) = scopes.split_at(Dungeon::ALL.len());
        let places = zootr_logic::rules::Book::load().unwrap().places;
        let live = derived_areas();
        // A drawn dungeon's rooms are hand-owned, so derive leaves them.
        for d in dungeons {
            let drawn = d.place(&places).is_some_and(|p| p.drawn);
            assert_eq!(d.written(&places), !drawn, "{}", d.node);
        }
        assert!(
            rest.iter().any(|s| !s.written(&places)),
            "an area that isn't derived"
        );
        for area in rest {
            let derived = live.contains(&folder(&area.node));
            assert_eq!(area.written(&places), derived, "{}", area.node);
        }
    }

    #[test]
    fn the_whole_games_inputs_are_read_once_a_dump() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let (first, again) = (Whole::of(&romfs).unwrap(), Whole::of(&romfs).unwrap());
        assert!(Arc::ptr_eq(&first, &again));
    }
}

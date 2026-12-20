//! A dungeon whose water stands at several levels (Water Temple levels
//! spec): each part is a place per level, and a rule's `water:<level>`
//! is met in that level's copy alone. The copy at the level a new file
//! starts at keeps the part's own place, so every door still lands
//! there; each other level's is the part's room and key with the level
//! after a `~`, `{node}#NN~low` or `{node}#NNb~low`. A `[[level]]`
//! marker is the only way between copies (`Build::room_edges`).

use std::collections::HashMap;

use super::{MAIN, Part, RoomPlaces};

/// What sets a level's copy apart in its place's name.
pub(crate) const LEVEL: char = '~';

impl RoomPlaces {
    /// The levels a part of `node` has a copy at: each of its water's,
    /// else one, `None`, the part's own place.
    pub fn levels(&self, node: &str) -> Vec<Option<&str>> {
        match self.dungeons.get(node).and_then(|d| d.water.as_ref()) {
            Some(w) => w.levels.iter().map(|l| Some(l.as_str())).collect(),
            None => vec![None],
        }
    }

    /// The place node of `part`'s copy at `level` in the dungeon at
    /// `node`: [`RoomPlaces::node`] at the level a new file starts at, or
    /// with no level.
    ///
    /// Every arrival, and Return to Start, lands at the start level's
    /// copy, while the game keeps the level Link left the water at. That
    /// holds while every copy shares derive's level-blind links. It is
    /// unproven for the middle copies, since room 1's ledge has no
    /// derived way off. The
    /// per-level derive (the spec's second PR) brings the test against
    /// the real temple (spec Assumptions, open question 3).
    pub fn node_at(&self, node: &str, (room, part): Part, level: Option<&str>) -> String {
        let water = self.dungeons.get(node).and_then(|d| d.water.as_ref());
        match (water, level) {
            (Some(w), Some(level)) if level != w.start => match part {
                MAIN => format!("{node}#{room:02}{LEVEL}{level}"),
                _ => format!("{node}#{room:02}{part}{LEVEL}{level}"),
            },
            _ => self.node(node, (room, part)),
        }
    }

    /// The place nodes the parts add, each level's copy of each, with the
    /// dungeon node each stands in.
    pub fn added(&self) -> impl Iterator<Item = (String, &str)> {
        (self.dungeons.iter()).flat_map(move |(node, d)| {
            (d.every.iter())
                .flat_map(move |p| self.copies(node, *p))
                .filter(move |copy| copy != node)
                .map(move |copy| (copy, node.as_str()))
        })
    }

    /// The place node of each of `part`'s copies, one per level.
    pub fn copies(&self, node: &str, part: Part) -> Vec<String> {
        (self.levels(node).into_iter())
            .map(|level| self.node_at(node, part, level))
            .collect()
    }

    /// Each level's copy of each of a live check's parts: its place node,
    /// its map's node and the part.
    pub(super) fn check_copies(&self, hash: u64) -> impl Iterator<Item = (String, &str, Part)> {
        (self.checks.get(&hash).into_iter().flatten()).flat_map(|(node, part)| {
            (self.copies(node, *part).into_iter()).map(move |c| (c, node.as_str(), *part))
        })
    }

    /// The level of the part's copy that is the place `place`, in a
    /// dungeon with water levels.
    pub fn level_of(&self, place: &str) -> Option<&str> {
        self.levels.get(place).map(|(level, _)| level.as_str())
    }

    /// The place node of the start level's copy of the part `place` is a
    /// copy of: `place` itself outside a dungeon with water levels.
    pub fn start_copy<'p>(&'p self, place: &'p str) -> &'p str {
        self.levels
            .get(place)
            .map_or(place, |(_, start)| start.as_str())
    }

    /// Whether `place` is a part's copy at a level other than the one a
    /// new file starts at.
    pub fn off_start(&self, place: &str) -> bool {
        place.contains(LEVEL) && self.levels.contains_key(place)
    }

    /// The level of every part's copy, and its part's start copy, by its
    /// place node.
    pub(super) fn copy_levels(&self) -> HashMap<String, (String, String)> {
        let mut out = HashMap::new();
        for (node, d) in &self.dungeons {
            let Some(water) = &d.water else { continue };
            for &part in &d.every {
                let start = self.node(node, part);
                for level in &water.levels {
                    let copy = self.node_at(node, part, Some(level.as_str()));
                    out.insert(copy, (level.clone(), start.clone()));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

    use super::super::tests::{exit, room};
    use super::*;
    use crate::known::item;
    use crate::logic::scan::Scan;
    use crate::logic::{Build, World, regions, waters};
    use crate::rules::rooms::{Place, Water};
    use crate::rules::{Book, Ctx, Have, parse};
    use crate::world::Era;

    /// A fake dungeon with water at `low` and `high`, starting high: its
    /// hall (room 3) entered from the field and left back to it, and room
    /// 4 past it. Room 4's floor holds a flag set only at the low water;
    /// its part `b`, up a Hookshot, holds the marker the Lullaby lowers
    /// the water at.
    pub(in crate::logic) fn fake_water() -> (Vec<crate::rules::rooms::Room>, Vec<Place>) {
        let hall = format!(
            "room = 3\nname = \"Hall\"\n[[arrival]]\nhash = {}\nname = \"in\"\n\
             [[exit]]\nhash = {}\nname = \"out\"\n\
             [[link]]\nto = 4\nneeds = \"always\"\nvia = \"walk\"\nwhy = \"x\"\n",
            crate::rules::rooms::spot("FakeWater", "Front"),
            crate::rules::rooms::spot("FakeField", "Back"),
        );
        let pool = "room = 4\nname = \"Pool\"\n\
                    [[part]]\nkey = \"b\"\nat = \"0,0,0\"\nwhy = \"x\"\n\
                    [[link]]\nto = 3\nneeds = \"always\"\nvia = \"walk\"\nwhy = \"x\"\n\
                    [[link]]\nto = \"4b\"\nneeds = \"hookshot\"\nvia = \"hookshot\"\nwhy = \"x\"\n\
                    [[link]]\nfrom = \"b\"\nto = 4\nneeds = \"always\"\nvia = \"drop\"\nwhy = \"x\"\n\
                    [[flag]]\nhash = 0x1a2b3c4d\nname = \"Fake Floor Switch\"\n\
                    needs = \"water:low\"\nwhy = \"dry at the low water\"\n\
                    [[level]]\nlevel = \"low\"\nmarker = 9\npart = \"b\"\n\
                    needs = \"zeldas-lullaby\"\nwhy = \"a fake tablet\"\n";
        let mut rooms = vec![room("FakeWater", &hall), room("FakeWater", pool)];
        for r in &mut rooms {
            let f = &mut r.file;
            f.link
                .iter_mut()
                .for_each(|l| l.expr = parse(&l.needs).unwrap());
            f.flag
                .iter_mut()
                .for_each(|l| l.expr = parse(&l.needs).unwrap());
            f.level
                .iter_mut()
                .for_each(|l| l.expr = parse(&l.needs).unwrap());
        }
        let place = Place {
            folder: "fake-water".into(),
            name: "Fake Water".into(),
            derived: true,
            drawn: false,
            zones: false,
            zones_skip: vec![],
            zones_reach: None,
            rooms: Some("FakeWater".into()),
            maps: vec![],
            water: Some(Water {
                levels: vec!["low".into(), "high".into()],
                start: "high".into(),
            }),
            keys: vec![],
            origin: Default::default(),
        };
        (rooms, vec![place])
    }

    fn places() -> RoomPlaces {
        let (rooms, places) = fake_water();
        let exits = BTreeSet::from([exit("FakeField", "FakeWater", "Front")]);
        RoomPlaces::new(&rooms, &places, &exits).unwrap()
    }

    #[test]
    fn each_part_has_a_copy_per_level_and_the_start_keeps_its_place() {
        let places = places();
        let b = "b".parse().unwrap();
        assert_eq!(places.levels("FakeWater"), [Some("low"), Some("high")]);
        assert_eq!(
            places.copies("FakeWater", (3, MAIN)),
            ["FakeWater#03~low", "FakeWater"]
        );
        assert_eq!(
            places.copies("FakeWater", (4, b)),
            ["FakeWater#04b~low", "FakeWater#04b"]
        );
        let added: BTreeSet<String> = places.added().map(|(p, _)| p).collect();
        assert_eq!(
            added,
            [
                "FakeWater#03~low",
                "FakeWater#04",
                "FakeWater#04~low",
                "FakeWater#04b",
                "FakeWater#04b~low"
            ]
            .map(String::from)
            .into()
        );
        assert_eq!(places.level_of("FakeWater"), Some("high"));
        assert_eq!(places.level_of("FakeWater#04b~low"), Some("low"));
        assert_eq!(places.start_copy("FakeWater#03~low"), "FakeWater");
        assert_eq!(places.start_copy("FakeField"), "FakeField");
        assert!(places.off_start("FakeWater#04b~low") && !places.off_start("FakeWater#04b"));
        // An arrival lands at the level a new file starts at, and an exit
        // leaves from every level.
        assert_eq!(places.arrive("FakeWater", "Front").unwrap(), "FakeWater");
        let out = places.leave("FakeWater", "FakeField", "Back").unwrap();
        assert_eq!(out, ["FakeWater#03~low", "FakeWater"]);
        // A dungeon without water has one copy, its own.
        assert_eq!(places.levels("FakeField"), [None]);
    }

    /// A check at the low water waits on the Lullaby played at the marker,
    /// which waits on the marker's part: Link arrives at the high water.
    #[test]
    fn the_water_is_lowered_by_the_lullaby_at_its_marker() {
        needs_names!();
        let (rooms, places) = fake_water();
        let mut book = Book::load().unwrap();
        (book.rooms, book.places, book.regions) = (rooms, places, vec![]);
        let ctx = Ctx::for_checks();
        let field = |node: &str| (node.to_owned(), Era::Adult);
        let scan = Scan {
            places: [field("FakeWater"), field("FakeField")].into(),
            obstacles: BTreeMap::new(),
            warps: Default::default(),
            starts: Default::default(),
            nodes_of: HashMap::new(),
        };
        let exits = BTreeSet::from([exit("FakeField", "FakeWater", "Front")]);
        let rooms = RoomPlaces::new(&book.rooms, &book.places, &exits).unwrap();
        let mut all: Vec<crate::logic::Place> = scan.places.iter().cloned().collect();
        all.extend(rooms.added().map(|(p, _)| field(&p)));
        let (gates, ages) = (BTreeMap::new(), HashMap::new());
        let b = Build {
            book: &book,
            ctx: &ctx,
            waters: waters(&book, &ctx),
            scan: &scan,
            rooms,
            regions: regions::RegionPlaces::default(),
            index: (all.iter().enumerate())
                .map(|(i, p)| (p.clone(), i))
                .collect(),
            boss_rooms: HashSet::new(),
            gates: &gates,
            creation_ages: &ages,
            shop_slots: &[],
            cows: &[],
        };
        let start = b.lands_at("FakeWater", "Front", Era::Adult).unwrap();
        assert_eq!(all[start], field("FakeWater"), "the start's level");
        let world = World {
            places: all.clone(),
            edges: b.room_edges().unwrap(),
            vias: vec![],
            moved: Default::default(),
            starts: Default::default(),
            locations: vec![],
            sources: b.room_flags().unwrap(),
            obstacles: Default::default(),
            goal: vec![],
            start,
        };
        let switch = (world.sources.iter()).find(|s| s.name == "Fake Floor Switch");
        let switch = &switch.unwrap().item;
        let set = |items: &[&crate::known::Name]| {
            let mut have = Have::default();
            items.iter().for_each(|i| have.add(i.get()));
            world.play(&have, &HashMap::new()).have.flag(switch)
        };
        let lullaby = [item::OCARINA_FAIRY, item::MELODY_ZELDA_LULLABY];
        assert!(!set(&[item::HOOKSHOT]), "without the Lullaby");
        assert!(!set(&lullaby), "the Lullaby, short of the marker");
        assert!(set(&[lullaby[0], lullaby[1], item::HOOKSHOT]));
        // One source per level: the switch's high copy can never be set.
        let copies = (world.sources.iter()).filter(|s| s.item == *switch).count();
        assert_eq!(copies, 2);
    }

    /// The Water Temple's Dragon Chest needs the low water: its rule holds
    /// only at the low copy of its room, and an arrival lands at the high
    /// water, where a new file starts.
    #[test]
    fn the_dragon_chest_is_reached_only_at_the_low_water() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = crate::logic::tests::world(&romfs, &[]);
        let at: Vec<&str> = (world.locations.iter())
            .filter(|l| l.hash == 2503861086004941173)
            .filter(|l| l.need.ever(world.places[l.place].1))
            .map(|l| world.places[l.place].0.as_str())
            .collect();
        assert!(
            !at.is_empty() && at.iter().all(|p| p.ends_with("~low")),
            "{at:?}"
        );
        let water = crate::known::map::WATER_TEMPLE.get();
        let inside = (world.edges.iter()).filter(|e| {
            e.from
                .is_some_and(|f| !world.places[f].0.starts_with(water))
                && world.places[e.to].0.starts_with(water)
        });
        for e in inside {
            assert!(
                !world.places[e.to].0.contains(LEVEL),
                "{:?}",
                world.places[e.to]
            );
        }
    }
}

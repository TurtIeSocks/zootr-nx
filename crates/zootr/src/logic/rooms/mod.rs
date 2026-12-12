//! A live dungeon's room parts as places of their own (room parts spec).
//! The part Link enters by keeps the dungeon's place, so every door into
//! the dungeon still lands there; each other part is a place named after
//! its room and part, joined by the room files' links. A live area's map
//! is one room, and the part an age's start, or else an exit (another
//! area's before a dungeon's), lands in keeps the map's place. A dungeon
//! whose water stands at several levels has a copy of each part per level
//! ([`water`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::{Context, Result};
use zootr_hook::starts::From;

use crate::entrances::DUNGEONS;
use crate::rules::rooms::{MAIN, Place, Room, Water, part_of, place_of, spot};
use crate::world;

mod water;
pub(crate) use water::LEVEL;

/// A room and one of its parts.
pub(super) type Part = (u32, crate::rules::rooms::Key);

/// Each live dungeon's room parts, by its node.
#[derive(Default)]
pub(super) struct RoomPlaces {
    dungeons: BTreeMap<String, Rooms>,
    /// Each live check's dungeon node and part, by hash: an area's check
    /// in both its age maps, in each.
    checks: HashMap<u64, Vec<(String, Part)>>,
    /// The part standing for a hand region, by its node and the region.
    regions: HashMap<(String, String), Part>,
    /// The level of each part's copy in a dungeon with water levels, and
    /// the start level's copy of its part, by its place node.
    levels: HashMap<String, (String, String)>,
}

struct Rooms {
    /// The part an exit from outside lands in: the dungeon's own place.
    entrance: Part,
    /// Whether it's an overworld area's map, not a dungeon.
    area: bool,
    every: BTreeSet<Part>,
    /// The part each exit leaves from, and each spot is in, by key.
    exits: HashMap<u32, Part>,
    arrivals: HashMap<u32, Part>,
    /// Its water's levels, where its place has more than one.
    water: Option<Water>,
}

impl RoomPlaces {
    /// The places of the live rooms in `rooms`, in `places`. `exits`
    /// finds each dungeon's entrance: the part holding a spot an outside
    /// exit lands on.
    pub fn new<'a>(
        rooms: impl IntoIterator<Item = &'a Room>,
        places: &[Place],
        exits: &BTreeSet<world::Exit>,
    ) -> Result<Self> {
        let mut by_node: BTreeMap<&str, Vec<&Room>> = BTreeMap::new();
        for room in rooms.into_iter().filter(|r| r.live) {
            by_node.entry(&room.node).or_default().push(room);
        }
        let mut out = Self::default();
        for (node, rooms) in by_node {
            let mut exits_at = HashMap::new();
            let mut arrivals = HashMap::new();
            for r in &rooms {
                let n = r.file.room;
                exits_at.extend(r.file.exit.iter().map(|s| (s.hash, (n, part_of(s.part)))));
                arrivals.extend(
                    r.file
                        .arrival
                        .iter()
                        .map(|s| (s.hash, (n, part_of(s.part)))),
                );
                for c in &r.file.check {
                    (out.checks.entry(c.hash).or_default())
                        .push((node.to_owned(), (n, part_of(c.part))));
                }
                for p in &r.file.part {
                    if let Some(region) = &p.region {
                        out.regions
                            .insert((node.to_owned(), region.clone()), (n, p.key));
                    }
                }
            }
            // The front door's part, not a boss stage's way back: the place
            // `logic sample` starts in, and what a rule's bare dungeon names.
            let front = (DUNGEONS.iter())
                .find(|d| d.node.get() == node)
                .and_then(|d| arrivals.get(&spot(node, d.inside.get())).copied());
            // An age's vanilla start keeps its map's place, in the part it
            // lands in. Rooms are shared by every seed, so never a rolled one.
            let vanilla = crate::entrances::Spawns::default();
            let start = (crate::return_start::starts(&vanilla).into_iter())
                .filter(|s| matches!(s.from, From::Child | From::Adult))
                .filter_map(|s| s.to)
                .filter(|to| to.map == node)
                .find_map(|to| arrivals.get(&spot(node, to.spot)).copied());
            // Else an exit's, from another area before a dungeon's front
            // exit, which lands on its doorstep: the Forest Temple's ledge,
            // not the meadow Saria and Sheik stand in. An `_Alternative`
            // map is entered by its plain map's exits.
            let plain = node.strip_suffix("_Alternative").unwrap_or(node);
            let mut ins: Vec<_> = (exits.iter())
                .filter(|e| e.to == plain && e.from != plain)
                .collect();
            ins.sort_by_key(|e| {
                let role = crate::entrances::role(&e.from, [e.to.as_str()], &e.to_start);
                matches!(role, Some(crate::entrances::Role::OutOf(_)))
            });
            let entrance = (front.or(start))
                .or_else(|| {
                    (ins.into_iter()).find_map(|e| arrivals.get(&spot(node, &e.to_start)).copied())
                })
                .with_context(|| format!("no exit into {node} lands in one of its rooms"))?;
            let every = (rooms.iter())
                .flat_map(|r| r.file.parts().into_iter().map(|p| (r.file.room, p)))
                .collect();
            let dungeon = Rooms {
                entrance,
                area: DUNGEONS.iter().all(|d| d.node.get() != node),
                every,
                exits: exits_at,
                arrivals,
                water: place_of(places, node).and_then(|p| p.water.clone()),
            };
            out.dungeons.insert(node.to_owned(), dungeon);
        }
        out.levels = out.copy_levels();
        Ok(out)
    }

    /// The place node of `part` in the dungeon at `node`: `{node}#NN`, and
    /// the part's key past the main one (`{node}#NNb`).
    pub fn node(&self, node: &str, (room, part): Part) -> String {
        match self.dungeons.get(node) {
            Some(d) if d.entrance == (room, part) => node.to_owned(),
            None => node.to_owned(),
            Some(_) if part == MAIN => format!("{node}#{room:02}"),
            Some(_) => format!("{node}#{room:02}{part}"),
        }
    }

    /// The room and part of `place`, a place of dungeon `node`'s:
    /// [`Self::node`] the other way.
    pub fn part_at(&self, node: &str, place: &str) -> Option<Part> {
        let d = self.dungeons.get(node)?;
        if place == node {
            return Some(d.entrance);
        }
        let rest = place.strip_prefix(node)?.strip_prefix('#')?;
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let room = rest[..digits].parse().ok()?;
        let part = match &rest[digits..] {
            "" => MAIN,
            key => key.parse().ok()?,
        };
        Some((room, part))
    }

    /// The place of the part of `node`'s map that stands for hand region
    /// `region`, once its area is live.
    pub fn region(&self, node: &str, region: &str) -> Option<String> {
        (self.regions.get(&(node.to_owned(), region.to_owned()))).map(|&p| self.node(node, p))
    }

    /// Where an exit from `from` to `to`'s spot `start` leaves from: each
    /// level's copy of its part, since Link leaves at whatever level.
    pub fn leave(&self, from: &str, to: &str, start: &str) -> Result<Vec<String>> {
        if !self.dungeons.contains_key(from) {
            return Ok(vec![from.to_owned()]);
        }
        let part = self.exit_part(from, to, start);
        let part = part.with_context(|| format!("the exit from {from} to {to} is in no room"))?;
        Ok(self.copies(from, part))
    }

    /// The room of a live dungeon `from` an exit to `to`'s spot `start`
    /// leaves from, as its room file places it.
    pub fn exit_room(&self, from: &str, to: &str, start: &str) -> Option<u32> {
        self.exit_part(from, to, start).map(|(room, _)| room)
    }

    fn exit_part(&self, from: &str, to: &str, start: &str) -> Option<Part> {
        self.dungeons
            .get(from)?
            .exits
            .get(&spot(to, start))
            .copied()
    }

    /// Whether an exit to `to`'s spot `start` lands anywhere: not in a live
    /// area map without that spot, like the child's Zora's Fountain for
    /// the Ice Cavern's way out, which only the adult's map has.
    pub fn lands(&self, to: &str, start: &str) -> bool {
        (self.dungeons.get(to)).is_none_or(|d| !d.area || d.arrivals.contains_key(&spot(to, start)))
    }

    /// Whether `to` is a live area with a part at its spot `start`.
    pub fn area_lands(&self, to: &str, start: &str) -> bool {
        (self.dungeons.get(to)).is_some_and(|d| d.area && d.arrivals.contains_key(&spot(to, start)))
    }

    /// Where an exit to `to`'s spot `start` lands: in a dungeon with
    /// water levels, the copy at the level a new file starts at.
    pub fn arrive(&self, to: &str, start: &str) -> Result<String> {
        let Some(d) = self.dungeons.get(to) else {
            return Ok(to.to_owned());
        };
        let part = d.arrivals.get(&spot(to, start));
        let part = part.with_context(|| format!("{to}'s spot {start} is in no room"))?;
        Ok(self.node(to, *part))
    }

    /// The place node of each copy of each of a live check's parts, and
    /// its map's node.
    pub fn check(&self, hash: u64) -> Vec<(String, &str)> {
        (self.check_copies(hash))
            .map(|(c, node, _)| (c, node))
            .collect()
    }

    /// The place node of each copy of each of a live check's parts, with
    /// the part.
    pub fn parts(&self, hash: u64) -> Vec<(String, Part)> {
        (self.check_copies(hash))
            .map(|(c, _, part)| (c, part))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::rooms::RoomFile;
    use crate::world::Era;

    pub(super) fn room(node: &str, text: &str) -> Room {
        let file: RoomFile = toml::from_str(text).unwrap();
        Room {
            node: node.into(),
            folder: crate::rules::rooms::folder(node),
            leaf: String::new(),
            file,
            live: true,
            spots: Default::default(),
            overruled: vec![],
        }
    }

    pub(super) fn exit(from: &str, to: &str, start: &str) -> world::Exit {
        world::Exit {
            from: from.into(),
            era: Era::Child,
            to: to.into(),
            to_start: start.into(),
            name: None,
            presence: None,
        }
    }

    #[test]
    fn a_dungeon_is_entered_in_one_room_and_left_from_another() {
        let hall = format!(
            "room = 3\nname = \"Hall\"\n[[arrival]]\nhash = {}\nname = \"in\"\n",
            spot("FakeDungeon", "Front")
        );
        let boss = format!(
            "room = 7\nname = \"Lair\"\n[[exit]]\nhash = {}\nname = \"boss\"\n\
             [[check]]\nhash = 1\nname = \"Fake Chest\"\nneeds = \"always\"\nwhy = \"\"\n",
            spot("FakeBoss", world::NO_START_POS)
        );
        let rooms = [room("FakeDungeon", &hall), room("FakeDungeon", &boss)];
        let exits = BTreeSet::from([exit("FakeField", "FakeDungeon", "Front")]);
        let places = RoomPlaces::new(&rooms, &[], &exits).unwrap();
        // The hall keeps the dungeon's place, the lair is its own.
        assert_eq!(
            places.arrive("FakeDungeon", "Front").unwrap(),
            "FakeDungeon"
        );
        assert_eq!(
            places
                .leave("FakeDungeon", "FakeBoss", world::NO_START_POS)
                .unwrap(),
            ["FakeDungeon#07"]
        );
        assert_eq!(places.check(1), [("FakeDungeon#07".into(), "FakeDungeon")]);
        let added: Vec<_> = places.added().collect();
        assert_eq!(added, [("FakeDungeon#07".to_owned(), "FakeDungeon")]);
        // Outside a live dungeon nothing moves, and an exit in no room is an error.
        assert_eq!(
            places.leave("FakeField", "FakeDungeon", "Front").unwrap(),
            ["FakeField"]
        );
        assert!(places.leave("FakeDungeon", "FakeField", "Back").is_err());
    }

    #[test]
    fn each_part_past_the_main_one_is_a_place() {
        let hall = format!(
            "room = 3\nname = \"Hall\"\n[[arrival]]\nhash = {}\nname = \"in\"\n\
             [[part]]\nkey = \"b\"\nat = \"1,2,3\"\nwhy = \"ledge\"\n\
             [[check]]\nhash = 1\nname = \"Fake Chest\"\npart = \"b\"\nneeds = \"always\"\nwhy = \"\"\n",
            spot("FakeDungeon", "Front")
        );
        let rooms = [room("FakeDungeon", &hall)];
        let exits = BTreeSet::from([exit("FakeField", "FakeDungeon", "Front")]);
        let places = RoomPlaces::new(&rooms, &[], &exits).unwrap();
        assert_eq!(
            places.arrive("FakeDungeon", "Front").unwrap(),
            "FakeDungeon"
        );
        assert_eq!(places.check(1), [("FakeDungeon#03b".into(), "FakeDungeon")]);
        let added: Vec<_> = places.added().collect();
        assert_eq!(added, [("FakeDungeon#03b".to_owned(), "FakeDungeon")]);
    }

    /// A part that stands for a hand region takes a hand rule naming it.
    #[test]
    fn a_part_stands_for_its_hand_region() {
        let vale = format!(
            "room = 2\nname = \"Vale\"\n[[arrival]]\nhash = {}\nname = \"in\"\n\
             [[part]]\nkey = \"b\"\nat = \"1,2,3\"\nwhy = \"den\"\nregion = \"fake-den\"\n",
            spot("FakeVale", "Front")
        );
        let rooms = [room("FakeVale", &vale)];
        let exits = BTreeSet::from([exit("FakeField", "FakeVale", "Front")]);
        let places = RoomPlaces::new(&rooms, &[], &exits).unwrap();
        assert_eq!(
            places.region("FakeVale", "fake-den").as_deref(),
            Some("FakeVale#02b")
        );
        assert_eq!(places.region("FakeVale", "fake-hall"), None);
        assert_eq!(places.region("FakeField", "fake-den"), None);
    }

    /// A live area map lacking an exit's spot takes no one in by it, as
    /// the child's fountain lacks the Ice Cavern's way out.
    #[test]
    fn an_area_map_without_the_spot_lands_no_one() {
        let vale = format!(
            "room = 1\nname = \"Vale\"\n[[arrival]]\nhash = {}\nname = \"in\"\n",
            spot("FakeVale_Child", "Front")
        );
        let rooms = [room("FakeVale_Child", &vale)];
        let exits = BTreeSet::from([exit("FakeField", "FakeVale_Child", "Front")]);
        let places = RoomPlaces::new(&rooms, &[], &exits).unwrap();
        assert!(places.lands("FakeVale_Child", "Front"));
        assert!(!places.lands("FakeVale_Child", "FromFakeCave"));
        assert!(places.lands("FakeField", "Anywhere"));
    }

    /// The game loads an `_Alternative` map through its plain map's exits,
    /// so the same spot lands in the copy.
    #[test]
    fn an_alternative_map_is_entered_by_its_plain_maps_exits() {
        let alt = "FakeVale_Adult_Alternative";
        let vale = format!(
            "room = 1\nname = \"Vale\"\n[[arrival]]\nhash = {}\nname = \"in\"\n\
             [[part]]\nkey = \"b\"\nat = \"1,2,3\"\nwhy = \"den\"\n\
             [[arrival]]\nhash = {}\nname = \"back\"\npart = \"b\"\n",
            spot(alt, "Front"),
            spot(alt, "Back")
        );
        let rooms = [room(alt, &vale)];
        let exits = BTreeSet::from([exit("FakeField", "FakeVale_Adult", "Front")]);
        let places = RoomPlaces::new(&rooms, &[], &exits).unwrap();
        assert_eq!(places.arrive(alt, "Front").unwrap(), alt);
        assert_eq!(places.arrive(alt, "Back").unwrap(), format!("{alt}#01b"));
    }

    #[test]
    fn a_live_deku_tree_leaves_for_gohma_from_her_room() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load()
            .unwrap()
            .with_live("inside-the-deku-tree");
        let new_game = crate::settings::NewGame::default();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        let deku = crate::known::map::INSIDE_THE_DEKU_TREE.get();
        let dungeon = (crate::entrances::DUNGEONS.iter()).find(|d| d.node.get() == deku);
        let boss = dungeon.and_then(|d| d.boss).unwrap().get();
        let name = |i: usize| world.places[i].0.as_str();
        let into_boss: BTreeSet<&str> = (world.edges.iter())
            .filter(|e| name(e.to) == boss)
            .filter_map(|e| e.from.map(name))
            .collect();
        assert_eq!(into_boss, BTreeSet::from([format!("{deku}#10").as_str()]));
        // Lower Three Deku Sticks waits in the basement, room 4.
        let sticks = (world.locations.iter()).find(|l| l.hash == 12889104996486369065);
        assert_eq!(name(sticks.unwrap().place), format!("{deku}#04"));
        // The front door's lobby keeps the dungeon's place, not Gohma's
        // room though her stage's way back lands there too.
        let map = (world.locations.iter()).find(|l| l.hash == 8579518566955184384);
        assert_eq!(name(map.unwrap().place), deku);
    }

    #[test]
    fn a_live_areas_place_is_where_the_area_next_door_lands_not_a_dungeons_doorstep() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        let exits = world::exits(&romfs).unwrap();
        let places = RoomPlaces::new(&book.rooms, &book.places, &exits).unwrap();
        let temple = crate::known::map::FOREST_TEMPLE.get();
        let ledge = crate::known::field::OUTSIDE_OF_FOREST_TEMPLE.get();
        // Saria and Sheik wait in the meadow, which the Lost Woods' way in
        // reaches by walking: the Forest Temple's way out lands on its
        // ledge, a hookshot over it.
        for meadow in [
            crate::known::map::SACRED_FOREST_MEADOW_CHILD,
            crate::known::map::SACRED_FOREST_MEADOW_ADULT,
        ] {
            let meadow = meadow.get();
            assert_ne!(places.arrive(meadow, ledge).unwrap(), meadow);
            let woods = (exits.iter())
                .filter(|e| e.to == meadow && e.from != temple && e.from != meadow)
                .map(|e| places.arrive(meadow, &e.to_start).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(woods, [meadow]);
        }
    }

    #[test]
    fn the_meadows_north_chest_waits_on_the_song_of_time_at_either_age() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        // The Door of Time open, so the adult reaches the meadow.
        let new_game = crate::settings::NewGame {
            on: [crate::settings::DOOR_OPEN.into()].into(),
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        // The eras that get the chest with every pool item, plus the Song
        // of Time when `song`: Song of Time blocks wall its hole's floor off
        // from it. Songs aren't shuffled here, so without `song` play also
        // skips the song's own giver, which sticks (the Deku Tree, then the
        // Kokiri Emerald) reach.
        let time = crate::known::item::MELODY_TIME_SONG.get();
        let eras = |song: bool| {
            let pool = checks.iter().map(crate::keys::held);
            let mut all = crate::fill::everything(&crate::fill::start(&new_game), pool);
            if song {
                all.add(time);
            }
            let sources = |s: &super::super::Source| song || s.item != time;
            let at = [world.start()];
            let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
            let have = play.have;
            let seen = world.seen(&have);
            (world.locations.iter())
                .filter(|l| l.hash == 1764383515296652106 && seen[l.place])
                .map(|l| (l, world.places[l.place].1))
                .filter(|(l, era)| l.need.met(&have, *era))
                .map(|(_, era)| era)
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(eras(false), BTreeSet::new());
        assert_eq!(eras(true), BTreeSet::from([Era::Child, Era::Adult]));
    }

    #[test]
    fn a_live_rooms_gold_skulltula_takes_its_rule_not_the_blanket_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load()
            .unwrap()
            .with_live("inside-the-deku-tree");
        let new_game = crate::settings::NewGame {
            skulltulas: true,
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        // The basement vine one: a slingshot hits it, which the blanket
        // word (boomerang or hookshot) would leave out.
        let vine = (world.locations.iter()).find(|l| l.hash == 16101480770659370603);
        let need = format!("{:?}", vine.unwrap().need);
        let slingshot = crate::known::item::RANGE_SLING_SHOT.get();
        assert!(need.contains(slingshot), "{need}");
    }

    /// The crater's middle platform: the Longshot pulls the adult to
    /// Pierre there once the Scarecrow's Song calls him. The one other way
    /// up is the bean leaf: it rises slowly from its soil, and the Hover
    /// Boots float Link off it onto the platform's ledge (the maintainer,
    /// 2026-12-07). Without the song, the Hover Boots or the bean, nothing
    /// reaches it.
    #[test]
    fn the_craters_pierre_platform_is_a_longshot_to_pierre() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load()
            .unwrap()
            .with_live("death-mountain-crater");
        let new_game = crate::settings::NewGame {
            loose_items: true,
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        let song = crate::known::item::MELODY_SCARECROW_SONG.get();
        let hover = crate::known::item::HOVER_BOOT.get();
        let bean = crate::known::item::MAGIC_BEAN.get();
        // Everything but the items `without` names.
        let seen = |without: &[&str]| {
            let pool = checks.iter().map(crate::keys::held);
            let mut all = crate::fill::everything(&crate::fill::start(&new_game), pool);
            for item in without {
                all.items.remove(*item);
            }
            let sources = |s: &super::super::Source| !without.contains(&s.item.as_str());
            let at = [world.start()];
            let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
            let seen = world.seen(&play.have);
            // The platform's purple rupee.
            (world.locations.iter())
                .filter(|l| l.hash == 12599391464019187002)
                .any(|l| seen[l.place] && world.places[l.place].1 == Era::Adult)
        };
        assert!(seen(&[]));
        assert!(seen(&[hover]), "the Longshot to Pierre");
        assert!(seen(&[song]), "the Hover Boots off the bean leaf");
        assert!(!seen(&[song, hover]));
        assert!(!seen(&[song, bean]));
    }

    /// Whether Link gets the check `hash` with jumping shuffled, every
    /// item in hand but each case's `without`.
    fn got_with_jump_shuffled<const N: usize>(
        new_game: crate::settings::NewGame,
        hash: u64,
        cases: [&[&str]; N],
    ) -> Option<[bool; N]> {
        let romfs = crate::game::dev_dump()?;
        let book = crate::rules::Book::load().unwrap();
        let new_game = crate::settings::NewGame {
            on: [format!("{}=on", crate::settings::SHUFFLE_JUMP)].into(),
            shuffle_jump: true,
            ..new_game
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        Some(cases.map(|without| {
            let pool = checks.iter().map(crate::keys::held);
            let mut all = crate::fill::everything(&crate::fill::start(&new_game), pool);
            // No vanilla check holds Roc's Feather.
            all.add(crate::rocs_feather::FEATHER.get());
            for item in without {
                all.items.remove(*item);
            }
            let sources = |s: &super::super::Source| !without.contains(&s.item.as_str());
            let at = [world.start()];
            let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
            let seen = world.seen(&play.have);
            (world.locations.iter())
                .filter(|l| l.hash == hash && seen[l.place])
                .any(|l| l.need.met(&play.have, world.places[l.place].1))
        }))
    }

    /// The Kokiri Sword chest stands on a block in the boulder maze, which
    /// only a jump from the maze's rim reaches (#908): with jumping
    /// shuffled, the child gets it only with Roc's Feather.
    #[test]
    fn the_kokiri_sword_chest_waits_on_a_jump() {
        let feather = crate::rocs_feather::FEATHER.get();
        let got =
            got_with_jump_shuffled(Default::default(), 16757992849254467386, [&[], &[feather]]);
        assert!(got.is_none_or(|got| got == [true, false]));
    }

    /// The Ice Cavern's ledge lies across the fountain's floes, which only
    /// hops or the Hover Boots reach: with jumping shuffled, its Freezard
    /// Corridor Pot 2 waits on either (the maintainer, 2026-12-09).
    #[test]
    fn the_ice_cavern_waits_on_a_jump_or_the_hover_boots() {
        let new_game = crate::settings::NewGame {
            pots: true,
            ..Default::default()
        };
        let feather = crate::rocs_feather::FEATHER.get();
        let hover = crate::known::item::HOVER_BOOT.get();
        let cases: [&[&str]; 3] = [&[hover], &[feather], &[feather, hover]];
        let got = got_with_jump_shuffled(new_game, 15712947819189423505, cases);
        assert!(got.is_none_or(|got| got == [true, true, false]), "{got:?}");
    }

    /// The Training Ground's Statue Room and Lava Room are scorching in the
    /// game's data: their checks wait on the Goron Tunic, or the trick
    /// that goes without it (GTG heat spec).
    #[test]
    fn the_training_grounds_hot_rooms_wait_on_the_goron_tunic() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        use crate::known::actor::{ARMOR_ADULT_GORON, OBJ_ARMOR_GORON};
        let tunics = [ARMOR_ADULT_GORON.get(), OBJ_ARMOR_GORON.get()];
        // The Statue Room's eye statue chest, and the Underwater Room's
        // chest past the Lava Room's silver rupees.
        let chests = [11563468890171962383, 3717705376223508790];
        let got = |trick: bool, tunic: bool| {
            let new_game = crate::settings::NewGame {
                on: (trick.then(|| crate::settings::TRICK_NO_GORON_TUNIC.into()))
                    .into_iter()
                    .collect(),
                ..Default::default()
            };
            let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
            let ctx = crate::rules::Ctx::new(&new_game);
            let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
            let pool = checks.iter().map(crate::keys::held);
            let mut all = crate::fill::everything(&crate::fill::start(&new_game), pool);
            if !tunic {
                for t in tunics {
                    all.items.remove(t);
                }
            }
            let sources = |s: &super::super::Source| tunic || !tunics.contains(&s.item.as_str());
            let at = [world.start()];
            let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
            let seen = world.seen(&play.have);
            chests.map(|hash| {
                (world.locations.iter())
                    .filter(|l| l.hash == hash && seen[l.place])
                    .any(|l| l.need.met(&play.have, Era::Adult))
            })
        };
        assert_eq!(got(false, false), [false, false]);
        assert_eq!(got(false, true), [true, true]);
        assert_eq!(got(true, false), [true, true]);
    }

    /// The Training Ground's maze right side opens from the lava room's
    /// west ledge with no key (the maintainer's play, 2026-12-08), or off
    /// the maze lobby on every key: in the worst order, Link spends the
    /// rest down the left side before its two doors (the key calculator).
    /// The maze path asks 4 either way.
    #[test]
    fn maze_right_opens_by_the_west_door_or_every_key() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        // The Door of Time open, so adult Link goes without the Song of Time.
        let new_game = crate::settings::NewGame {
            keys: crate::settings::DungeonKeys::Singles,
            on: [crate::settings::DOOR_OPEN.into()].into(),
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        let n = crate::keys::dungeon_in(crate::known::flag::GERUDO_TRAINING_GROUND.get()).unwrap();
        let ring = crate::key_tints::ring(n);
        let song = crate::known::item::MELODY_TIME_SONG.get();
        // The Maze Right Central, Side and Key Chests, then the Maze Path
        // First Chest.
        let chests = [
            196331300747102419,
            11683433230229591151,
            1883068192328530224,
            10696620323243142689,
        ];
        let got = |keys: u32, song_of_time: bool| {
            let pool = checks.iter().map(crate::keys::held);
            let mut all = crate::fill::everything(&crate::fill::start(&new_game), pool);
            all.items.insert(ring.clone(), keys);
            if !song_of_time {
                all.items.remove(song);
            }
            let sources =
                |s: &super::super::Source| s.item != ring && (song_of_time || s.item != song);
            let at = [world.start()];
            let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
            let seen = world.seen(&play.have);
            chests.map(|hash| {
                (world.locations.iter())
                    .filter(|l| l.hash == hash && seen[l.place])
                    .any(|l| l.need.met(&play.have, Era::Adult))
            })
        };
        assert_eq!(got(0, true), [true, true, true, false]);
        assert_eq!(got(9, false), [true; 4]);
        assert_eq!(got(8, false), [false, false, false, true]);
        assert_eq!(got(3, false), [false; 4]);
    }

    /// Kakariko's beehives hang over the grotto under a bombable cover:
    /// Link breaks in, then knocks one down.
    #[test]
    fn a_live_kakarikos_beehive_waits_on_its_grotto_and_a_knock_down() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load()
            .unwrap()
            .with_live("kakariko-village");
        let new_game = crate::settings::NewGame {
            hives: true,
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        let hive = (world.locations.iter()).find(|l| l.hash == 630435123241072803);
        let hive = hive.unwrap();
        let have = |items: &[&crate::known::Name]| {
            let mut have = crate::rules::Have::default();
            items.iter().for_each(|i| have.add(i.get()));
            have
        };
        use crate::known::item::{BOMB_BAG_SMALL, BOOMERANG};
        let met = |items: &[&crate::known::Name]| hive.need.met(&have(items), Era::Child);
        assert!(met(&[BOOMERANG]));
        assert!(!met(&[BOMB_BAG_SMALL]));
        // It hangs in the grotto's part, which the village's floor falls
        // into through the cover.
        let village = crate::known::map::KAKARIKO_VILLAGE_CHILD.get();
        let place = world.places[hive.place].0.as_str();
        assert!(place.starts_with(village) && place != village, "{place}");
    }

    /// The eras whose copy of the check at `hash` Link gets with every pool
    /// item, `area`'s map files live and loose items and heart pieces dealt.
    fn eras_getting(area: &str, hash: u64) -> BTreeSet<Era> {
        eras_getting_without(area, hash, &[])
    }

    /// [`eras_getting`], with every pool item but `lacking`.
    fn eras_getting_without(
        area: &str,
        hash: u64,
        lacking: &[&crate::known::Name],
    ) -> BTreeSet<Era> {
        let Some(romfs) = crate::game::dev_dump() else {
            return BTreeSet::new();
        };
        let book = crate::rules::Book::load().unwrap().with_live(area);
        let new_game = crate::settings::NewGame {
            loose_items: true,
            freestanding: true,
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
        let pool = checks.iter().map(crate::keys::held);
        let mut all = crate::fill::everything(&crate::fill::start(&new_game), pool);
        lacking.iter().for_each(|i| _ = all.items.remove(i.get()));
        let play = world.play_in(
            &[world.start()],
            &|_| true,
            &|_| true,
            &all,
            &HashMap::new(),
        );
        let seen = world.seen(&play.have);
        (world.locations.iter())
            .filter(|l| l.hash == hash && seen[l.place])
            .map(|l| (l, world.places[l.place].1))
            .filter(|(l, era)| l.need.met(&play.have, *era))
            .map(|(_, era)| era)
            .collect()
    }

    /// Off Impa's roof, where the summit owl lands, the child drops into
    /// the pen behind her house and takes its heart piece (playtest
    /// 2026-12-02, a slot).
    #[test]
    fn the_child_drops_off_impas_roof_to_her_ledges_heart_piece() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let heart = 17926402522258180222;
        let eras = eras_getting("kakariko-village", heart);
        assert!(eras.contains(&Era::Child), "{eras:?}");
    }

    /// The pocket under the Fire Temple's doorstep is reached only with
    /// the Longshot, from the ledge east of it (the maintainer's play,
    /// 2026-12-11): air walls close its lip, and a child holds no Longshot.
    #[test]
    fn only_the_longshot_reaches_the_pocket_under_the_fire_temples_doorstep() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let red = 14962149652005504200;
        let greens = [2137181062354999972, 9089638521355540295];
        for rupee in greens.into_iter().chain([red]) {
            let eras = eras_getting("death-mountain-crater", rupee);
            assert_eq!(eras, [Era::Adult].into(), "{rupee}");
            let lacking = [crate::known::item::LONGSHOT];
            let eras = eras_getting_without("death-mountain-crater", rupee, &lacking);
            assert!(eras.is_empty(), "{rupee}: {eras:?}");
        }
    }

    /// The Nocturne of Shadow lands on the graveyard's pad ledge, and Link
    /// walks off its west end into the graveyard and on to Kakariko, with
    /// no Roc's Feather (playtest 2026-12-07: a child started at the
    /// Colossus's pad with jumping shuffled, warped there with only an
    /// ocarina and the song, and took a Kakariko crate). Each age starts at
    /// the Colossus's pad, which no walk leaves for Kakariko.
    #[test]
    fn the_nocturne_reaches_kakariko_with_jumping_shuffled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::{flag, item, map};
        use crate::settings::{SHUFFLE_JUMP, SHUFFLE_LIFT, SHUFFLE_SWIM, SONGS};
        let book = crate::rules::Book::load().unwrap();
        let picks =
            [SONGS, SHUFFLE_JUMP, SHUFFLE_LIFT, SHUFFLE_SWIM].map(|s| (s.into(), true.into()));
        let settings = crate::settings::favorites::randomizer_and(picks.into());
        let pad = |era: Era| crate::entrances::Start {
            map: match era {
                Era::Child => map::DESERT_COLOSSUS_CHILD,
                Era::Adult => map::DESERT_COLOSSUS_ADULT,
            }
            .to_string(),
            spot: flag::SPIRIT_REQUIEM.to_string(),
            warp: true,
            name: "the Colossus".into(),
        };
        for (era, village) in [
            (Era::Child, map::KAKARIKO_VILLAGE_CHILD),
            (Era::Adult, map::KAKARIKO_VILLAGE_ADULT),
        ] {
            let mut new_game = crate::settings::NewGame::from_settings(&settings, &[]).unwrap();
            new_game.age = era;
            new_game.entrances.spawns.child = pad(Era::Child);
            new_game.entrances.spawns.adult = pad(Era::Adult);
            let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
            let ctx = crate::rules::Ctx::new(&new_game);
            let world = super::super::World::build(&romfs, &book, &ctx, &checks).unwrap();
            let village = (village.to_string(), era);
            let reached = |items: &[&crate::known::Name]| {
                let mut have = crate::fill::start(&new_game);
                items.iter().for_each(|i| have.add(i.get()));
                world.reach(&have).contains(&village)
            };
            assert!(!reached(&[item::OCARINA_FAIRY]), "{era}");
            let song = [item::OCARINA_FAIRY, item::MELODY_SHADOW_NOCTURNE];
            assert!(reached(&song), "{era}");
        }
    }

    /// Zora's River's gifts stand upriver, past the boulders at its mouth
    /// (#1296): a child from Hyrule Field's way in needs explosives for
    /// them, and one coming down from Zora's Domain doesn't.
    #[test]
    fn zora_rivers_gifts_wait_past_the_boulders_at_its_mouth() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::{item, map};
        use crate::settings::{BEANS_SHUFFLED, NPC_GIFTS};
        let world = super::super::tests::world(&romfs, &[NPC_GIFTS, BEANS_SHUFFLED]);
        let river = map::ZORA_RIVER_CHILD.get();
        let in_river = |i: usize| {
            let (node, era) = &world.places[i];
            node.split('#').next() == Some(river) && *era == Era::Child
        };
        let mouth = (world.places.iter())
            .position(|p| p.0 == river && p.1 == Era::Child)
            .unwrap();
        let domain = map::ZORA_DOMAIN_CHILD.get();
        let domain = (world.edges.iter())
            .filter(|e| (e.from).is_some_and(|f| world.places[f].0.starts_with(domain)))
            .find(|e| in_river(e.to))
            .unwrap()
            .to;
        // Every song the frogs hear and a wallet, so only the way counts.
        let kit = [
            item::OCARINA_FAIRY,
            item::MELODY_ZELDA_LULLABY,
            item::MELODY_EPONA_SONG,
            item::MELODY_SARIA_SONG,
            item::MELODY_STORM_SONG,
            item::MELODY_TIME_SONG,
            item::MELODY_SUN_SONG,
            item::WALLET_SMALL,
        ];
        let gifts = [
            11346219189188191312,
            5229953148841764865,
            2613616008539497854,
        ];
        let got = |from: usize, more: &[&crate::known::Name]| {
            let mut have = crate::fill::start(&Default::default());
            kit.iter().chain(more).for_each(|i| have.add(i.get()));
            let play = world.play_in(&[from], &in_river, &|_| true, &have, &HashMap::new());
            gifts.iter().filter(|h| play.reached.contains(h)).count()
        };
        assert_eq!(got(mouth, &[]), 0, "the boulders stand in the way");
        assert_eq!(got(mouth, &[item::BOMB_BAG_SMALL]), 3);
        assert_eq!(got(domain, &[]), 3, "the Domain is upriver");
    }

    /// The Lost Woods dive surfaces in a pool beside the waterfall's way
    /// into Zora's Domain, which Link swims out of onto the river's upper
    /// path, where its gifts stand (#1296). The dive takes the Silver Scale.
    #[test]
    fn the_lost_woods_dive_reaches_zora_rivers_gifts() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::{item, map};
        use crate::settings::{BEANS_SHUFFLED, NPC_GIFTS};
        let world = super::super::tests::world(&romfs, &[NPC_GIFTS, BEANS_SHUFFLED]);
        let river = map::ZORA_RIVER_CHILD.get();
        let woods = map::LOST_WOOD_CHILD.get();
        let dive = (world.edges.iter())
            .find(|e| {
                let to = &world.places[e.to];
                let from = e.from.map(|f| world.places[f].0.as_str());
                from.is_some_and(|f| f.starts_with(woods))
                    && to.0.starts_with(river)
                    && to.1 == Era::Child
            })
            .unwrap();
        let woods = dive.from.unwrap();
        let inside = |i: usize| {
            let (node, era) = &world.places[i];
            i == woods || (node.split('#').next() == Some(river) && *era == Era::Child)
        };
        let kit = [
            item::OCARINA_FAIRY,
            item::MELODY_ZELDA_LULLABY,
            item::MELODY_EPONA_SONG,
            item::MELODY_SARIA_SONG,
            item::MELODY_STORM_SONG,
            item::MELODY_TIME_SONG,
            item::MELODY_SUN_SONG,
            item::WALLET_SMALL,
        ];
        let gifts = [
            11346219189188191312,
            5229953148841764865,
            2613616008539497854,
        ];
        let got = |more: &[&crate::known::Name]| {
            let mut have = crate::fill::start(&Default::default());
            kit.iter().chain(more).for_each(|i| have.add(i.get()));
            let play = world.play_in(&[woods], &inside, &|_| true, &have, &HashMap::new());
            gifts.iter().filter(|h| play.reached.contains(h)).count()
        };
        assert_eq!(got(&[]), 0, "the dive takes the Silver Scale");
        assert_eq!(got(&[item::SCALE_SILVER]), 3);
    }

    /// Child Link takes the crater's way into Goron City, but Darunia's
    /// statue and Darunia before it shut him out of the chamber, and the
    /// city's way in is the door Zelda's Lullaby opens (#1291).
    #[test]
    fn the_child_reaches_darunia_only_through_his_door() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::{item, map};
        let world = super::super::tests::world(&romfs, &[crate::settings::NPC_GIFTS]);
        let city = map::GORON_CITY_CHILD.get();
        let in_city = |i: usize| {
            let (node, era) = &world.places[i];
            node.split('#').next() == Some(city) && *era == Era::Child
        };
        let from = |map: &crate::known::Name| {
            (world.edges.iter())
                .filter(|e| (e.from).is_some_and(|f| world.places[f].0.starts_with(map.get())))
                .find(|e| in_city(e.to))
                .unwrap()
                .to
        };
        let floor = from(map::DEATH_MOUNTAIN_TRAIL_CHILD);
        let crater = from(map::DEATH_MOUNTAIN_CRATER_CHILD);
        let joy = 17308229828817913695;
        let got = |from: usize, more: &[&crate::known::Name]| {
            let mut have = crate::fill::start(&Default::default());
            let kit = [
                item::OCARINA_FAIRY,
                item::MELODY_SARIA_SONG,
                item::BOMB_BAG_SMALL,
            ];
            kit.iter().chain(more).for_each(|i| have.add(i.get()));
            let play = world.play_in(&[from], &in_city, &|_| true, &have, &HashMap::new());
            play.reached.contains(&joy)
        };
        assert!(!got(crater, &[]), "the statue stands in the way");
        assert!(!got(crater, &[item::MELODY_ZELDA_LULLABY]), "the statue");
        assert!(!got(floor, &[]), "his door is shut");
        assert!(got(floor, &[item::MELODY_ZELDA_LULLABY]));
    }
}

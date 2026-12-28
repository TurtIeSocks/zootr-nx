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

use crate::dungeon::Dungeon;
use crate::rules::rooms::{MAIN, Place, Room, Water, part_of, place_of, read_room_part, spot};
use crate::world;

mod entrance;
mod grottos;
mod houses;
mod made;
mod water;
pub(crate) use houses::insides;
pub(super) use made::is_made;
pub use water::LEVEL;

/// A room and one of its parts.
pub type Part = (u32, crate::rules::rooms::Key);

/// The room and part the name of `place` holds, a place of dungeon `node`'s
/// past its entrance, at any water level: `{node}#{room}{part}`.
pub fn named_part(node: &str, place: &str) -> Option<Part> {
    let part = place.strip_prefix(node)?.strip_prefix('#')?;
    read_room_part(part.split_once(LEVEL).map_or(part, |(part, _)| part))
}

/// Each live dungeon's room parts, by its node.
#[derive(Default)]
pub struct RoomPlaces {
    dungeons: BTreeMap<String, Rooms>,
    /// Each live check's dungeon node and part, by hash: an area's check
    /// in both its age maps, in each.
    checks: HashMap<u64, Vec<(String, Part)>>,
    /// The part standing for a hand region, by its node and the region.
    regions: HashMap<(String, String), Part>,
    /// The level of each part's copy in a dungeon with water levels, and
    /// the start level's copy of its part, by its place node.
    levels: HashMap<String, (String, String)>,
    /// Each live area map's grottos and houses, by its node.
    made: HashMap<String, Vec<made::Made>>,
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
            let houses = houses::find(node, &rooms);
            let entrance = entrance::of(node, &arrivals, exits, &houses)?;
            let every: BTreeSet<Part> = (rooms.iter())
                .flat_map(|r| r.file.parts().into_iter().map(|p| (r.file.room, p)))
                .collect();
            arrivals.extend(
                super::doorways::arrivals(node, &rooms)
                    .filter(|(_, part)| every.contains(part))
                    .map(|(name, part)| (spot(node, name), part)),
            );
            arrivals.extend(houses::outside(node).map(|key| (key, entrance)));
            let made = [houses, grottos::find(node, &rooms)].concat();
            for door in &made {
                door.add_spots(node, &mut arrivals, &mut exits_at);
            }
            out.made.insert(node.to_owned(), made);
            let dungeon = Rooms {
                entrance,
                area: Dungeon::from_name(node).is_none(),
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
        named_part(node, place)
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

    /// Whether `node`'s map is laid out in rooms.
    pub fn live(&self, node: &str) -> bool {
        self.dungeons.contains_key(node)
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

/// Each live map's rooms, by node.
#[cfg(test)]
fn live_maps(book: &crate::rules::Book) -> BTreeMap<&str, Vec<&Room>> {
    let mut out: BTreeMap<&str, Vec<&Room>> = BTreeMap::new();
    for room in book.rooms.iter().filter(|r| r.live) {
        out.entry(room.node.as_str()).or_default().push(room);
    }
    out
}

#[cfg(test)]
pub(in crate::logic) mod tests {

    use super::*;
    use crate::known::MapName;

    use crate::rules::rooms::RoomFile;

    use crate::world::Era;

    pub(in crate::logic) fn room(node: &str, text: &str) -> Room {
        let file: RoomFile = toml::from_str(text).unwrap();
        Room {
            node: node.into(),
            folder: crate::rules::rooms::folder(node),
            leaf: String::new(),
            file,
            live: true,
            drawn: false,
            spots: Default::default(),
            overruled: vec![],
        }
    }

    pub(in crate::logic) fn exit(from: &str, to: &str, start: &str) -> world::Exit {
        world::Exit {
            from: MapName::of(from),
            era: Era::Child,
            to: MapName::of(to),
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
}

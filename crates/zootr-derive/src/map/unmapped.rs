//! What of a map no logic covers yet (unmapped signs spec): each puzzle
//! the game's own graphs run there that no rule names, and each zone no
//! link leads into. The map puts a warning sign on each.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use ounce_formats::murmur3;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::objects::kind_of;
use super::room_links::WIDEN;
use crate::nav::bounds::rooms_on;
use zootr_game::known::MapName;
use zootr_game::placed::{Map, Placement};
use zootr_logic::flagmap::{Puzzle, puzzles};
use zootr_logic::rules::kinds::Kind;
use zootr_logic::rules::rooms::{Key, Room, room_part};
use zootr_logic::rules::{Book, Named, flag_hash};
use zootr_seed::map::pins::Floors;
use zootr_seed::map::rooms::Lookup;

/// One sign.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Warning {
    /// Its graph's hash (`1a2b3c4d`), or its zone's room and part (`12b`).
    pub id: String,
    pub at: [f32; 3],
    /// The floor it stands on, as pins name it. None off a dungeon.
    pub floor: Option<String>,
    /// Its room's name, where the logic has the room.
    pub room: Option<String>,
    /// The leaf of its room, where a note on it is written.
    pub leaf: Option<String>,
    /// None for a zone no link leads into.
    pub puzzle: Option<Unnamed>,
}

/// A puzzle no rule names.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Unnamed {
    pub graph: u32,
    /// Its graph's name.
    pub name: String,
    /// What it moves here.
    pub pieces: Vec<Piece>,
    /// The flags it reads and sets, each as a rule writes it.
    pub flags: Vec<String>,
}

/// One thing a puzzle moves.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Piece {
    /// Its placement's hash, as text: past what a JS number holds.
    pub hash: String,
    /// What it is in a word (`switch`), else its actor's name.
    pub what: String,
    pub at: [f32; 3],
    /// The floor it stands on. None off a dungeon.
    pub floor: Option<String>,
}

/// `map`'s signs, by what `book` names of it.
pub fn unmapped(
    romfs: &Romfs,
    map: &MapName,
    book: &Book,
    floors: Option<&Floors>,
) -> Result<Vec<Warning>> {
    let opened = Map::open(romfs, map)?;
    let numbered = opened.rooms();
    let lookup = Lookup::of(romfs, map)?;
    let placed = opened.placements();
    let kinds: HashMap<u32, &Kind> = book.kinds.iter().map(|k| (k.hash, k)).collect();
    let rooms = rooms_on(book, map);
    let floor = |y: f32| floors.map(|f| f.at(y));
    let piece = |p: &Placement, hash: u64| Piece {
        hash: hash.to_string(),
        what: match kind_of(&p.name, kinds.get(&murmur3(&p.name)).copied()) {
            Some(kind) if kind != super::objects::Kind::Other => kind.name().to_owned(),
            _ => p.name.clone(),
        },
        at: p.pose.at,
        floor: floor(p.pose.at[1]),
    };
    let here: HashMap<u64, &Placement> =
        (placed.iter()).filter_map(|p| Some((p.hash?, p))).collect();
    let mapped = mapped(book, &rooms);
    let mut out = vec![];
    for puzzle in left(&puzzles(romfs)?, &here, &book.names(), &mapped) {
        let things: Vec<(u64, &Placement)> = (puzzle.moves.keys())
            .filter_map(|h| Some((*h, *here.get(h)?)))
            .collect();
        let at = middle(things.iter().map(|(_, p)| p.pose.at));
        let number = (things.iter())
            .find_map(|(h, _)| numbered.get(h).copied())
            .or_else(|| lookup.as_ref()?.near(at, WIDEN));
        let room = match number {
            Some(n) if lookup.is_some() => rooms.iter().find(|r| r.file.room == n),
            _ => rooms.iter().find(|r| r.node == **map),
        };
        let graph = murmur3(&puzzle.graph);
        out.push(Warning {
            id: format!("{graph:08x}"),
            at,
            floor: floor(at[1]),
            room: room.map(|r| r.file.name.clone()),
            leaf: room.map(|r| r.leaf.clone()),
            puzzle: Some(Unnamed {
                graph,
                name: puzzle.graph.clone(),
                pieces: things.iter().map(|(h, p)| piece(p, *h)).collect(),
                flags: puzzle.flags.iter().cloned().collect(),
            }),
        });
    }
    out.extend(cut_off(&rooms, floors.is_some()));
    Ok(out)
}

/// The graphs a room of the places `rooms` stand in says are mapped: one
/// note does for both ages' maps, which run the same graph.
fn mapped(book: &Book, rooms: &[&Room]) -> HashSet<u32> {
    let places: HashSet<&str> = rooms.iter().map(|r| r.folder.as_str()).collect();
    (book.rooms.iter())
        .filter(|r| places.contains(r.folder.as_str()))
        .flat_map(|r| r.file.mapped.iter().map(|m| m.graph))
        .collect()
}

/// The puzzles that move something `here` and that no rule names a flag or
/// a piece of, but for those `mapped`, by graph.
fn left<'p>(
    puzzles: &'p [Puzzle],
    here: &HashMap<u64, &Placement>,
    named: &Named,
    mapped: &HashSet<u32>,
) -> Vec<&'p Puzzle> {
    (puzzles.iter())
        .filter(|p| p.moves.keys().any(|h| here.contains_key(h)))
        .filter(|p| !p.moves.keys().any(|h| named.placements.contains(h)))
        .filter(|p| {
            !(p.flags.iter().filter_map(|f| flag_hash(f))).any(|f| named.flags.contains(&f))
        })
        .filter(|p| !mapped.contains(&murmur3(&p.graph)))
        .collect()
}

/// A sign on each zone outlined by hand in `rooms` that no link leads into:
/// what the app's red exits go by.
fn cut_off(rooms: &[&Room], dungeon: bool) -> Vec<Warning> {
    let into: HashSet<(u32, Key)> = (rooms.iter())
        .flat_map(|r| r.file.link.iter().map(|l| (l.to, l.to_part)))
        .collect();
    let mut out = vec![];
    for room in rooms {
        let zones = room.file.part.iter().filter(|p| !p.outline.is_empty());
        for p in zones.filter(|p| !into.contains(&(room.file.room, p.key))) {
            let names = room.file.part_names();
            let name = names.get(&p.key).copied().unwrap_or(&room.file.name);
            out.push(Warning {
                id: room_part(room.file.room, p.key),
                at: p.at.0,
                floor: p.floor.clone().filter(|_| dungeon),
                room: Some(name.to_owned()),
                leaf: Some(room.leaf.clone()),
                puzzle: None,
            });
        }
    }
    out
}

/// The middle of `points`.
fn middle(points: impl Iterator<Item = [f32; 3]> + Clone) -> [f32; 3] {
    let n = points.clone().count().max(1) as f32;
    [0, 1, 2].map(|k| points.clone().map(|p| p[k]).sum::<f32>() / n)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use zootr_game::known::map::INSIDE_THE_DEKU_TREE;
    use zootr_logic::rules::rooms::set_mapped;
    use zootr_logic::rules::rooms::write::deku_scratch;

    /// Room D's: a floor switch raises three lifts, and a chest appears.
    const LIFTS: &str = "Room_D_";

    fn lifts(signs: &[Warning]) -> Option<&Warning> {
        let is = |s: &&Warning| (s.puzzle.as_ref()).is_some_and(|p| p.name.contains(LIFTS));
        signs.iter().find(is)
    }

    fn signs(romfs: &Romfs, dir: &Path) -> Vec<Warning> {
        let book = Book::load_from(dir).unwrap();
        unmapped(romfs, INSIDE_THE_DEKU_TREE, &book, None).unwrap()
    }

    /// The Deku Tree's Room D has one sign, with its switch, lifts and
    /// chest. A rule that names one of its flags takes it away, and so
    /// does calling it mapped.
    #[test]
    fn a_puzzle_has_one_sign_until_a_rule_names_it_or_it_is_mapped() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let dir = deku_scratch("unmapped", &[]);
        let all = signs(&romfs, &dir);
        let sign = lifts(&all).unwrap();
        let puzzle = sign.puzzle.as_ref().unwrap();
        let count = |what: &str| puzzle.pieces.iter().filter(|p| p.what == what).count();
        assert_eq!(
            [count("switch"), count("platform"), count("chest")],
            [1, 3, 1]
        );
        assert_eq!((puzzle.pieces.len(), puzzle.flags.len()), (5, 2));

        let mut book = Book::load_from(&dir).unwrap();
        // The other one is the lobby web's too, whose sign it takes with it.
        let own = |f: &&String| {
            let has = |s: &&Warning| s.puzzle.as_ref().is_some_and(|p| p.flags.contains(f));
            all.iter().filter(has).count() == 1
        };
        let flag = flag_hash(puzzle.flags.iter().find(own).unwrap()).unwrap();
        let rule = zootr_logic::rules::parse(&format!("flag:#{flag:08x}")).unwrap();
        book.rooms[0].file.link[0].expr = rule;
        let named = unmapped(&romfs, INSIDE_THE_DEKU_TREE, &book, None).unwrap();
        assert!(lifts(&named).is_none());
        assert_eq!(named.len(), all.len() - 1);

        let leaf = sign.leaf.as_ref().unwrap();
        set_mapped(&dir, leaf, puzzle.graph, "a fake reason").unwrap();
        let left = signs(&romfs, &dir);
        assert!(lifts(&left).is_none());
        assert_eq!(left.len(), all.len() - 1);
    }

    /// A note in one age's room speaks for the other age's map, and for no
    /// other place's.
    #[test]
    fn a_mapped_note_does_for_both_ages() {
        needs_names!();
        let mut book = Book::load().unwrap();
        let folder = book.rooms[0].folder.clone();
        let other = book.rooms.iter().position(|r| r.folder != folder).unwrap();
        let mut twin = book.rooms[0].clone();
        twin.file.mapped = vec![zootr_logic::rules::rooms::Mapped {
            graph: 7,
            why: "a fake reason".into(),
            origin: Default::default(),
        }];
        book.rooms.push(twin);
        assert!(mapped(&book, &[&book.rooms[0]]).contains(&7));
        assert!(!mapped(&book, &[&book.rooms[other]]).contains(&7));
    }

    /// A zone drawn by hand has a sign until a link leads into it.
    #[test]
    fn a_zone_has_a_sign_until_a_link_leads_in() {
        needs_names!();
        let mut book = Book::load().unwrap();
        let link = (book.rooms.iter())
            .find_map(|r| r.file.link.first().cloned())
            .unwrap();
        let room = (book.rooms.iter_mut())
            .find(|r| !r.file.part.is_empty())
            .unwrap();
        room.file.part.truncate(1);
        room.file.part[0].outline = vec![vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]];
        room.file.link.clear();
        let key = room.file.part[0].key;
        let alone = cut_off(&[&*room], true);
        assert_eq!(alone.len(), 1);
        assert_eq!(alone[0].id, room_part(room.file.room, key));
        assert!(alone[0].puzzle.is_none());
        room.file.link.push(zootr_logic::rules::rooms::Link {
            to: room.file.room,
            to_part: key,
            ..link
        });
        assert!(cut_off(&[&*room], true).is_empty());
    }
}

//! A dungeon's room files, written from what derive traced over its maps.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::rules::Book;
use crate::rules::kinds::Kind;
use crate::rules::quote;
use crate::rules::rooms::{self, Flag, folder, tree};

use super::confirmed::split;
use super::inputs::Scope;
use super::locks::{Lock, flag_rule};
use super::seen::{Seen, link};
use super::{Jump, heat};

/// A scope's room files, each as its path and text, and the jumps between
/// its rooms.
pub(super) type Written = (Vec<(String, String)>, Vec<Jump>);

/// `needs` joined: each kept once, more than one in brackets with `and`.
pub(super) fn all_of(uses: &[&str]) -> String {
    let mut kept: Vec<&str> = vec![];
    for u in uses.iter().filter(|u| **u != crate::derive::ALWAYS) {
        if !kept.contains(u) {
            kept.push(u);
        }
    }
    match &kept[..] {
        [] => crate::derive::ALWAYS.to_owned(),
        [one] => (*one).to_owned(),
        many => many
            .iter()
            .map(|n| format!("({n})"))
            .collect::<Vec<_>>()
            .join(" and "),
    }
}

/// The ability word for holding a bean to plant.
const MAGIC_BEANS: &str = "magic-beans";

/// A check as a room file writes it.
pub(super) struct CheckOut {
    pub hash: u64,
    pub needs: String,
    pub why: String,
    pub guess: bool,
}

/// What derive traced over a dungeon's maps, for its room files.
#[derive(Default)]
pub(super) struct Traced<'k> {
    /// What was seen crossing from one room to another, by (from, to, via).
    pub seen: BTreeMap<(u32, u32, rooms::Via), Seen<'k>>,
    /// Each obstacle's flags, by its placement.
    pub locks: HashMap<u64, Vec<Lock>>,
    /// The rooms with a bomb flower in reach of each blast obstacle, by
    /// its placement: from there, lifting the flower blasts it.
    pub flowers: HashMap<u64, BTreeSet<u32>>,
    /// Each flag by its game name and map, with the kinds of what sets
    /// it: each age's map sets it with its own placements.
    pub flags: BTreeMap<(String, String), (Lock, Vec<&'k Kind>)>,
    /// Each room's checks.
    pub checks: BTreeMap<u32, Vec<CheckOut>>,
    /// Each room's exits and arrival spots, by key, with their names.
    pub spots: BTreeMap<(u32, &'static str), BTreeMap<u32, String>>,
    /// Each part's node, with its spot, why, and the hand region it stands for.
    pub parts: BTreeMap<u32, (rooms::Point, String, Option<String>)>,
    /// The quest step gating each placement a rule word promises.
    pub gates: HashMap<u64, super::quests::Gate>,
    /// The soils the child plants a bean in, by node.
    pub beans: BTreeMap<u32, BTreeSet<u64>>,
    /// Each bean plant's soil, by the plant: its ride needs the bean.
    pub plants: HashMap<u64, u64>,
}

/// Each room file of `scope` and the jumps between them, under
/// `place_path`. A room keeps its folder, whose name is the room's, and a
/// map's part its map's.
pub(super) fn scope_files(
    romfs: &Romfs,
    book: &Book,
    scope: &Scope,
    place_path: &str,
    numbered: &BTreeSet<u32>,
    traced: Traced<'_>,
    placed: &HashMap<u32, (u32, &Flag)>,
) -> Result<Written> {
    let maps: BTreeMap<u32, &str> = (scope.maps.iter())
        .filter_map(|(m, seed)| Some(((*seed)?, m.as_str())))
        .collect();
    // The crater's heat waits on hearts (hazards spec 1): dungeons only.
    let hot = match scope.is_area() {
        true => BTreeSet::new(),
        false => heat::hot_rooms(romfs, &scope.node)?,
    };
    let place = scope.place(&book.places);
    let map_leaf = |map: &str| {
        (place.and_then(|p| p.map_leaf(map)))
            .unwrap_or_else(|| format!("{place_path}/map-{}", folder(map)))
    };
    // A room keeps its folder, whose name is the room's.
    let room_leaf = |room: u32| {
        (book.rooms.iter())
            .find(|r| r.node == scope.node && r.file.room == room)
            .map(|r| r.leaf.clone())
    };
    let (files, jumps) = room_files(
        room_leaf, place_path, numbered, &maps, map_leaf, &hot, traced, placed,
    );
    Ok((files, jumps))
}

/// The derived files of `numbered` rooms, by path, sorted as the data
/// tree lists them, and each jump link at its narrowest. A dungeon room's
/// leaf is its `room-NN-<name>/` under `place` (its folder under the data
/// root), its room number the folder's: the one `room_leaf` finds it in,
/// whose name is the room's, else `room-NN/`. An area's room is the map
/// `maps` names for it, at that map's leaf in `map_leaf`, its number in
/// its spots. Derive names neither a check nor a room: a check's name is
/// in a checks.toml, a holder's label in `non-checks.toml`, and a room's
/// is its folder. `placed`
/// holds the flags an entry of yours places, written as yours rather than
/// traced. `hot` marks the rooms the data heats.
#[allow(clippy::too_many_arguments)]
pub(super) fn room_files(
    room_leaf: impl Fn(u32) -> Option<String>,
    place: &str,
    numbered: &BTreeSet<u32>,
    maps: &BTreeMap<u32, &str>,
    map_leaf: impl Fn(&str) -> String,
    hot: &BTreeSet<u32>,
    mut traced: Traced<'_>,
    placed: &HashMap<u32, (u32, &Flag)>,
) -> Written {
    let (mut files, mut jumps) = (vec![], vec![]);
    for &room in numbered {
        let leaf = match maps.get(&room) {
            Some(map) => map_leaf(map),
            None => (room_leaf(room))
                .unwrap_or_else(|| format!("{place}/{}", tree::room_folder(room, None))),
        };
        let mut spots = tree::header("spots");
        if maps.contains_key(&room) {
            writeln!(spots, "room = {room}").unwrap();
        }
        if hot.contains(&room) {
            spots += "hot = true\n";
        }
        let mut kinds: BTreeMap<&str, String> = BTreeMap::from([("spots", spots)]);
        let mut entry = |table: &str, fields: &[(&str, String)], guess: bool| {
            let kind = tree::kind_of(table).expect("every table derive writes has its kind");
            let out = kinds.entry(kind).or_insert_with(|| tree::header(kind));
            write!(out, "\n[[{table}]]\n").unwrap();
            for (k, v) in fields {
                writeln!(out, "{k} = {v}").unwrap();
            }
            if guess {
                out.push_str("guess = true\n");
            }
        };
        let mut nodes = vec![room];
        for (&n, (at, why, region)) in traced.parts.iter().filter(|(n, _)| split(**n).0 == room) {
            let key = quote(&split(n).1.to_string());
            let mut fields = vec![
                ("key", key),
                ("at", quote(&at.to_string())),
                ("why", quote(why)),
            ];
            fields.extend(region.as_deref().map(|r| ("region", quote(r))));
            entry("part", &fields, false);
            nodes.push(n);
        }
        for node in nodes {
            // Part `a` names no part.
            let part = |n: u32| Some(split(n).1).filter(|&k| k != rooms::MAIN);
            let in_part = |fields: &mut Vec<(&str, String)>| {
                fields.extend(part(node).map(|k| ("part", quote(&k.to_string()))));
            };
            let from_here = (node, 0, rooms::Via::Walk)..=(node, u32::MAX, rooms::Via::Event);
            for (&(_, to, via), s) in traced.seen.range(from_here) {
                if matches!(via, rooms::Via::Jump | rooms::Via::Hover) && s.puzzle.is_none() {
                    let (from, to, width, at) = (room, split(to).0, s.least, s.at);
                    jumps.push(Jump {
                        via,
                        from,
                        to,
                        width,
                        at,
                    });
                }
                let (needs, why, guess) = link(via, (node, to), s, &traced);
                let to_text = match (split(to), part(to)) {
                    ((r, _), None) => r.to_string(),
                    ((r, _), Some(k)) if r == room => quote(&k.to_string()),
                    ((r, _), Some(k)) => quote(&format!("{r}{k}")),
                };
                let mut fields: Vec<(&str, String)> = (part(node)
                    .map(|k| ("from", quote(&k.to_string()))))
                .into_iter()
                .collect();
                fields.extend([
                    ("to", to_text),
                    ("needs", quote(&needs)),
                    ("via", quote(via.word())),
                    ("why", quote(&why)),
                ]);
                entry("link", &fields, guess);
            }
            let mut here = traced.checks.remove(&node).unwrap_or_default();
            here.sort_by_key(|c| c.hash);
            for c in here {
                let mut fields = vec![
                    ("hash", c.hash.to_string()),
                    ("needs", quote(&c.needs)),
                    ("why", quote(&c.why)),
                ];
                in_part(&mut fields);
                entry("check", &fields, c.guess);
            }
            let mut set_here: Vec<&(Lock, Vec<&Kind>)> = (traced.flags.values())
                .filter(|(l, _)| l.room == Some(node) && !placed.contains_key(&l.hash()))
                .collect();
            set_here.sort_by_key(|(l, _)| l.hash());
            for (lock, kinds) in set_here {
                let (needs, why, guess) = flag_rule(lock, kinds);
                let mut fields = vec![
                    ("hash", format!("0x{:08x}", lock.hash())),
                    ("name", quote(&crate::derive::words(&lock.name))),
                    ("needs", quote(&needs)),
                    ("why", quote(&why)),
                ];
                in_part(&mut fields);
                if !lock.defeats.is_empty() {
                    let each: Vec<String> = lock.defeats.iter().map(u64::to_string).collect();
                    fields.push(("defeats", format!("[{}]", each.join(", "))));
                }
                entry("flag", &fields, guess);
            }
            let mut confirmed_here: Vec<&Flag> = (placed.values())
                .filter(|(r, _)| *r == node)
                .map(|(_, f)| *f)
                .collect();
            confirmed_here.sort_by_key(|f| f.hash);
            for f in confirmed_here {
                let mut fields = vec![
                    ("hash", format!("0x{:08x}", f.hash)),
                    ("name", quote(&f.name)),
                    ("needs", quote(&f.needs)),
                    ("why", quote(&format!("confirmed: {}", f.why))),
                ];
                fields.extend(f.part.map(|k| ("part", quote(&k.to_string()))));
                entry("flag", &fields, f.guess);
            }
            for soil in traced.beans.get(&node).into_iter().flatten() {
                let mut fields = vec![
                    ("soil", soil.to_string()),
                    ("needs", quote(MAGIC_BEANS)),
                    (
                        "why",
                        quote(&format!(
                            "the child plants a bean in soil {soil}: its plant carries the adult"
                        )),
                    ),
                ];
                in_part(&mut fields);
                entry("bean", &fields, false);
            }
            for table in ["exit", "arrival"] {
                for (hash, name) in traced.spots.get(&(node, table)).into_iter().flatten() {
                    let mut fields = vec![("hash", format!("0x{hash:08x}")), ("name", quote(name))];
                    in_part(&mut fields);
                    entry(table, &fields, false);
                }
            }
        }
        for (kind, text) in kinds {
            files.push((format!("{leaf}/{kind}{}", tree::DERIVED), text));
        }
    }
    files.sort_by(|(a, _), (b, _)| std::path::Path::new(a).cmp(std::path::Path::new(b)));
    (files, jumps)
}

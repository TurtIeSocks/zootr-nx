//! A dungeon's room files, written from what derive traced over its maps.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3};

use crate::rules::Book;
use crate::rules::kinds::Kind;
use crate::rules::quote;
use crate::rules::rooms::{self, Flag, folder, tree};

use super::confirmed::split;
use super::inputs::Scope;
use super::locks::{Lock, flag_rule};
use super::seen::{Seen, link};
use super::{Jump, grotto, heat};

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
/// The ability word for bugs to drop: a bottle to catch them in.
const BOTTLE: &str = "bottle";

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
    /// The climbs that take climbing, by placement: walls of ivy or
    /// grating, not ladders. Only where landmarks cut the floor.
    pub climb_walls: HashSet<u64>,
    /// Each flag by its game name and map, with the kinds of what sets
    /// it: each age's map sets it with its own placements.
    pub flags: BTreeMap<(String, String), (Lock, Vec<&'k Kind>)>,
    /// Each room's checks.
    pub checks: BTreeMap<u32, Vec<CheckOut>>,
    /// Each room's exits and arrival spots, by key, with their names.
    pub spots: BTreeMap<(u32, &'static str), BTreeMap<u32, String>>,
    pub parts: super::Parts,
    /// The quest step gating each placement a rule word promises.
    pub gates: HashMap<u64, super::quests::Gate>,
    /// The soils the child plants a bean in, by node.
    pub beans: BTreeMap<u32, BTreeSet<u64>>,
    /// The flags bugs dropped on a soil set, by the soil's node.
    pub bugs: BTreeMap<u32, BTreeSet<String>>,
    /// Each bean plant's soil, by the plant: its ride needs the bean.
    pub plants: HashMap<u64, u64>,
    /// Each grotto under a mouth, by the node Link lands on.
    pub grottos: Vec<super::grotto::Found>,
    /// Each named gossip stone by its name's hash, with its floor's node.
    pub stones: Vec<(u64, u32)>,
    /// The silver rupees taken from each node.
    pub rupees: BTreeMap<u32, Vec<super::silver::RupeeOut>>,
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
    let mut traced = traced;
    if place.is_some_and(|p| p.landmarks) {
        fewest_ways(&mut traced);
    }
    let (files, jumps) = room_files(
        room_leaf, place_path, numbered, &maps, map_leaf, &hot, traced, placed,
    );
    Ok((files, jumps))
}

/// Drops each way across a pair of parts that another way across it
/// makes needless ([`needless`]): a place cut by its landmarks keeps the
/// fewest ways (landmark derive spec, 3).
fn fewest_ways(traced: &mut Traced<'_>) {
    let ways: Vec<_> = (traced.seen.iter())
        .map(|(&k, s)| {
            let (needs, _, guess) = link(k.2, (k.0, k.1), s, traced);
            (k, needs, guess)
        })
        .collect();
    let mut drop = vec![];
    for pair in ways.chunk_by(|a, b| (a.0.0, a.0.1) == (b.0.0, b.0.1)) {
        let needs: Vec<(&str, bool)> = pair.iter().map(|w| (w.1.as_str(), w.2)).collect();
        let gone = needless(&needs).into_iter().zip(pair);
        drop.extend(gone.filter_map(|(g, w)| g.then_some(w.0)));
    }
    for k in drop {
        traced.seen.remove(&k);
    }
}

/// Of one pair's ways (each its needs and whether it's a guess, by via),
/// those another makes needless: one whose needs hold another's and more,
/// `(hover-boots) and (smash)` beside `smash`, and of two that need the
/// same, the later. A guess never drops a way that isn't one.
fn needless(ways: &[(&str, bool)]) -> Vec<bool> {
    let terms = |needs: &str| -> BTreeSet<String> {
        match needs {
            crate::derive::ALWAYS => BTreeSet::new(),
            n if n.starts_with('(') && n.ends_with(')') && n.contains(") and (") => {
                (n[1..n.len() - 1].split(") and ("))
                    .map(str::to_owned)
                    .collect()
            }
            n => BTreeSet::from([n.to_owned()]),
        }
    };
    let all: Vec<_> = ways.iter().map(|w| terms(w.0)).collect();
    (0..ways.len())
        .map(|i| {
            (0..ways.len()).any(|j| {
                let over = all[j].is_subset(&all[i]) && (all[j] != all[i] || j < i);
                j != i && over && (!ways[j].1 || ways[i].1)
            })
        })
        .collect()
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
    let mut sets: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for r in traced.rupees.values().flatten() {
        sets.entry(r.puzzle.clone()).or_default().push(r.rupee);
    }
    sets.values_mut().for_each(|v| v.sort_unstable());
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
        for fields in grotto::tables(room, &traced) {
            entry("grotto", &fields, false);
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
                let (needs, why, guess) = flag_rule(lock, kinds, &sets);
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
                in_part(&mut fields);
                entry("flag", &fields, f.guess);
            }
            for flag in traced.bugs.get(&node).into_iter().flatten() {
                let mut fields = vec![
                    ("hash", format!("0x{:08x}", murmur3(flag.as_bytes()))),
                    ("name", quote(&crate::derive::words(flag))),
                    ("needs", quote(BOTTLE)),
                    (
                        "why",
                        quote("bugs dropped from a bottle on its soil pop its Gold Skulltula"),
                    ),
                ];
                in_part(&mut fields);
                entry("flag", &fields, false);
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
            let mut rupees = traced.rupees.remove(&node).unwrap_or_default();
            rupees.sort_by_key(|r| r.rupee);
            for r in rupees {
                let mut fields = vec![
                    ("rupee", r.rupee.to_string()),
                    ("puzzle", quote(&r.puzzle)),
                    ("needs", quote(&r.needs)),
                    ("why", quote(&r.why)),
                ];
                in_part(&mut fields);
                entry("rupee", &fields, r.guess);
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

#[cfg(test)]
mod tests {
    use super::super::confirmed::node;
    use super::super::grotto::Found;
    use super::*;
    use zootr::known::hash;

    /// Across one pair a way needing more than another goes, and of two
    /// needing the same the first stays; an `or` stays two ways, and a
    /// guess leaves a way that isn't one.
    #[test]
    fn a_way_that_needs_more_across_the_same_pair_is_dropped() {
        let smash = [
            ("smash", false),
            ("smash", false),
            ("(hover-boots) and (smash)", false),
            ("swim", false),
        ];
        assert_eq!(needless(&smash), [false, true, true, false]);
        let guessed = [(crate::derive::ALWAYS, true), ("jump", false)];
        assert_eq!(needless(&guessed), [false, false]);
        let free = [(crate::derive::ALWAYS, false), ("jump", false)];
        assert_eq!(needless(&free), [false, true]);
    }

    /// A grotto is written in its map's spots: its mouth, its parts by
    /// key (its landing first), and the checks and stones in them.
    #[test]
    fn a_grotto_is_written_with_its_parts_and_stones() {
        let n = |k: u16| node(3, rooms::Key(k));
        let mut traced = Traced::default();
        let at = |y: f32| (rooms::Point([1.0, y, 2.0]), "x".to_owned(), None);
        traced
            .parts
            .extend([(n(2), at(80.0)), (n(7), at(80.0)), (n(8), at(99.5))]);
        traced.grottos.push(Found {
            mouth: [-26.5, 100.0, 12.25],
            land: n(7),
        });
        let check = |hash| CheckOut {
            hash,
            needs: "always".into(),
            why: "x".into(),
            guess: false,
        };
        traced.checks.insert(n(2), vec![check(5)]);
        traced.checks.insert(n(8), vec![check(6)]);
        for (a, b) in [(n(7), n(2)), (n(7), n(8))] {
            traced
                .seen
                .insert((a, b, rooms::Via::Walk), Seen::default());
        }
        traced
            .stones
            .extend([(hash("FakeStone"), n(7)), (hash("FakeOut"), n(8))]);
        let maps = BTreeMap::from([(3, "FakeHill_Child")]);
        let leaf = |m: &str| format!("areas/fake-hill/{m}");
        let (files, _) = room_files(
            |_| None,
            "areas/fake-hill",
            &BTreeSet::from([3]),
            &maps,
            leaf,
            &BTreeSet::new(),
            traced,
            &HashMap::new(),
        );
        let (_, spots) = (files.iter())
            .find(|(p, _)| p.ends_with(&format!("spots{}", tree::DERIVED)))
            .unwrap();
        let grotto = format!(
            "[[grotto]]\nmouth = \"-26.5,100,12.25\"\nparts = [\"h\", \"c\"]\nchecks = [5]\nstones = [{}]\n",
            hash("FakeStone")
        );
        assert!(spots.contains(&grotto), "{spots}");
    }
}

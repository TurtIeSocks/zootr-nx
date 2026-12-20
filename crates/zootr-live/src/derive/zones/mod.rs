//! The clean slate's writer (shippable logic spec, "Step 2 in detail"):
//! a place whose `place.toml` says `zones = true` has its derived files
//! written from [`Parts`], in place of today's rooms. Every other place
//! stays with today's derive.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use self::hand::Hand;
use self::rooms::Node;
use super::rooms::floor::Floor;
use super::rooms::inputs::Whole;
use super::rooms::{Derived, Scope};
use crate::map::zone_links::{Parts, parts, parts_both};
use crate::rules::kinds::Kind;
use crate::rules::rooms::{Key, MAIN, Place, Point, Via, tree};
use crate::rules::{Book, quote};

mod checks;
mod flags;
mod hand;
mod links;
mod pulls;
mod rooms;
mod shut;
mod spots;

/// A dungeon map's parts as the writer reads one both ages enter, at the
/// child's reach or the adult's (`child`), before your entries: the
/// engine's links with the hook's pulls, the parts cut by room
/// ([`rooms::cut`]). Each part's room, by part, beside them.
pub fn read(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    child: bool,
) -> Result<(Parts, Vec<Option<u32>>)> {
    let mut parts = parts_both(romfs, game, map, child)?;
    let pulls = pulls::pulls(romfs, map, &parts)?;
    parts.links.extend(pulls);
    let zones: Vec<Option<u32>> = parts.floor.zones.iter().map(|z| z.room).collect();
    let cut = rooms::cut(&zones, &parts.part, &parts.links);
    parts.part = cut.part;
    parts.count = cut.count;
    Ok((parts, cut.room))
}

/// Whether `scope` is written from zones: its place in `places` says so.
pub fn writes(scope: &Scope, places: &[Place]) -> bool {
    scope.place(places).is_some_and(|p| p.zones)
}

/// The derived files of `scope`, whose place derives from zones: an
/// area's maps, each one room, or a dungeon's map, cut by its zones'
/// rooms ([`rooms::cut`]); each room's parts, the links between them, its
/// spots and its checks. A check no written part holds
/// is named in `roomless`.
pub fn derive(
    romfs: &Romfs,
    game: &Path,
    scope: &Scope,
    book: &Book,
    flagmap: &crate::flagmap::Graph,
) -> Result<Derived> {
    anyhow::ensure!(
        scope.is_area() || scope.maps.len() == 1,
        "{}: the zones writer writes a dungeon of one map, and it has {}",
        scope.label,
        scope.maps.len()
    );
    let place = scope
        .place(&book.places)
        .with_context(|| format!("{}: no place holds it", scope.label))?;
    let age = rooms::age(scope, &book.insides, place.zones_reach)?;
    let whole = Whole::of(romfs)?;
    let kinds: HashMap<u32, &Kind> = book.kinds.iter().map(|k| (k.hash, k)).collect();
    let mut out = Derived {
        place: place.path(),
        ..Derived::default()
    };
    out.kept = (place.zones_skip.iter())
        .filter_map(|m| place.map_leaf(m))
        .collect();
    let zoned = scope
        .maps
        .iter()
        .filter(|(m, _)| !place.zones_skip.contains(m));
    for (map, seed) in zoned {
        // An area's map is one room, at its leaf; a dungeon's rooms are
        // its folders, else `room-NN`.
        let leaf = |room: u32| -> Result<String> {
            match seed {
                Some(_) => place
                    .map_leaf(map)
                    .with_context(|| format!("{}: no leaf for {map}", place.folder)),
                None => Ok((book.rooms.iter())
                    .find(|r| r.node == scope.node && r.file.room == room)
                    .map_or_else(
                        || format!("{}/room-{room:02}", place.path()),
                        |r| r.leaf.clone(),
                    )),
            }
        };
        let folders: BTreeSet<u32> = match seed {
            Some(room) => BTreeSet::from([*room]),
            None => (book.rooms.iter())
                .filter(|r| r.node == scope.node)
                .map(|r| r.file.room)
                .collect(),
        };
        let leaves: Vec<(u32, String)> = (folders.iter())
            .map(|&r| Ok((r, leaf(r)?)))
            .collect::<Result<_>>()?;
        let mut parts = match age.both {
            true => parts_both(romfs, game, map, age.child == Some(true))?,
            false => parts(romfs, game, map, age.child)?,
        };
        let pulls = pulls::pulls(romfs, map, &parts)?;
        parts.links.extend(pulls);
        let room_of = match seed {
            Some(room) => vec![Some(*room); parts.count],
            None => {
                let zones: Vec<Option<u32>> = parts.floor.zones.iter().map(|z| z.room).collect();
                let cut = rooms::cut(&zones, &parts.part, &parts.links);
                if !cut.roomless.is_empty() {
                    let at: Vec<String> = (cut.roomless.iter())
                        .map(|&z| Point(parts.floor.zones[z].label).to_string())
                        .collect();
                    out.warnings.push(format!(
                        "{map}: {} zones no room holds, left out: {}",
                        at.len(),
                        at.join("; ")
                    ));
                }
                parts.part = cut.part;
                parts.count = cut.count;
                cut.room
            }
        };
        // What stands in front of a holder, and the doors shut until a
        // flag, as today's derive reads them.
        let blockers = Floor::of(romfs, game, map, *seed, &kinds)?;
        let area = scope.is_area();
        shut::shut(
            romfs, map, book, &whole, flagmap, &mut parts, &blockers, area, &room_of,
        )?;
        let mut hand = vec![];
        let mut pins = vec![];
        for (room, leaf) in &leaves {
            hand.extend(hand::links(book, leaf, &parts)?);
            let across = seed.is_none();
            pins.push((leaf, hand::pins(book, leaf, *room, across, &parts)?));
        }
        let all_pins: Vec<&hand::Pin> = pins.iter().flat_map(|(_, p)| p).collect();
        let home = *seed;
        let on_way = &|a, b| blockers.on_body(a, b);
        let none = BTreeSet::new();
        let first = Lettered::of(&parts, &room_of, &hand, &all_pins, &none);
        let mut set = vec![];
        let gone = {
            let on = spots::On {
                romfs,
                scope,
                book,
                whole: &whole,
                map,
                parts: &parts,
                lettered: &first,
            };
            let part_of: BTreeMap<Node, usize> = (first.node.iter().enumerate())
                .filter_map(|(p, n)| Some(((*n)?, p)))
                .collect();
            let moves = links::moves(&parts.links, &parts.part, &first.node, &hand)?;
            let taken = checks::checks(
                romfs,
                map,
                &parts,
                &first,
                home,
                &whole,
                on_way,
                &mut vec![],
            )?;
            let placed = on.placed(&mut vec![])?;
            // The flags your entries and the written rules name.
            let yours = (book.rooms.iter())
                .filter(|r| leaves.iter().any(|(_, l)| *l == r.leaf))
                .flat_map(|r| {
                    let checks = r.file.check.iter().map(|c| (&c.origin, c.needs.as_str()));
                    let links = r.file.link.iter().map(|l| (&l.origin, l.needs.as_str()));
                    let spots = r.spots.link.iter().map(|l| (&l.origin, l.needs.as_str()));
                    checks.chain(links).chain(spots).collect::<Vec<_>>()
                })
                .filter(|(o, _)| !o.path.contains(tree::DERIVED))
                .map(|(_, n)| n.to_owned());
            let written =
                (taken.iter().map(|t| t.needs.clone())).chain(moves.iter().map(|m| m.needs()));
            let needs: Vec<String> = yours.chain(written).collect();
            let named = flags::named(needs.iter().map(String::as_str));
            let mut unset = vec![];
            set = flags::sets(
                romfs, map, book, &whole, flagmap, &parts, &named, &mut unset,
            )?;
            if !unset.is_empty() {
                let each: Vec<String> = unset.iter().map(|h| format!("#{h:08x}")).collect();
                out.warnings.push(format!(
                    "{map}: flags named that no setter on a part sets: {}",
                    each.join(", ")
                ));
            }
            let mut held: BTreeSet<usize> = (taken.iter().map(|t| t.node))
                .chain(placed.keys().map(|(n, _)| Node::of(*n)))
                .chain(on.regions().into_keys())
                .filter_map(|n| part_of.get(&n).copied())
                .collect();
            held.extend(all_pins.iter().map(|p| p.part));
            held.extend(hand.iter().flat_map(|h| [h.from, h.to]));
            held.extend(parts.starts.iter().map(|&z| parts.part[z]));
            held.extend(set.iter().map(|f| f.part));
            let joined: Vec<(usize, usize)> = (moves.iter())
                .map(|m| (part_of[&m.from], part_of[&m.to]))
                .collect();
            bare(parts.count, &held, &joined)
        };
        out.warnings.push(format!(
            "{map}: {} parts hold nothing and lead nowhere, unwritten",
            first
                .node
                .iter()
                .enumerate()
                .filter(|(p, n)| n.is_some() && gone.contains(p))
                .count()
        ));
        let lettered = Lettered::of(&parts, &room_of, &hand, &all_pins, &gone);
        let moves = links::moves(&parts.links, &parts.part, &lettered.node, &hand)?;
        let mut never = vec![];
        let taken = checks::checks(
            romfs, map, &parts, &lettered, home, &whole, on_way, &mut never,
        )?;
        let held: Vec<(Node, u64)> = taken.iter().map(|t| (t.node, t.hash)).collect();
        let on = spots::On {
            romfs,
            scope,
            book,
            whole: &whole,
            map,
            parts: &parts,
            lettered: &lettered,
        };
        let placed = on.placed(&mut out.exitless)?;
        let written: BTreeSet<u32> = folders.iter().copied().chain(lettered.rooms()).collect();
        for room in written {
            let mut files = Files::new(seed.map(|_| room));
            on.write(room, &moves, &held, &placed, &mut files);
            for m in moves.iter().filter(|m| m.from.room == room) {
                let mut fields: Vec<(&str, String)> = from(m.from.key).into_iter().collect();
                fields.extend([
                    ("to", to(room, m.to)),
                    ("needs", quote(&m.needs())),
                    ("via", quote(m.via.word())),
                    ("why", quote(&m.why())),
                ]);
                files.entry("link", &fields, m.guess());
            }
            for t in taken.iter().filter(|t| t.node.room == room) {
                let mut fields = vec![
                    ("hash", t.hash.to_string()),
                    ("needs", quote(&t.needs)),
                    ("why", quote(&t.why)),
                ];
                fields.extend(spots::part(t.node.key));
                files.entry("check", &fields, t.guess);
            }
            for f in &set {
                let Some(n) = lettered.node[f.part].filter(|n| n.room == room) else {
                    continue;
                };
                let mut fields = vec![
                    ("hash", format!("0x{:08x}", f.hash)),
                    ("name", quote(&f.name)),
                    ("needs", quote(&f.needs)),
                    ("why", quote(&f.why)),
                ];
                fields.extend(spots::part(n.key));
                if !f.defeats.is_empty() {
                    let each: Vec<String> = f.defeats.iter().map(u64::to_string).collect();
                    fields.push(("defeats", format!("[{}]", each.join(", "))));
                }
                files.entry("flag", &fields, f.guess);
            }
            out.files.extend(files.at(&leaf(room)?));
        }
        out.warnings.push(format!(
            "{map}: {} parts, {} written; {} links, {} checks, {} never",
            parts.count,
            lettered.count(),
            moves.len(),
            taken.len(),
            never.len()
        ));
        out.warnings.push(tally(&parts, &lettered, &moves));
        out.roomless.extend(never);
        for (leaf, pins) in &pins {
            out.warnings.extend(hand::moved(leaf, pins, &lettered));
        }
    }
    out.files
        .sort_by(|(a, _), (b, _)| Path::new(a).cmp(Path::new(b)));
    Ok(out)
}

/// A map's written moves and the engine's links by kind, and its written
/// parts by floor area, for the warnings.
fn tally(parts: &Parts, lettered: &Lettered, moves: &[links::Move]) -> String {
    let count = |vias: &mut dyn Iterator<Item = Via>| {
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        vias.for_each(|v| *by.entry(v.word()).or_default() += 1);
        let words: Vec<String> = by.iter().map(|(w, n)| format!("{w} {n}")).collect();
        words.join(", ")
    };
    let areas = parts.areas();
    let written: Vec<f32> = (0..parts.count)
        .filter(|&p| lettered.node[p].is_some())
        .map(|p| areas[p])
        .collect();
    let under = |m2: f32| written.iter().filter(|&&a| a < m2).count();
    format!(
        "written moves by via: {}; the engine's links by via: {}; written parts under 1, 10, 100 m^2: {}, {}, {}",
        count(&mut moves.iter().map(|m| m.via)),
        count(&mut parts.links.iter().map(|l| l.via)),
        under(1.0),
        under(10.0),
        under(100.0)
    )
}

/// A table's `from` field for part `k`: none for the main part.
fn from(k: Key) -> Option<(&'static str, String)> {
    (k != MAIN).then(|| ("from", quote(&k.to_string())))
}

/// A link's `to`, in a file of room `here`, for written part `n`: its
/// room's number for its main part, else the part's key, after its
/// room's number where that's another room.
fn to(here: u32, n: Node) -> String {
    match (n.key == MAIN, n.room == here) {
        (true, _) => n.room.to_string(),
        (false, true) => quote(&n.key.to_string()),
        (false, false) => quote(&format!("{}{}", n.room, n.key)),
    }
}

/// The parts of a map that are written, each lettered by its floor area
/// within its room, largest first, with a spot inside it: those Link
/// reaches from a part he arrives in, by any chain of the engine's moves
/// and your spot links at any price ([`reached`]), and each one of your
/// entries pins by a spot on its floor ([`hand::pins`]), reached or not.
/// A part no room holds isn't written. The engine's numbers shift as its
/// zones do, so a part is only ever named by its room, its letter and its
/// spot.
struct Lettered {
    /// Each of the engine's parts' room and key, where it's written.
    pub node: Vec<Option<Node>>,
    /// Each written part's spot, by its room and its key.
    pub at: BTreeMap<u32, Vec<[f32; 3]>>,
    /// The written parts no way in reaches: written for a pin.
    pub unreached: BTreeSet<Node>,
}

impl Lettered {
    /// The written parts of `parts`, each in its room in `room` (by
    /// part).
    pub fn of(
        parts: &Parts,
        room: &[Option<u32>],
        hand: &[Hand],
        pins: &[&hand::Pin],
        gone: &BTreeSet<usize>,
    ) -> Self {
        let starts = parts.starts.iter().map(|&z| parts.part[z]);
        let moves = (parts.links.iter()).map(|l| (parts.part[l.from], parts.part[l.to], l.via));
        let reached = reached(parts.count, starts, moves, hand);
        let pinned: BTreeSet<usize> = pins.iter().map(|p| p.part).collect();
        let graph = parts.floor.level.graph();
        let zones = &parts.floor.zones;
        // A part's spot: the middle of its largest zone whose own floor
        // lies there.
        let spot = |p: usize| {
            let mut own: Vec<usize> = (0..zones.len()).filter(|&z| parts.part[z] == p).collect();
            own.sort_by(|&a, &b| zones[b].area.total_cmp(&zones[a].area));
            let on = |z: &&usize| {
                let face = graph.locate(zones[**z].label);
                face.and_then(|s| parts.floor.zone[s.face]) == Some(**z)
            };
            let z = own.iter().find(on).or(own.first()).copied();
            z.map_or([0.0; 3], |z| zones[z].label)
        };
        let areas = parts.areas();
        let mut order: Vec<(u32, usize, [f32; 3])> = (0..parts.count)
            .filter(|&p| (reached[p] || pinned.contains(&p)) && !gone.contains(&p))
            .filter_map(|p| Some((room[p]?, p, spot(p))))
            .collect();
        order.sort_by(|(ra, a, sa), (rb, b, sb)| {
            (ra.cmp(rb))
                .then(areas[*b].total_cmp(&areas[*a]))
                .then(sa[0].total_cmp(&sb[0]))
                .then(sa[2].total_cmp(&sb[2]))
        });
        let mut node = vec![None; parts.count];
        let mut at: BTreeMap<u32, Vec<[f32; 3]>> = BTreeMap::new();
        let mut unreached = BTreeSet::new();
        for (room, p, spot) in order {
            let here = at.entry(room).or_default();
            let key = Key(u16::try_from(here.len()).expect("fewer parts than keys"));
            here.push(spot);
            let n = Node { room, key };
            node[p] = Some(n);
            if !reached[p] {
                unreached.insert(n);
            }
        }
        Self {
            node,
            at,
            unreached,
        }
    }

    /// Whether a way in reaches written part `n`.
    pub fn reached(&self, n: Node) -> bool {
        !self.unreached.contains(&n)
    }

    /// The written part at `at`, where it's written.
    pub fn node_at(&self, parts: &Parts, at: [f32; 3]) -> Option<Node> {
        parts.at(at).and_then(|p| self.node[p])
    }

    /// Written part `n`'s spot.
    pub fn spot(&self, n: Node) -> Option<[f32; 3]> {
        self.at.get(&n.room)?.get(usize::from(n.key.0)).copied()
    }

    /// Room `room`'s written parts, by key.
    pub fn of_room(&self, room: u32) -> impl Iterator<Item = (Node, [f32; 3])> + '_ {
        (self.at.get(&room).into_iter().flatten().enumerate()).map(move |(i, &at)| {
            let key = Key(u16::try_from(i).expect("fewer parts than keys"));
            (Node { room, key }, at)
        })
    }

    /// The rooms with a written part.
    pub fn rooms(&self) -> impl Iterator<Item = u32> + '_ {
        self.at.keys().copied()
    }

    /// How many parts are written.
    pub fn count(&self) -> usize {
        self.at.values().map(Vec::len).sum()
    }

    /// The room of the written part whose spot lies nearest `at`.
    pub fn nearest_room(&self, at: [f32; 3]) -> Option<u32> {
        (self.at.iter())
            .flat_map(|(&room, spots)| {
                spots
                    .iter()
                    .map(move |s| (room, crate::nav::graph::dist(*s, at)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(room, _)| room)
    }
}

/// Which of `count` parts hold nothing and lead nowhere, and go unwritten
/// with every link to and from them: a part not `held` (by a check, a
/// way out or in, your pin or spot link, a flag set there) whose `links`
/// join it to one other part at most, again until none is left. A bare
/// part between two others stays: it may be the way through.
fn bare(count: usize, held: &BTreeSet<usize>, links: &[(usize, usize)]) -> BTreeSet<usize> {
    let mut gone = BTreeSet::new();
    loop {
        let mut next = vec![BTreeSet::new(); count];
        for &(a, b) in links {
            if a != b && !gone.contains(&a) && !gone.contains(&b) {
                next[a].insert(b);
                next[b].insert(a);
            }
        }
        let more: Vec<usize> = (0..count)
            .filter(|p| !gone.contains(p) && !held.contains(p) && next[*p].len() <= 1)
            .collect();
        if more.is_empty() {
            return gone;
        }
        gone.extend(more);
    }
}

/// Which of `count` parts Link reaches from `starts`, by any chain of the
/// engine's `moves` (from part, to part, via) and your links in `hand`:
/// one that needs `never` cuts the engine's moves its way.
fn reached(
    count: usize,
    starts: impl Iterator<Item = usize>,
    moves: impl Iterator<Item = (usize, usize, Via)>,
    hand: &[Hand],
) -> Vec<bool> {
    let cut: BTreeSet<(usize, usize, Via)> = (hand.iter())
        .filter(|h| h.never())
        .map(|h| (h.from, h.to, h.link.via))
        .collect();
    let mut next: BTreeSet<(usize, usize)> = (moves.filter(|m| !cut.contains(m)))
        .map(|(a, b, _)| (a, b))
        .collect();
    next.extend(hand.iter().filter(|h| !h.never()).map(|h| (h.from, h.to)));
    let mut reached = vec![false; count];
    let mut todo: Vec<usize> = starts.collect();
    todo.iter().for_each(|&p| reached[p] = true);
    while let Some(p) = todo.pop() {
        for &(_, b) in next.range((p, 0)..(p + 1, 0)) {
            if !reached[b] {
                reached[b] = true;
                todo.push(b);
            }
        }
    }
    reached
}

/// A leaf's derived files as they're written, by kind.
struct Files(BTreeMap<&'static str, String>);

impl Files {
    /// Its spots file, which every leaf has, with an area map's room: a
    /// dungeon's room is its folder's.
    fn new(room: Option<u32>) -> Self {
        let mut spots = tree::header("spots");
        if let Some(room) = room {
            writeln!(spots, "room = {room}").expect("a string takes it");
        }
        Self(BTreeMap::from([("spots", spots)]))
    }

    /// A `[[table]]` of `fields`, in its kind's file.
    fn entry(&mut self, table: &str, fields: &[(&str, String)], guess: bool) {
        let kind = tree::kind_of(table).expect("every table the writer writes has its kind");
        let out = self.0.entry(kind).or_insert_with(|| tree::header(kind));
        write!(out, "\n[[{table}]]\n").expect("a string takes it");
        for (k, v) in fields {
            writeln!(out, "{k} = {v}").expect("a string takes it");
        }
        if guess {
            out.push_str("guess = true\n");
        }
    }

    /// Each file by its path under the leaf `leaf`.
    fn at(self, leaf: &str) -> impl Iterator<Item = (String, String)> {
        (self.0.into_iter())
            .map(move |(kind, text)| (format!("{leaf}/{kind}{}", tree::DERIVED), text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up area of one map, its place derived from zones or not.
    fn fake_hill(zones: bool) -> (Scope, Place) {
        let scope = Scope {
            node: "FakeHill".into(),
            label: "Fake Hill".into(),
            maps: vec![("FakeHill_Child".into(), Some(1))],
            boss: None,
        };
        let place = Place {
            folder: "fake-hill".into(),
            name: "Fake Hill".into(),
            derived: true,
            drawn: false,
            zones,
            zones_skip: vec![],
            zones_reach: None,
            rooms: None,
            maps: vec![("map-child".into(), "FakeHill_Child".into())],
            water: None,
            keys: vec![],
            origin: Default::default(),
        };
        (scope, place)
    }

    /// A place that says `zones` goes to the zones writer, and every other
    /// scope, one no place holds too, to today's.
    #[test]
    fn a_zones_place_takes_the_zones_writer_and_every_other_todays() {
        let (scope, zoned) = fake_hill(true);
        assert!(writes(&scope, &[zoned]));
        let (scope, plain) = fake_hill(false);
        assert!(!writes(&scope, std::slice::from_ref(&plain)));
        assert!(!writes(&scope, &[]));
    }

    /// Kakariko's child map: every part Link arrives in is written, and
    /// each your links lead to from a written one, and each your entries
    /// pin; the letters run by floor area, largest first, and each part's
    /// spot lies in it. Every check today's derive lists there is written once
    /// at least, its need its holder's alone: no way's word.
    #[test]
    fn kakarikos_child_map_is_lettered_largest_first_and_its_checks_placed() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = crate::known::map::KAKARIKO_VILLAGE_CHILD.get();
        let parts = parts(&romfs, game, map, None).unwrap();
        let book = Book::load().unwrap();
        let leaf = "areas/kakariko-village/map-child";
        let hand = hand::links(&book, leaf, &parts).unwrap();
        let pins = hand::pins(&book, leaf, 0, false, &parts).unwrap();
        assert!(!hand.is_empty() && !pins.is_empty());
        let pinned: Vec<&hand::Pin> = pins.iter().collect();
        let gone = BTreeSet::new();
        let lettered = Lettered::of(&parts, &vec![Some(0); parts.count], &hand, &pinned, &gone);
        assert!(pins.iter().all(|p| lettered.node[p.part].is_some()));
        let led = |h: &Hand| lettered.node[h.from].is_none() || lettered.node[h.to].is_some();
        assert!(hand.iter().all(led));
        assert!(
            parts
                .starts
                .iter()
                .all(|&z| lettered.node[parts.part[z]].is_some())
        );
        let areas = parts.areas();
        let mut by_key: Vec<(Node, usize)> = (0..parts.count)
            .filter_map(|p| Some((lettered.node[p]?, p)))
            .collect();
        by_key.sort_unstable();
        assert!(by_key.windows(2).all(|w| areas[w[0].1] >= areas[w[1].1]));
        for (n, p) in by_key {
            let at = lettered.spot(n).unwrap();
            assert_eq!(parts.at(at), Some(p), "part {} at {at:?}", n.key);
        }
        let whole = Whole::of(&romfs).unwrap();
        let kinds: HashMap<u32, &Kind> = book.kinds.iter().map(|k| (k.hash, k)).collect();
        let blockers = Floor::of(&romfs, game, map, Some(0), &kinds).unwrap();
        let mut never = vec![];
        let on = &|a, b| blockers.on_body(a, b);
        let taken = checks::checks(
            &romfs,
            map,
            &parts,
            &lettered,
            Some(0),
            &whole,
            on,
            &mut never,
        )
        .unwrap();
        let level = &parts.floor.level;
        let listed: BTreeSet<u64> = (whole.checks.iter())
            .filter(|c| (whole.placements(c.hash).into_iter()).any(|h| level.placement(h).is_ok()))
            .map(|c| c.hash)
            .collect();
        let written: BTreeSet<u64> = taken.iter().map(|t| t.hash).collect();
        assert_eq!(written, listed);
        let ways = ["hover-jump", "door-", "swim and", "lens", "hookshot and"];
        for t in &taken {
            assert!(
                !ways.iter().any(|w| t.needs.contains(w)),
                "{}: {}",
                t.hash,
                t.needs
            );
        }
        let skulltula = |t: &&checks::Taken| t.needs.starts_with("kill-gold-skulltula");
        assert!(taken.iter().filter(skulltula).count() >= 4);
    }

    /// Your link's far end is reached, the engine's moves carry on from
    /// it, and one that needs `never` cuts the move it names.
    #[test]
    fn reach_runs_through_your_links_and_stops_at_your_nevers() {
        let moves = [(0, 1, Via::Drop), (2, 3, Via::Walk), (4, 5, Via::Jump)];
        let drop = hand::fake("1,0,1", "2,0,1", "always", "climb");
        let cut = hand::fake("1,0,1", "2,0,1", "never", "drop");
        let links = [
            Hand {
                from: 1,
                to: 2,
                link: &drop,
            },
            Hand {
                from: 0,
                to: 1,
                link: &cut,
            },
        ];
        let reach = |hand: &[Hand]| reached(6, [0, 4].into_iter(), moves.into_iter(), hand);
        assert_eq!(reach(&links[..1]), [true, true, true, true, true, true]);
        assert_eq!(reach(&links), [true, false, false, false, true, true]);
    }

    /// A zones place's leaf left out keeps its derived files as they
    /// were, and every other leaf's are written anew.
    #[test]
    fn a_leaf_left_out_of_zones_keeps_its_derived_files() {
        let dir = std::env::temp_dir().join(format!("zones-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let hill = "areas/fake-hill/map-adult";
        let write = |rel: &str, text: &str| {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).ok();
        write(&format!("{hill}/spots.derived.toml"), "old adult");
        write(
            &format!("{hill}/map-burned/spots.derived.toml"),
            "burned as it was",
        );
        write(
            &format!("{hill}/map-burned/links.derived.toml"),
            "burned links as they were",
        );
        let derived = Derived {
            place: "areas/fake-hill".into(),
            files: vec![(format!("{hill}/spots.derived.toml"), "zones".into())],
            kept: vec![format!("{hill}/map-burned")],
            ..Derived::default()
        };
        crate::derive::rooms::files::put(&dir, &derived).unwrap();
        assert_eq!(
            read(&format!("{hill}/spots.derived.toml")).as_deref(),
            Some("zones")
        );
        let burned = read(&format!("{hill}/map-burned/spots.derived.toml"));
        assert_eq!(burned.as_deref(), Some("burned as it was"));
        let links = read(&format!("{hill}/map-burned/links.derived.toml"));
        assert_eq!(links.as_deref(), Some("burned links as they were"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A leaf's tables go to their kinds' files, each under its header,
    /// the spots file first with its room.
    #[test]
    fn a_leafs_tables_go_to_their_kinds_files() {
        let mut files = Files::new(Some(3));
        files.entry("link", &[("to", "\"b\"".into())], true);
        files.entry("part", &[("key", "\"b\"".into())], false);
        let files: Vec<(String, String)> = files.at("areas/fake-hill/map-child").collect();
        let [(links, link), (spots, spot)] = &files[..] else {
            panic!("{files:?}");
        };
        assert_eq!(links, "areas/fake-hill/map-child/links.derived.toml");
        assert_eq!(spots, "areas/fake-hill/map-child/spots.derived.toml");
        assert!(
            link.ends_with("\n[[link]]\nto = \"b\"\nguess = true\n"),
            "{link}"
        );
        assert!(spot.starts_with(&tree::header("spots")), "{spot}");
        assert!(
            spot.ends_with("room = 3\n\n[[part]]\nkey = \"b\"\n"),
            "{spot}"
        );
    }

    /// A dungeon's spots file says no room, its folder numbers it, and an
    /// area's says its map's.
    #[test]
    fn a_dungeons_spots_file_says_no_room_and_an_areas_does() {
        let spots = |room| {
            let files: Vec<(String, String)> = Files::new(room).at("areas/fake-cave").collect();
            files[0].1.clone()
        };
        assert!(
            spots(Some(3)).contains("\nroom = 3\n"),
            "{}",
            spots(Some(3))
        );
        let cave = spots(None);
        assert!(!cave.contains("room ="), "{cave}");
        assert_eq!(cave, tree::header("spots"));
    }

    /// A link's far end: its room's number for another room's main part,
    /// the number and letter for another part there, the letter alone for
    /// a part of its own room, and its own number for its own main part.
    #[test]
    fn a_links_far_end_names_its_room_where_its_another() {
        let n = |room, key| Node {
            room,
            key: Key(key),
        };
        assert_eq!(to(1, n(5, 0)), "5");
        assert_eq!(to(1, n(5, 1)), "\"5b\"");
        assert_eq!(to(1, n(1, 1)), "\"b\"");
        assert_eq!(to(1, n(1, 0)), "1");
    }

    /// The Well, from the dump: read as a child's dungeon, every room
    /// folder its place has gets a spots file with no room line, and the
    /// hall's links carry the words of both its locked doors, into the
    /// inner rooms west and east.
    #[test]
    fn the_wells_rooms_each_get_their_files_and_the_hall_its_doors() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let book = Book::load().unwrap();
        let scope = Scope::of(&romfs, "bottom-of-the-well").unwrap();
        let flagmap = crate::flagmap::Graph::dev().unwrap();
        let out = derive(&romfs, game, &scope, &book, &flagmap).unwrap();
        let file = |path: &str| (out.files.iter()).find(|(p, _)| p == path).map(|(_, t)| t);
        let folders: Vec<&str> = (book.rooms.iter())
            .filter(|r| r.node == scope.node)
            .map(|r| r.leaf.as_str())
            .collect();
        assert!(folders.len() >= 12, "{folders:?}");
        for leaf in &folders {
            let spots = file(&format!("{leaf}/spots{}", tree::DERIVED));
            let spots = spots.unwrap_or_else(|| panic!("{leaf}: no spots file"));
            assert!(!spots.contains("\nroom ="), "{leaf}: {spots}");
        }
        let hall = (folders.iter())
            .find(|l| l.ends_with("/room-01-main-hall"))
            .unwrap();
        let links = file(&format!("{hall}/links{}", tree::DERIVED)).unwrap();
        for door in ["lock:3319209815529016108", "lock:6473379215105332547"] {
            assert!(links.contains(door), "{door}: {links}");
        }
        // Dead Hand's defeat, which your entries in his room name, is set
        // in the part he stands in, by his kill.
        let flags = (out.files.iter())
            .filter(|(p, _)| p.ends_with(&format!("/flags{}", tree::DERIVED)))
            .map(|(_, t)| t.as_str())
            .collect::<String>();
        assert!(flags.contains("hash = 0xf2a863c4"), "{flags}");
        assert!(flags.contains("needs = \"kill-dead-hand\""), "{flags}");
        // The chest only the Lens shows asks for the Lens: its own body
        // stands between it and the floor it's taken from.
        let checks = (out.files.iter())
            .filter(|(p, _)| p.ends_with(&format!("/checks{}", tree::DERIVED)))
            .map(|(_, t)| t.as_str())
            .collect::<String>();
        let needs = |hash: u64| -> Vec<&str> {
            (checks.split("[[check]]"))
                .filter(|c| c.contains(&format!("\nhash = {hash}\n")))
                .filter_map(|c| c.lines().find_map(|l| l.strip_prefix("needs = ")))
                .collect()
        };
        // A pot out of a hand's reach of every written floor is broken
        // from afar, never left `never`.
        let pots = [
            7012036174293450012,
            11422150025867601433,
            2976328581859030383,
            5999281521813032298,
        ];
        for pot in pots {
            let each = needs(pot);
            assert!(!each.is_empty(), "{pot}: unwritten");
            assert!(!each.contains(&"\"never\""), "{pot}: {each:?}");
        }
        let invisible = needs(11718708984125260282);
        assert!(!invisible.is_empty(), "the Invisible Chest: unwritten");
        assert!(
            invisible.iter().all(|n| n.contains("lens")),
            "{invisible:?}"
        );
    }

    /// A bare part at the end of one link goes with it, and so does a
    /// chain of bare parts; a bare part between two others stays, and so
    /// does a small part with a check.
    #[test]
    fn a_bare_dead_end_goes_and_a_way_through_stays() {
        let held = BTreeSet::from([0, 3]);
        let both = |a, b| [(a, b), (b, a)];
        // 0 - 1 - 2, 1 bare between two held... 2 is bare at the end.
        let line: Vec<(usize, usize)> = [both(0, 1), both(1, 3), both(3, 2)].concat();
        assert_eq!(bare(4, &held, &line), BTreeSet::from([2]));
        // A chain 0 - 1 - 2 off held 0 goes whole.
        let chain: Vec<(usize, usize)> = [both(0, 1), both(1, 2)].concat();
        assert_eq!(
            bare(3, &BTreeSet::from([0]), &chain),
            BTreeSet::from([1, 2])
        );
        // A small part with a check at the end of a link stays.
        assert_eq!(
            bare(2, &BTreeSet::from([0, 1]), &both(0, 1)),
            BTreeSet::new()
        );
    }
}

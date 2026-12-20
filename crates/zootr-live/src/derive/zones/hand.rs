//! Your entries at a leaf that name a spot, found in the engine's parts
//! as today's derive finds a spot link's ends on its rooms' floor: spot
//! links, and the spots that pin a part's letter.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};

use crate::derive::rooms::confirmed::{BELOW, floor_at};
use crate::map::zone_links::Parts;
use crate::nav::graph::Graph;
use crate::rules::Book;
use crate::rules::rooms::{Key, Point, Room, SpotLink, Via};

/// One of your spot links, from one engine part to another.
pub(super) struct Hand<'b> {
    pub from: usize,
    pub to: usize,
    pub link: &'b SpotLink,
}

impl Hand<'_> {
    /// Whether it removes the engine's moves by its `via` and adds none.
    pub fn never(&self) -> bool {
        self.link.needs.trim() == "never"
    }
}

/// The rooms of `book` at leaf `leaf`.
fn rooms<'b>(book: &'b Book, leaf: &'b str) -> impl Iterator<Item = &'b Room> {
    book.rooms.iter().filter(move |r| r.leaf == leaf)
}

/// The engine part whose floor holds spot `at`.
pub(super) fn part_of(parts: &Parts, graph: &Graph, at: Point) -> Option<usize> {
    let snap = floor_at(graph, at)?;
    parts.floor.zone[snap.face].map(|z| parts.part[z])
}

/// Your spot links at `leaf`, each end in the part whose floor holds it.
/// An end on no zone's floor is an error naming its line.
pub(super) fn links<'b>(book: &'b Book, leaf: &'b str, parts: &Parts) -> Result<Vec<Hand<'b>>> {
    let graph = parts.floor.level.graph();
    let mut out: Vec<Hand> = vec![];
    let mut seen: BTreeSet<(usize, usize, Via)> = BTreeSet::new();
    for link in rooms(book, leaf).flat_map(|r| &r.spots.link) {
        let what = || format!("{}: link from {} to {}", link.origin, link.from, link.to);
        let end = |at: Point, word: &str| {
            (part_of(parts, &graph, at)).with_context(|| {
                format!(
                    "{}: `{word}` has no zone's floor within {BELOW} m under it",
                    what()
                )
            })
        };
        let (from, to) = (end(link.from, "from")?, end(link.to, "to")?);
        ensure!(from != to, "{}: both spots are one part", what());
        ensure!(
            seen.insert((from, to, link.via)),
            "{}: a second link for those ends by {}",
            what(),
            link.via.word()
        );
        out.push(Hand { from, to, link });
    }
    Ok(out)
}

/// One of your entries that names a part by its letter and its spot.
pub(super) struct Pin {
    /// The entry, in words.
    pub what: String,
    /// The room of its leaf.
    pub room: u32,
    pub key: Key,
    pub at: Point,
    /// The engine part whose floor holds `at`.
    pub part: usize,
}

/// Your entries at `leaf`, room `room`'s, that pin a part past `a`: a
/// check's `part-at`, a link's `from-at`, and its `to-at` into this
/// leaf's room, or into any room of the map where `across` (a dungeon's
/// rooms share one). One whose spot is on no zone's floor is an error.
pub(super) fn pins(
    book: &Book,
    leaf: &str,
    room: u32,
    across: bool,
    parts: &Parts,
) -> Result<Vec<Pin>> {
    let graph = parts.floor.level.graph();
    let mut named: BTreeSet<(String, Key, String)> = BTreeSet::new();
    let mut out = vec![];
    for file in rooms(book, leaf).map(|r| &r.file) {
        let checks = (file.check.iter())
            .filter_map(|c| Some((format!("check {}", c.hash), c.part?, c.part_at?)));
        let checks = checks.map(|(what, k, at)| (what, room, k, at));
        let ends = file.link.iter().flat_map(|l| {
            let here = l.to == file.room;
            let to = (here || across).then_some(l.to_at).flatten();
            let to_room = if here { room } else { l.to };
            [
                ("from", room, l.from, l.from_at),
                ("to", to_room, l.to_part, to),
            ]
        });
        let links =
            ends.filter_map(|(end, room, k, at)| Some((format!("link {end} {k}"), room, k, at?)));
        for (what, room, key, at) in checks.chain(links) {
            // A check laid over several derived parts is one entry.
            if !named.insert((what.clone(), key, at.to_string())) {
                continue;
            }
            let part = part_of(parts, &graph, at).with_context(|| {
                format!("{leaf}: your {what} pins part {key} at {at}: no zone's floor within {BELOW} m under it")
            })?;
            out.push(Pin {
                what,
                room,
                key,
                at,
                part,
            });
        }
    }
    Ok(out)
}

/// Where each of `pins` lies in `lettered`'s parts: its letter and spot
/// move there when its place switches to zones.
pub(super) fn moved(leaf: &str, pins: &[Pin], lettered: &super::Lettered) -> Vec<String> {
    (pins.iter())
        .filter_map(|p| {
            let n = lettered.node[p.part]?;
            let at = Point(lettered.spot(n)?);
            let k = n.key;
            let now = match n.room == p.room {
                true => format!("part {k} at {at}"),
                false => format!("room {}'s part {k} at {at}", n.room),
            };
            (n.room != p.room || k != p.key || at.to_string() != p.at.to_string()).then(|| {
                format!(
                    "{leaf}: your {} pins part {} at {}: {now} holds it now",
                    p.what, p.key, p.at
                )
            })
        })
        .collect()
}

/// A spot link from `from` to `to`, as a hand file at `fake-hill` has it.
#[cfg(test)]
pub(super) fn fake(from: &str, to: &str, needs: &str, via: &str) -> SpotLink {
    use crate::rules::rooms::RoomFile;
    let text = format!(
        "room = 1\nname = \"Fake Hill\"\n[[link]]\nfrom = \"{from}\"\nto = \"{to}\"\nneeds = \"{needs}\"\nvia = \"{via}\"\nwhy = \"fake\"\n"
    );
    let mut file: RoomFile = toml::from_str(&text).unwrap();
    file.spot_link.pop().expect("its link")
}

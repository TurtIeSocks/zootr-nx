//! Your spot links at a leaf, their ends found in the engine's parts as
//! today's derive finds them on its rooms' floor.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};

use crate::derive::rooms::confirmed::{BELOW, floor_at};
use crate::map::zone_links::Parts;
use crate::nav::graph::Graph;
use crate::rules::Book;
use crate::rules::rooms::{Point, Room, SpotLink, Via};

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

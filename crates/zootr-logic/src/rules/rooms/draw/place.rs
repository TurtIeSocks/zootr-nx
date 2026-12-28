//! Where a link's arrow is on the map (map debug tools spec, "Placed
//! arrows"): its two ends, placed by hand in the zones it joins, which they
//! stay in. A link with none is drawn where the map picks.

use anyhow::Result;

use super::outline::near;
use super::{Edits, LinkAt, back, drawn, link};
use crate::rules::Book;
use crate::rules::data::Origin;
use crate::rules::rooms::{Ends, Key, Room};
use crate::shape::{Rings, nearest_in};

/// How far a corner may be off, in m, in an outline that only moved: a save
/// rounds each to a hundredth.
const NEAR: f32 = 0.02;

/// The ends as the link back has them.
pub(super) fn turned([from, to]: Ends) -> Ends {
    [to, from]
}

/// The ends as a file writes them.
pub(super) fn written(ends: Ends) -> String {
    let [from, to] = ends.map(|[x, z]| format!("[{:?}, {:?}]", near(x), near(z)));
    format!("[{from}, {to}]")
}

/// A new link's line for them.
pub(super) fn line(ends: Ends) -> String {
    format!("ends = {}", written(ends))
}

/// Puts link `at`'s arrow, and that of the link back while the two are a
/// pair, at `ends`, or where the map picks. It's no review of them: an
/// unreviewed one stays so.
pub(super) fn place(book: &Book, at: &LinkAt, ends: Option<Ends>) -> Result<Edits> {
    let room = drawn(book, at.leaf)?;
    let l = link(room, at)?;
    let mut edits = Edits::default();
    let mut put = |l: &super::Link, ends: Option<Ends>| match ends {
        Some(e) => edits.change(&l.origin, "[[link]]", vec![("ends", written(e))], vec![]),
        None => edits.change(&l.origin, "[[link]]", vec![], vec!["ends"]),
    };
    put(l, ends);
    if let (_, Some((b, true))) = back(book, room, l)? {
        put(b, ends.map(turned));
    }
    Ok(edits)
}

/// Where the placed ends in zone `key` of `room` go to follow its outline,
/// changed `from` one `to` another, by their links: they move with it, and
/// stay in it.
pub(super) fn follow(
    book: &Book,
    room: &Room,
    key: Key,
    (from, to): (&Rings, &Rings),
) -> Vec<(Origin, Ends)> {
    let mut out = vec![];
    let [dx, dz] = slide(from, to).unwrap_or_default();
    let moved = |[x, z]: [f32; 2]| nearest_in(to, [x + dx, z + dz]);
    for r in book.rooms.iter().filter(|r| r.node == room.node && r.drawn) {
        for l in &r.file.link {
            let Some([a, b]) = l.ends else { continue };
            let zone = (room.file.room, key);
            let leaves = (r.file.room, l.from) == zone;
            let enters = (l.to, l.to_part) == zone;
            let new = [
                if leaves { moved(a) } else { a },
                if enters { moved(b) } else { b },
            ];
            if new != [a, b] {
                out.push((l.origin.clone(), new));
            }
        }
    }
    out
}

/// How far `to` is moved from `from`, or none where a corner moved by
/// itself, came or went.
pub(super) fn slide(from: &Rings, to: &Rings) -> Option<[f32; 2]> {
    let ([a, b], first) = ([from, to].map(|r| r.concat()), from.first()?.first()?);
    let start = b.first()?;
    let by = [start[0] - first[0], start[1] - first[1]];
    let along = |(p, q): (&[f32; 2], &[f32; 2])| {
        (q[0] - p[0] - by[0]).abs() <= NEAR && (q[1] - p[1] - by[1]).abs() <= NEAR
    };
    (a.len() == b.len() && a.iter().zip(&b).all(along)).then_some(by)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::outline::tests::Fake;
    use super::super::tests::{deku, relinked};
    use super::super::{Back, LinkChange, LinkEdit, NewLink, Outline, add_zone, outline_zone};
    use super::*;
    use crate::rules::rooms::edit::room_at;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{MAIN, Point, Via};

    /// The Deku Tree's lobby with a zone four across, linked with the room
    /// both ways, its arrow placed.
    struct Placed {
        dir: scratch::Scratch,
        lobby: String,
        zone: Key,
    }

    impl Placed {
        fn new(tag: &str) -> Self {
            let dir = deku_scratch(tag, &[Area::DekuTree]);
            let lobby = deku(&Book::load_from(&dir).unwrap(), 0);
            let zone = add_zone(&dir, &lobby, "Fake Ledge", Point([1.0, 0.0, 1.0])).unwrap();
            let placed = Self { dir, lobby, zone };
            placed.outline([0.0, 0.0], 4.0);
            relinked(
                &placed.dir,
                LinkEdit::Add(NewLink {
                    at: placed.at(),
                    needs: "always",
                    why: "",
                    both: true,
                }),
            );
            placed.place(Some([[9.0, 9.0], [3.0, 3.0]]));
            placed
        }

        fn at(&self) -> LinkAt<'_> {
            LinkAt {
                leaf: &self.lobby,
                from: MAIN,
                to: 0,
                to_part: self.zone,
                via: Via::Walk,
            }
        }

        fn place(&self, ends: Option<Ends>) {
            relinked(&self.dir, LinkEdit::Place(self.at(), ends));
        }

        /// Outlines the zone: a square `wide` across from (`x`, `z`).
        fn outline(&self, [x, z]: [f32; 2], wide: f32) {
            let outline = Outline {
                rings: vec![vec![
                    [x, z],
                    [x + wide, z],
                    [x + wide, z + wide],
                    [x, z + wide],
                ]],
                floor: "1F".into(),
                heights: vec![],
                keeps: false,
            };
            outline_zone(
                &self.dir,
                &self.lobby,
                self.zone,
                &outline,
                &Fake::default(),
            )
            .unwrap();
        }

        /// The ends of the link there and the link back.
        fn ends(&self) -> [Option<Ends>; 2] {
            let book = Book::load_from(&self.dir).unwrap();
            let file = &room_at(&book, &self.lobby).unwrap().file;
            [(MAIN, self.zone), (self.zone, MAIN)]
                .map(|(from, to)| file.link((from, 0, to, Via::Walk)).and_then(|l| l.ends))
        }
    }

    #[test]
    fn an_arrow_is_placed_both_ways_and_put_back() {
        needs_names!();
        let p = Placed::new("place-both");
        let there = [[9.0, 9.0], [3.0, 3.0]];
        assert_eq!(p.ends(), [Some(there), Some(turned(there))]);
        // One way, then both again: the new one back is on the same line.
        relinked(&p.dir, LinkEdit::Both(p.at(), false));
        assert_eq!(p.ends(), [Some(there), None]);
        relinked(&p.dir, LinkEdit::Both(p.at(), true));
        assert_eq!(p.ends(), [Some(there), Some(turned(there))]);
        // A rule changed leaves it where it is.
        let bombs = LinkChange {
            needs: Some("bombs".into()),
            back: Back::Paired,
            ..Default::default()
        };
        relinked(&p.dir, LinkEdit::Change(p.at(), bombs));
        assert_eq!(p.ends(), [Some(there), Some(turned(there))]);
        p.place(None);
        assert_eq!(p.ends(), [None, None]);
    }

    #[test]
    fn an_end_moves_with_its_zone_and_stays_in_it() {
        needs_names!();
        let p = Placed::new("place-follow");
        p.outline([10.0, 20.0], 4.0);
        let there = [[9.0, 9.0], [13.0, 23.0]];
        assert_eq!(p.ends(), [Some(there), Some(turned(there))]);
        // Smaller, it leaves the end out, which goes to its nearest side.
        p.outline([10.0, 20.0], 2.0);
        assert_eq!(p.ends()[0], Some([[9.0, 9.0], [12.0, 22.0]]));
    }
}

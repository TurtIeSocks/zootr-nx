//! The maintainer's entries derive copied as `confirmed: WHY` (her spot
//! links and her `[[part]]` seeds). A move writes each copy as the hand
//! entry it came from (hand-owned places spec, A5 step 2): its why, its
//! mark and its evidence, so a played entry stays reviewed and keeps its
//! playtest. The hand entries themselves are cut (step 7).

use std::collections::HashMap;

use crate::rules::rooms::tree;
use crate::rules::rooms::{Link, Part, Room, SpotLink};

/// What derive writes before the why of an entry it copied from yours.
const CONFIRMED: &str = "confirmed: ";

/// The hand spot links of `rooms`, by their why.
pub(super) fn hand_links<'r>(rooms: &[&'r Room]) -> HashMap<&'r str, &'r SpotLink> {
    (rooms.iter())
        .flat_map(|r| &r.spots.link)
        .filter(|l| !tree::is_baseline(&l.origin.path))
        .map(|l| (l.why.as_str(), l))
        .collect()
}

/// `l` as the hand spot link derive confirmed it from, if it was one:
/// that link's why, mark, evidence and origin, so the move writes it
/// reviewed when it was, and its note travels with it.
pub(super) fn link(l: &Link, hand: &HashMap<&str, &SpotLink>) -> Link {
    let mut out = l.clone();
    let spot = (l.why.strip_prefix(CONFIRMED))
        .filter(|_| tree::is_baseline(&l.origin.path))
        .and_then(|why| hand.get(why));
    if let Some(s) = spot {
        out.why.clone_from(&s.why);
        out.guess = s.guess;
        out.evidence.clone_from(&s.evidence);
        out.origin = s.origin.clone();
    }
    out
}

/// `p` as the hand `[[part]]` seeds of its key in `room`, if derive
/// confirmed it from them: the first one's why and origin, every one's
/// evidence, and each further seed's spot and why as a line of it.
pub(super) fn part(p: &Part, room: &Room) -> Part {
    let mut out = p.clone();
    let seeds: Vec<&Part> = (room.spots.part.iter())
        .filter(|h| h.key == p.key && !tree::is_baseline(&h.origin.path))
        .collect();
    let Some(first) = seeds.first().filter(|_| p.why.starts_with(CONFIRMED)) else {
        return out;
    };
    out.why.clone_from(&first.why);
    out.origin = first.origin.clone();
    out.evidence.clear();
    for (i, seed) in seeds.iter().enumerate() {
        if i > 0 {
            out.evidence
                .push(format!("also its seed at {}: {}", seed.at, seed.why));
        }
        for e in &seed.evidence {
            if !out.evidence.contains(e) {
                out.evidence.push(e.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Book;

    /// The rooms of places not yet moved: derive's copies of hand entries
    /// live only there. Once every place is hand-owned none is left, and
    /// this module goes with them.
    fn derived(book: &Book) -> Vec<&Room> {
        book.rooms.iter().filter(|r| !r.drawn).collect()
    }

    #[test]
    fn a_confirmed_link_moves_as_its_hand_link() {
        needs_names!();
        let book = Book::load().unwrap();
        let rooms = derived(&book);
        let hand = hand_links(&rooms);
        let copies: Vec<(&Link, &SpotLink)> = (rooms.iter())
            .flat_map(|r| &r.file.link)
            .filter(|l| tree::is_baseline(&l.origin.path))
            .filter_map(|l| Some((l, *hand.get(l.why.strip_prefix(CONFIRMED)?)?)))
            .collect();
        assert!(!copies.is_empty(), "no derived place has a confirmed link");
        for (l, s) in copies {
            let moved = link(l, &hand);
            assert_eq!((&moved.why, moved.guess), (&s.why, s.guess));
            assert_eq!(moved.evidence, s.evidence);
            assert!(!tree::is_baseline(&moved.origin.path));
        }
    }

    #[test]
    fn a_confirmed_part_keeps_every_seeds_evidence() {
        needs_names!();
        let book = Book::load().unwrap();
        let mut seen = 0;
        for room in derived(&book) {
            for p in (room.file.part.iter()).filter(|p| p.why.starts_with(CONFIRMED)) {
                let seeds = (room.spots.part.iter())
                    .filter(|h| h.key == p.key && !tree::is_baseline(&h.origin.path))
                    .count();
                if seeds == 0 {
                    continue;
                }
                seen += 1;
                let moved = part(p, room);
                assert!(!moved.why.starts_with(CONFIRMED));
                assert!(!tree::is_baseline(&moved.origin.path));
                // The seeds past the first are lines of its evidence.
                let also = (moved.evidence.iter())
                    .filter(|e| e.starts_with("also its seed"))
                    .count();
                assert_eq!(also, seeds - 1, "{}: {:?}", room.leaf, moved.evidence);
            }
        }
        assert!(seen > 0, "no derived place has a confirmed part");
    }
}

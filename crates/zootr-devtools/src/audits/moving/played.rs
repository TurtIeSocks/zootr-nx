//! The maintainer's entries derive copied as `confirmed: WHY` (her spot
//! links and her `[[part]]` seeds). A move writes each copy as the hand
//! entry it came from (hand-owned places spec, A5 step 2): its why, its
//! mark and its evidence, so a played entry stays reviewed and keeps its
//! playtest. The hand entries themselves are cut (step 7).

use std::collections::HashMap;

use zootr_logic::rules::rooms::tree;
use zootr_logic::rules::rooms::{Link, Part, Room, SpotLink};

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
    use zootr_logic::rules::rooms::Point;
    use zootr_logic::rules::{Book, Origin};

    /// The book's first room with a baseline entry `has` finds. Every
    /// place moves to drawn, so the data keeps no copy derive made of a
    /// hand entry: each test lays its own copy and hand entry on it.
    fn baseline_room(book: &mut Book, has: impl Fn(&Room) -> bool) -> &mut Room {
        (book.rooms.iter_mut()).find(|r| has(r)).unwrap()
    }

    /// A hand entry's origin in `room`: its own spots file.
    fn hand_origin(room: &Room) -> Origin {
        Origin {
            path: format!("{}/spots.toml", room.leaf),
            line: 1,
        }
    }

    #[test]
    fn a_confirmed_link_moves_as_its_hand_link() {
        needs_names!();
        let mut book = Book::load().unwrap();
        let baseline = |l: &&Link| tree::is_baseline(&l.origin.path);
        let room = baseline_room(&mut book, |r| r.file.link.iter().any(|l| baseline(&l)));
        let base = room.file.link.iter().find(baseline).unwrap().clone();
        room.spots.link.push(SpotLink {
            from: Point([0.0; 3]),
            to: Point([1.0; 3]),
            needs: base.needs.clone(),
            via: base.via,
            why: "Fake ledge".into(),
            guess: false,
            evidence: vec!["playtest: Fake ledge".into()],
            expr: base.expr.clone(),
            origin: hand_origin(room),
        });
        room.file.link.push(Link {
            why: format!("{CONFIRMED}Fake ledge"),
            guess: true,
            ..base
        });
        let rooms = [&*room];
        let hand = hand_links(&rooms);
        let copies: Vec<(&Link, &SpotLink)> = (rooms.iter())
            .flat_map(|r| &r.file.link)
            .filter(|l| tree::is_baseline(&l.origin.path))
            .filter_map(|l| Some((l, *hand.get(l.why.strip_prefix(CONFIRMED)?)?)))
            .collect();
        assert!(!copies.is_empty(), "no confirmed link");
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
        let mut book = Book::load().unwrap();
        let baseline = |p: &&Part| tree::is_baseline(&p.origin.path);
        let room = baseline_room(&mut book, |r| r.file.part.iter().any(|p| baseline(&p)));
        let i = room.file.part.iter().position(|p| baseline(&p)).unwrap();
        room.file.part[i].why = format!("{CONFIRMED}Fake seed");
        let seeds: Vec<Part> = ["Fake seed", "Fake second seed"]
            .map(|why| Part {
                why: why.into(),
                evidence: vec![format!("playtest: {why}")],
                origin: hand_origin(room),
                ..room.file.part[i].clone()
            })
            .into();
        room.spots.part.extend(seeds);
        let room = &*room;
        let mut seen = 0;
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
        assert!(seen > 0, "no confirmed part");
    }
}

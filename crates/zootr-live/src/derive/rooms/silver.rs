//! Silver rupees as derive reads them (silver rupee counters spec): each
//! rupee a counter links is taken at its spot from its part, as the copy
//! check standing there is, and a set the door Link came in by makes
//! appear starts at that door.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::confirmed::{node as node_of, split};
use super::reach::{LOOSE_GRAB, REACH_MAX, Reach, UNDER_WATER, floor_near};
use super::render::all_of;
use crate::derive::ALWAYS;
use crate::nav::graph::{Graph, dist};
use crate::nav::limits::limits;
use crate::rules::Book;
use crate::rules::kinds::{Kind, Sets};
use crate::rules::rooms::MAIN;
use crate::silver::Puzzle;
use crate::warp::Placement;

/// Each hookshot target among `placed`, with where it stands.
pub(super) fn hooks<'k>(
    placed: &[Placement],
    kind_at: impl Fn(&Placement) -> Option<&'k Kind>,
) -> Vec<(u64, [f32; 3])> {
    (placed.iter())
        .filter(|p| kind_at(p).is_some_and(|k| k.sets == Sets::TargetHookshot))
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect()
}

/// How far over a rupee a hookshot target hangs, in m, for the pull to it
/// to carry Link through the rupee, and how far off its plumb line.
const HOOK_OVER: f32 = 4.0;
const HOOK_SIDE: f32 = 1.0;
/// How high over the floor Link's hand holds the hookshot, in m, as a pull
/// measures its range ([`Graph::pulls`]).
const HAND: f32 = 1.2;

/// A silver rupee as a room file writes it.
pub(super) struct RupeeOut {
    pub rupee: u64,
    /// Its puzzle's slug.
    pub puzzle: String,
    pub needs: String,
    pub why: String,
    pub guess: bool,
}

/// What takes a silver rupee at `at` past a walk's grab of the floor
/// `stands` keeps ([`floor_near`]): under deep water a swim or the Iron
/// Boots, under a hookshot target in `hooks` (each placement with where it
/// stands) the pull to it, from floor in sight within the hookshot's range.
/// Past those it's a guess. `None` within a walk's grab.
pub(super) fn reach(
    graph: &Graph,
    stands: impl Fn(usize) -> bool,
    at: [f32; 3],
    hooks: &[(u64, [f32; 3])],
) -> Option<Reach> {
    if graph.deep(at) {
        let why = "under deep water".to_owned();
        return Some(Reach {
            needs: UNDER_WATER.into(),
            why,
            guess: false,
        });
    }
    let floor = floor_near(graph, at, REACH_MAX, &stands);
    let d = floor.as_ref().map_or(f32::INFINITY, |f| dist(f.at, at));
    if d <= LOOSE_GRAB {
        return None;
    }
    let range = limits().range.hookshot.value;
    let over = |h: &[f32; 3]| {
        let side = (h[0] - at[0]).hypot(h[2] - at[2]);
        side <= HOOK_SIDE && h[1] > at[1] && h[1] - at[1] <= HOOK_OVER
    };
    let pulled = |h: &[f32; 3]| {
        let hand = |p: [f32; 3]| [p[0], p[1] + HAND, p[2]];
        (graph.floors_near(*h, range).into_iter())
            .any(|s| stands(s.face) && dist(hand(s.at), *h) <= range && graph.sees(s.at, *h))
    };
    let hook = hooks.iter().find(|(_, h)| over(h) && pulled(h));
    Some(match hook {
        Some((hash, h)) => Reach {
            needs: "hookshot".into(),
            why: format!(
                "{d:.1} m from its room's floor, {:.1} m under hookshot target {hash}: the pull to it carries Link through it",
                h[1] - at[1]
            ),
            guess: false,
        },
        None => Reach {
            needs: ALWAYS.into(),
            why: format!(
                "{d:.1} m from its room's floor, past a walk's grab ({LOOSE_GRAB} m); what takes it isn't traced"
            ),
            guess: true,
        },
    })
}

/// Where a set `puzzle` makes appear by the door from another room starts,
/// for its rupee at `node`, and what that start adds. Link stands first
/// where that door leads in: a part of the room he comes from that its
/// links into the rupee's room leave from, past its main (a strip between
/// a door's leaves), with what those links ask on the way in (`book`'s, in
/// the dungeon `dungeon`). Else the part of the rupee's room the door
/// leads into (`sources` holds the nodes each part is entered from), with
/// nothing more. A set that appears for any door starts at its rupee. The
/// node, its needs, and why, when the set waits on a door.
pub(super) fn start(
    book: &Book,
    dungeon: &str,
    puzzle: &Puzzle,
    node: u32,
    sources: &HashMap<(u32, usize), BTreeSet<Option<u32>>>,
) -> Option<(u32, String, String)> {
    let from = puzzle.appears_from?;
    let room = split(node).0;
    let links: Vec<&crate::rules::rooms::Link> = (book.rooms.iter())
        .filter(|r| r.node == dungeon && r.file.room == from)
        .flat_map(|r| &r.file.link)
        .filter(|l| l.to == room && l.from != MAIN)
        .collect();
    if let Some(part) = links.iter().map(|l| l.from).min() {
        let ways: BTreeSet<&str> = (links.iter())
            .filter(|l| l.from == part)
            .map(|l| l.needs.as_str())
            .collect();
        let needs = match ways.len() {
            1 => ways.into_iter().collect(),
            _ => (ways.into_iter())
                .map(|w| format!("({w})"))
                .collect::<Vec<_>>()
                .join(" or "),
        };
        let why = format!(
            "it appears coming in from room {from}, by part {part} of it: taken from there"
        );
        return Some((node_of(from, part), needs, why));
    }
    let met = |n: &Option<u32>| n.is_some_and(|n| split(n).0 == from);
    let landing = (sources.iter())
        .filter(|((n, _), by)| split(*n).0 == room && by.iter().any(met))
        .map(|((n, _), _)| *n)
        .min();
    let why = match landing {
        Some(_) => {
            format!("it appears coming in from room {from}: taken from where that door leads in")
        }
        None => format!(
            "it appears coming in from room {from}, whose door derive traced into no part of room {room}"
        ),
    };
    Some((landing.unwrap_or(node), ALWAYS.into(), why))
}

/// Rupee `rupee` (its placement and puzzle number), whose spot's check
/// derive takes at `node` with `(needs, why, guess)`, into `out` by the
/// node it's taken from: where its set starts ([`start`]), with the way
/// from there. Once: derive may meet a check twice.
pub(super) fn taken(
    out: &mut BTreeMap<u32, Vec<RupeeOut>>,
    (book, dungeon): (&Book, &str),
    sources: &HashMap<(u32, usize), BTreeSet<Option<u32>>>,
    (rupee, nn): (u64, usize),
    node: u32,
    (needs, why, guess): (&str, &str, bool),
) {
    let puzzle = &crate::silver::PUZZLES[nn - 1];
    let (node, needs, why) = match start(book, dungeon, puzzle, node, sources) {
        Some((n, way, from)) => (n, all_of(&[&way, needs]), format!("{from}; {why}")),
        None => (node, needs.to_owned(), why.to_owned()),
    };
    let here = out.entry(node).or_default();
    if here.iter().any(|r| r.rupee == rupee) {
        return;
    }
    here.push(RupeeOut {
        rupee,
        puzzle: puzzle.slug.clone(),
        needs,
        why,
        guess,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;

    /// A rupee 4 m over the floor under a hookshot target takes the
    /// Hookshot; one on the floor nothing; one with no target over it is a
    /// guess.
    #[test]
    fn a_rupee_under_a_hookshot_target_takes_the_hookshot() {
        let m = mesh(&[quad(0.0, 0.0, 8.0, 8.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        let hooks = [(7, [4.0, 6.5, 4.0])];
        let up = reach(&g, |_| true, [4.0, 4.0, 4.0], &hooks).unwrap();
        assert_eq!((up.needs.as_str(), up.guess), ("hookshot", false));
        assert!(up.why.contains("hookshot target 7"), "{}", up.why);
        assert_eq!(reach(&g, |_| true, [4.0, 0.5, 4.0], &hooks), None);
        let aside = reach(&g, |_| true, [1.0, 4.0, 1.0], &hooks).unwrap();
        assert_eq!((aside.needs.as_str(), aside.guess), (ALWAYS, true));
    }

    /// A set met from room 3 starts in the part of its room the door from
    /// 3 leads into, wherever its rupee lies; a set any door makes appear
    /// starts at its rupee.
    #[test]
    fn a_set_met_from_a_door_starts_where_that_door_leads_in() {
        use super::super::confirmed::node;
        use crate::rules::rooms::Key;
        // The book's area nodes resolve through the dump's names.
        if crate::game::dev_dump().is_none() {
            return;
        }
        let book = Book::load().unwrap();
        let puzzle = |appears_from| Puzzle {
            map: "FakeTemple",
            name: "Fake Room".into(),
            counter: 1,
            rooms: vec![],
            checks: vec![],
            slug: "fake-temple-fake-room".into(),
            appears_from,
        };
        let sources = HashMap::from([
            ((node(2, MAIN), 0), BTreeSet::from([Some(node(1, MAIN))])),
            (
                (node(2, Key(2)), 5),
                BTreeSet::from([Some(node(3, Key(1)))]),
            ),
        ]);
        let rupee = node(2, MAIN);
        let from = |p| start(&book, "FakeTemple", &puzzle(p), rupee, &sources);
        let (at, needs, _) = from(Some(3)).unwrap();
        assert_eq!((at, needs.as_str()), (node(2, Key(2)), ALWAYS));
        assert_eq!(from(Some(1)).unwrap().0, node(2, MAIN));
        assert_eq!(from(None), None);
        // A door derive traced into no part leaves it at its rupee.
        assert_eq!(from(Some(7)).unwrap().0, rupee);
        // The Boulder Room's set met from room 3 starts between the
        // north door's leaves, room 3's part c, walled in by fire.
        let stalfos = crate::silver::by_slug("gerudo-training-ground-boulder-room-stalfos-door");
        let stalfos = stalfos.unwrap().1;
        let (at, needs, _) = start(&book, stalfos.map, stalfos, rupee, &sources).unwrap();
        assert_eq!((at, needs.as_str()), (node(3, Key(2)), "hookshot"));
    }
}

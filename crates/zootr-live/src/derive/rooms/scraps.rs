//! A place its landmarks cut (landmark derive spec, 2): each walk is a
//! part, but a scrap of floor that holds nothing is the floor beside it.
//! An obstacle's ring cuts the faces round it fine, and each comes out a
//! walk of its own: those join the walk they share the most floor with
//! ([`join`]). A scrap left alone off one part is that part's ([`fold`]).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::label::Labels;
use super::render::Traced;
use crate::nav::graph::{Cross, Graph};
use crate::rules::rooms;

/// The most floor a scrap has, in m².
pub(super) const SCRAP: f32 = 25.0;

/// Drops each scrap's part and every link to and from it. A scrap holds
/// nothing (no check, spot, flag or grotto names it) and its links all
/// lead to one part that is no scrap, or it has none. A part that holds
/// nothing and that Link only swims to and from is dropped at any size:
/// a ledge at the water's edge (Hyrule Castle's moat rims), and so is one
/// no link leaves: a pit Link only falls into (the hillside past Hyrule
/// Castle's picture, under the town path), or none reaches (a face of
/// Hyrule Castle's garden its guards see all round). What's lost is a way
/// onto floor where nothing is and from which nothing leads on.
pub(super) fn fold(traced: &mut Traced, parts: &mut super::Parts, areas: &HashMap<u32, f32>) {
    let held = held(traced);
    // A fold can leave a scrap beside it alone: fold again until none does.
    loop {
        let mut beside: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        let mut dry: BTreeSet<u32> = BTreeSet::new();
        let mut leave: BTreeSet<u32> = BTreeSet::new();
        for &(a, b, via) in traced.seen.keys() {
            leave.insert(a);
            beside.entry(a).or_default().insert(b);
            beside.entry(b).or_default().insert(a);
            if via != rooms::Via::Swim {
                dry.extend([a, b]);
            }
        }
        let scrap = |n: u32| {
            parts.contains_key(&n)
                && !held.contains(&n)
                && areas.get(&n).is_some_and(|a| *a < SCRAP)
        };
        let ledge = |n: u32| {
            let shut = !dry.contains(&n) || !leave.contains(&n);
            shut && !held.contains(&n)
        };
        let folds: BTreeSet<u32> = (parts.keys().copied())
            .filter(|&n| ledge(n) || scrap(n))
            .filter(|n| match beside.get(n) {
                None => true,
                Some(s) => ledge(*n) || (s.len() == 1 && s.iter().all(|&p| !scrap(p))),
            })
            .collect();
        if folds.is_empty() {
            return;
        }
        traced
            .seen
            .retain(|(a, b, _), _| !folds.contains(a) && !folds.contains(b));
        parts.retain(|n, _| !folds.contains(n));
    }
}

/// Every part something stands in or is set from.
fn held(traced: &Traced) -> BTreeSet<u32> {
    let locks = (traced.locks.values().flatten()).chain(traced.flags.values().map(|(l, _)| l));
    (traced.checks.keys().copied())
        .chain(traced.spots.keys().map(|(n, _)| *n))
        .chain(locks.flat_map(|l| [l.room, l.side]).flatten())
        .chain(traced.flowers.values().flatten().copied())
        .chain(traced.beans.keys().copied())
        .chain(traced.bugs.keys().copied())
        .chain(traced.grottos.iter().map(|g| g.land))
        .chain(traced.stones.iter().map(|(_, n)| *n))
        .chain(traced.rupees.keys().copied())
        .collect()
}

/// Joins each scrap walk, one with less than [`SCRAP`] of floor, none of
/// `kept` and all of it `under` an obstacle, to the walk in its room it
/// shares the most floor edges with, one that is no scrap first. Scraps
/// that touch only each other end up as one. Floor past an obstacle
/// (the way on behind a cracked wall) is no scrap, however small.
pub(super) fn join(
    graph: &Graph,
    labels: &mut Labels,
    kept: &BTreeSet<usize>,
    under: impl Fn([f32; 3]) -> bool,
) {
    let mut area: HashMap<usize, f32> = HashMap::new();
    let mut open: BTreeSet<usize> = BTreeSet::new();
    for (f, r) in labels.room.iter().enumerate() {
        if r.is_some() {
            *area.entry(labels.walk[f]).or_default() += graph.mesh.flat_area(f);
            if !under(graph.centers[f]) {
                open.insert(labels.walk[f]);
            }
        }
    }
    let scrap = |w: usize| {
        !kept.contains(&w) && !open.contains(&w) && area.get(&w).is_some_and(|a| *a < SCRAP)
    };
    let mut shared: BTreeMap<usize, BTreeMap<usize, usize>> = BTreeMap::new();
    for (a, arcs) in graph.arcs.iter().enumerate() {
        for b in (arcs.iter())
            .filter(|arc| matches!(arc.cross, Cross::Edge(_)))
            .map(|arc| arc.to)
        {
            let (wa, wb) = (labels.walk[a], labels.walk[b]);
            let room = labels.room[a].is_some() && labels.room[a] == labels.room[b];
            if wa != wb && room && scrap(wa) {
                *shared.entry(wa).or_default().entry(wb).or_default() += 1;
            }
        }
    }
    let to: BTreeMap<usize, usize> = (shared.iter())
        .filter_map(|(&w, near)| {
            let best = near
                .iter()
                .max_by_key(|&(&v, &n)| (!scrap(v), n, Reverse(v)));
            Some((w, *best?.0))
        })
        .collect();
    // Each scrap's walk: where its pointers end, or the least of the
    // scraps they circle.
    let root = |w: usize| {
        let mut path = vec![w];
        while let Some(&n) = to.get(path.last().unwrap()) {
            if path.contains(&n) {
                let circle = path.iter().skip_while(|&&p| p != n);
                return *circle.min().unwrap();
            }
            path.push(n);
        }
        *path.last().unwrap()
    };
    let roots: HashMap<usize, usize> = to.keys().map(|&w| (w, root(w))).collect();
    for w in labels.walk.iter_mut() {
        if let Some(&r) = roots.get(w) {
            *w = r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;
    use zootr::rules::rooms::{Point, Via};

    /// A 20 m² walk under an obstacle beside a 100 m² one is its floor;
    /// one apart from any stays, and so does one holding a check. One not
    /// under an obstacle stays too.
    #[test]
    fn a_scrap_joins_the_walk_it_shares_its_edges_with() {
        let m = mesh(&[
            quad(0.0, 0.0, 10.0, 10.0, 0.0),
            quad(10.0, 0.0, 12.0, 10.0, 0.0),
            quad(20.0, 0.0, 22.0, 2.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let labels = |kept: &[usize]| {
            let mut l = Labels {
                room: vec![Some(1); 3],
                part: vec![0, 1, 2],
                walk: vec![0, 1, 2],
            };
            join(&g, &mut l, &kept.iter().copied().collect(), |c| c[0] > 10.0);
            l.walk
        };
        assert_eq!(labels(&[]), [0, 0, 2]);
        assert_eq!(labels(&[1]), [0, 1, 2]);
        let mut l = Labels {
            room: vec![Some(1); 3],
            part: vec![0, 1, 2],
            walk: vec![0, 1, 2],
        };
        join(&g, &mut l, &BTreeSet::new(), |_| false);
        assert_eq!(l.walk, [0, 1, 2]);
    }

    /// Of three scraps off part 1, the one leading only back to it folds;
    /// one that leads on to part 2 and one holding a check stay.
    #[test]
    fn a_scrap_that_leads_only_back_folds() {
        let mut traced = Traced::default();
        for (a, b) in [(1, 5), (5, 1), (1, 6), (6, 2), (1, 7)] {
            traced.seen.insert((a, b, Via::Walk), Default::default());
        }
        traced.checks.insert(7, vec![]);
        let part = (Point([0.0; 3]), String::new(), None);
        let mut parts: super::super::Parts =
            [5, 6, 7].map(|n| (n, part.clone())).into_iter().collect();
        let areas: HashMap<u32, f32> = [(5, 4.0), (6, 4.0), (7, 4.0)].into();
        fold(&mut traced, &mut parts, &areas);
        assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [6, 7]);
        assert!(traced.seen.keys().all(|&(a, b, _)| a != 5 && b != 5));
    }

    /// A 40 m² ledge Link only swims to, from parts 1 and 2, folds at any
    /// size; one he also walks off onto part 3 stays.
    #[test]
    fn a_ledge_only_swum_to_folds_at_any_size() {
        let mut traced = Traced::default();
        for (a, b, via) in [
            (1, 5, Via::Swim),
            (5, 2, Via::Swim),
            (1, 6, Via::Swim),
            (6, 3, Via::Walk),
        ] {
            traced.seen.insert((a, b, via), Default::default());
        }
        let part = (Point([0.0; 3]), String::new(), None);
        let mut parts: super::super::Parts =
            [5, 6].map(|n| (n, part.clone())).into_iter().collect();
        let areas: HashMap<u32, f32> = [(5, 40.0), (6, 40.0)].into();
        fold(&mut traced, &mut parts, &areas);
        assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [6]);
        assert!(traced.seen.keys().all(|&(a, b, _)| a != 5 && b != 5));
    }

    /// A scrap that walks on to two pits stays while they do, and folds
    /// once they fold: Hyrule Castle's moat rims leave scraps so. So does
    /// a 50 m² part no way reaches or leaves.
    #[test]
    fn a_part_left_with_no_way_folds() {
        let mut traced = Traced::default();
        for (a, b, via) in [
            (1, 5, Via::Drop),
            (1, 6, Via::Drop),
            (7, 5, Via::Walk),
            (7, 6, Via::Walk),
        ] {
            traced.seen.insert((a, b, via), Default::default());
        }
        let part = (Point([0.0; 3]), String::new(), None);
        let mut parts: super::super::Parts = [5, 6, 7, 8]
            .map(|n| (n, part.clone()))
            .into_iter()
            .collect();
        let areas: HashMap<u32, f32> = [(5, 40.0), (6, 40.0), (7, 0.5), (8, 50.0)].into();
        fold(&mut traced, &mut parts, &areas);
        assert!(parts.is_empty(), "{:?}", parts.keys());
        assert!(traced.seen.is_empty());
    }

    /// A 400 m² pit Link drops into from part 1 and never leaves folds;
    /// one he climbs back out of stays.
    #[test]
    fn a_pit_no_link_leaves_folds_at_any_size() {
        let mut traced = Traced::default();
        for (a, b, via) in [(1, 5, Via::Drop), (1, 6, Via::Drop), (6, 1, Via::Climb)] {
            traced.seen.insert((a, b, via), Default::default());
        }
        let part = (Point([0.0; 3]), String::new(), None);
        let mut parts: super::super::Parts =
            [5, 6].map(|n| (n, part.clone())).into_iter().collect();
        let areas: HashMap<u32, f32> = [(5, 400.0), (6, 400.0)].into();
        fold(&mut traced, &mut parts, &areas);
        assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [6]);
        assert!(traced.seen.keys().all(|&(a, b, _)| a != 5 && b != 5));
    }
}

//! An overworld map is one big room: its walk components become parts.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::label::Labels;
use super::{NEAR, confirmed};
use crate::known::{field, flag};
use crate::nav::Level;
use crate::nav::graph::Graph;
use crate::nav::graph::{Cross, dist};
use crate::rules::rooms;

/// The faces a walk with nothing on it needs to be a part of its own.
const BIG_WALK: usize = 200;

/// Where the things a part is for stand: the placements in `kept`
/// (checks, obstacles: the floor under a rock is its own part), arrivals
/// and exits.
pub(super) fn held(level: &Level, kept: &BTreeSet<u64>) -> Vec<[f32; 3]> {
    (level.placed.iter())
        .filter(|p| {
            p.hash.is_some_and(|h| kept.contains(&h))
                || p.name == flag::START_POS.get()
                || p.name == field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR.get()
        })
        .map(|p| p.pose.at)
        .collect()
}

/// Cuts each room still whole into its walks, the floor Link walks both
/// ways with nothing in the way: an overworld map is one room, and its
/// places are these parts. The biggest walk stays the room's own; each
/// other takes the next key, with a spot at its first face. With `every`
/// (a place cut by its landmarks, and what stands under its obstacles)
/// each walk is a part, but for [`super::scraps`].
pub(super) fn cut(
    graph: &Graph,
    labels: &mut Labels,
    held: &[[f32; 3]],
    every: Option<&dyn Fn([f32; 3]) -> bool>,
) -> super::Parts {
    let on = |p: [f32; 3]| {
        graph.locate(p).map(|s| s.face).or_else(|| {
            (graph.centers.iter().enumerate())
                .map(|(f, c)| (dist(*c, p), f))
                .filter(|(d, _)| *d < NEAR)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, f)| f)
        })
    };
    let kept: BTreeSet<usize> = held
        .iter()
        .filter_map(|&p| on(p))
        .map(|f| labels.walk[f])
        .collect();
    if let Some(under) = every {
        super::scraps::join(graph, labels, &kept, under);
    }
    let mut sizes: BTreeMap<(u32, usize), (usize, usize)> = BTreeMap::new();
    for (f, (r, w)) in labels.room.iter().zip(&labels.walk).enumerate() {
        if let Some(r) = r.filter(|r| confirmed::split(*r).1 == rooms::MAIN) {
            sizes.entry((r, *w)).or_insert((0, f)).0 += 1;
        }
    }
    let mut by_room: BTreeMap<u32, Vec<(usize, usize, usize)>> = BTreeMap::new();
    for (&(r, w), &(size, first)) in &sizes {
        by_room.entry(r).or_default().push((size, w, first));
    }
    // A confirmed part keeps its key.
    let taken: BTreeSet<u32> = labels.room.iter().flatten().copied().collect();
    let (mut keys, mut parts, mut dropped) = (HashMap::new(), BTreeMap::new(), BTreeSet::new());
    let mut small = BTreeSet::new();
    for (r, mut walks) in by_room {
        walks.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        // A scrap of floor with nothing on it would be a part no rule needs.
        let rest = &walks[1..];
        let (parts_of, scraps): (Vec<_>, Vec<_>) = (rest.iter())
            .partition(|(size, w, _)| every.is_some() || *size >= BIG_WALK || kept.contains(w));
        dropped.extend(scraps.into_iter().map(|&(_, w, _)| (r, w)));
        small.extend(
            (parts_of.iter())
                .filter(|(size, ..)| *size < BIG_WALK)
                .map(|&&(_, w, _)| (r, w)),
        );
        let mut free = (1..=u16::MAX)
            .map(rooms::Key)
            .filter(|&k| !taken.contains(&confirmed::node(r, k)));
        for &(size, w, first) in parts_of {
            let key = free.next().unwrap_or(rooms::Key(u16::MAX));
            keys.insert((r, w), key);
            let why = format!("derived: a walk of {size} faces");
            parts.insert(
                confirmed::node(r, key),
                (rooms::Point(graph.centers[first]), why, None),
            );
        }
    }
    absorb(graph, labels, &small, &dropped);
    for (r, w) in labels.room.iter_mut().zip(&labels.walk) {
        if r.is_some_and(|n| dropped.contains(&(n, *w))) {
            *r = None;
        }
    }
    labels.room = confirmed::cut(&labels.room, &labels.walk, &keys);
    parts
}

/// Each small kept walk takes the dropped scraps its faces touch, and
/// theirs: an obstacle shatters the floor under it into a walk per face,
/// and the one holding its check would stand cut off from the rest.
fn absorb(
    graph: &Graph,
    labels: &mut Labels,
    small: &BTreeSet<(u32, usize)>,
    dropped: &BTreeSet<(u32, usize)>,
) {
    let of = |labels: &Labels, f: usize| labels.room[f].map(|r| (r, labels.walk[f]));
    let mut near: HashMap<usize, Vec<usize>> = HashMap::new();
    for (a, arcs) in graph.arcs.iter().enumerate() {
        for arc in arcs
            .iter()
            .filter(|arc| matches!(arc.cross, Cross::Edge(_)))
        {
            let b = arc.to;
            let touch = |x, y| {
                of(labels, x).is_some_and(|k| small.contains(&k) || dropped.contains(&k))
                    && of(labels, y).is_some_and(|k| dropped.contains(&k))
            };
            if touch(a, b) || touch(b, a) {
                near.entry(a).or_default().push(b);
                near.entry(b).or_default().push(a);
            }
        }
    }
    let mut stack: Vec<usize> = (0..labels.walk.len())
        .filter(|&f| of(labels, f).is_some_and(|k| small.contains(&k)))
        .collect();
    while let Some(f) = stack.pop() {
        let (room, walk) = (labels.room[f], labels.walk[f]);
        for &g in near.get(&f).into_iter().flatten() {
            if labels.room[g] == room && of(labels, g).is_some_and(|k| dropped.contains(&k)) {
                labels.walk[g] = walk;
                stack.push(g);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;

    /// The floor under a rock shatters into walks of a face each, and only
    /// the one holding the rock's check is kept: it takes the scraps it
    /// touches, so the floor round the rock still reaches it.
    #[test]
    fn a_kept_scrap_takes_the_scraps_it_touches() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(4.0, 0.0, 6.0, 2.0, 0.0),
            quad(6.0, 0.0, 8.0, 2.0, 0.0),
            quad(20.0, 0.0, 22.0, 2.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let mut labels = Labels {
            room: vec![Some(1); 5],
            part: (0..5).collect(),
            walk: (0..5).collect(),
        };
        let parts = cut(&g, &mut labels, &[[5.0, 0.0, 1.0]], None);
        let b = confirmed::node(1, rooms::Key(1));
        assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [b]);
        assert_eq!(labels.room, [Some(1), Some(b), Some(b), Some(b), None]);
    }

    /// Three floors apart, the last a confirmed part `b`: the walk with a
    /// check on it takes the next key free, not `b`.
    #[test]
    fn a_derived_part_takes_a_key_no_confirmed_part_has() {
        let mesh = mesh(&[
            quad(0.0, 0.0, 30.0, 30.0, 0.0),
            quad(40.0, 0.0, 42.0, 2.0, 0.0),
            quad(50.0, 0.0, 52.0, 2.0, 0.0),
        ]);
        let graph = Graph::build_with_lava(&mesh, &[], step_up(), &[]);
        let b = confirmed::node(2, rooms::Key(1));
        let mut labels = Labels {
            room: vec![Some(2), Some(2), Some(b)],
            part: vec![0, 1, 2],
            walk: vec![0, 1, 2],
        };
        let parts = cut(&graph, &mut labels, &[[41.0, 0.0, 1.0]], None);
        let c = confirmed::node(2, rooms::Key(2));
        assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [c]);
        assert_eq!(labels.room, [Some(2), Some(c), Some(b)]);
    }
}

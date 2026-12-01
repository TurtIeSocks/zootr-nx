//! An overworld map is one big room: its walk components become parts.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::label::Labels;
use super::{NEAR, confirmed};
use crate::known::{field, flag};
use crate::nav::Level;
use crate::nav::graph::Graph;
use crate::nav::graph::dist;
use crate::rules::rooms;

/// The faces a walk with nothing on it needs to be a part of its own.
const BIG_WALK: usize = 200;

/// Where the things a part is for stand: checks, arrivals and exits.
pub(super) fn held(level: &Level, checks: &BTreeSet<u64>) -> Vec<[f32; 3]> {
    (level.placed.iter())
        .filter(|p| {
            p.hash.is_some_and(|h| checks.contains(&h))
                || p.name == flag::START_POS.get()
                || p.name == field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR.get()
        })
        .map(|p| p.pose.at)
        .collect()
}

/// Cuts each room still whole into its walks, the floor Link walks both
/// ways with nothing in the way: an overworld map is one room, and its
/// places are these parts. The biggest walk stays the room's own; each
/// other takes the next key, with a spot at its first face.
pub(super) fn cut(
    graph: &Graph,
    labels: &mut Labels,
    held: &[[f32; 3]],
) -> BTreeMap<u32, (rooms::Point, String)> {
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
    let (mut keys, mut parts, mut dropped) = (HashMap::new(), BTreeMap::new(), BTreeSet::new());
    for (r, mut walks) in by_room {
        walks.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        // A scrap of floor with nothing on it would be a part no rule needs.
        let (main, rest) = walks.split_at(1);
        let (parts_of, scraps): (Vec<_>, Vec<_>) =
            (rest.iter()).partition(|(size, w, _)| *size >= BIG_WALK || kept.contains(w));
        dropped.extend(scraps.into_iter().map(|&(_, w, _)| (r, w)));
        for (k, &(size, w, first)) in main.iter().chain(parts_of).enumerate().skip(1) {
            let key = rooms::Key(u16::try_from(k).unwrap_or(u16::MAX));
            keys.insert((r, w), key);
            let why = format!("derived: a walk of {size} faces");
            parts.insert(
                confirmed::node(r, key),
                (rooms::Point(graph.centers[first]), why),
            );
        }
    }
    for (r, w) in labels.room.iter_mut().zip(&labels.walk) {
        if r.is_some_and(|n| dropped.contains(&(n, *w))) {
            *r = None;
        }
    }
    labels.room = confirmed::cut(&labels.room, &labels.walk, &keys);
    parts
}

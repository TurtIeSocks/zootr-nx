//! The checks Link brings to him with the Boomerang or a hookshot, and the
//! zones he does it from: each pickup within a weapon's reach of a zone's
//! floor, in sight of his hand.

use std::collections::BTreeSet;

use anyhow::Result;
use oot_api::Ability;
use ounce_formats::par_map;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use zootr_edits::pickups::{FREESTANDING, Kind, LOOSE, LOOSE_KEYS, SILVER, SKULLTULAS};
use zootr_game::checks::ItemCheck;
use zootr_game::known::MapName;
use zootr_logic::damage::kills::fetches;
use zootr_logic::rules::Book;
use zootr_seed::map::shown::State;

use super::super::Ground;
use super::{Pieces, Place, faces_of, mains};
use crate::derive::rooms::area_floor;
use crate::derive::rooms::beans::checks_in;
use crate::derive::rooms::reach::REACH_MAX;
use crate::nav::graph::{Cross, Graph, HAND};
use crate::nav::limits::limits;

/// The pickups that come back on a hook or the Boomerang. A gold skulltula's
/// token does once it's beaten, by the same throw.
const COME_BACK: [&Kind; 5] = [&FREESTANDING, &LOOSE, &LOOSE_KEYS, &SILVER, &SKULLTULAS];

/// How high over a pickup's root its middle is, in m: what he aims at.
const MIDDLE: f32 = 0.35;

/// How far apart the spots he's tried at are, in m.
const APART: f32 = 0.5;

/// A check brought to Link from a zone.
#[derive(Clone, Debug, PartialEq)]
pub struct Fetch {
    /// Its placement, and its name.
    pub hash: u64,
    pub name: String,
    pub at: [f32; 3],
    /// The zone he stands in, by its place among the ones searched.
    pub from: usize,
    /// The nearest spot there that does, and how far his hand is from it.
    pub stand: [f32; 3],
    pub far: f32,
    /// The weapons that get that far.
    pub with: Vec<Ability>,
}

/// The weapons that bring back what's `d` m from Link's hand.
fn with(d: f32) -> Vec<Ability> {
    let mut all = limits().reaching(d);
    all.retain(|w| fetches(w.word()));
    all
}

impl Ground {
    /// The checks of `every` on `map` Link fetches, from each of `places` he
    /// can from.
    pub fn fetches(
        &self,
        romfs: &Romfs,
        map: &MapName,
        (book, places): (&Book, &[Place]),
        every: &[ItemCheck],
        state: &(impl State + Sync),
    ) -> Result<Vec<Fetch>> {
        let every: Vec<ItemCheck> = (every.iter())
            .filter(|c| COME_BACK.iter().any(|k| k.holds(c)))
            .cloned()
            .collect();
        let floor = area_floor(romfs, map, book)?;
        let graph = floor.level.graph();
        let first = floor.level.floors.unwrap_or(usize::MAX);
        let (own, of) = faces_of(&graph, places, first);
        let hand = |[x, y, z]: [f32; 3]| [x, y + HAND, z];
        // The rim of another zone's rock lies under a river's outline as often
        // as not: he stands on the zone's own floor.
        let mut pieces = Pieces::new(of.len());
        for (f, arcs) in graph.arcs.iter().enumerate() {
            let walks = arcs.iter().filter(|a| matches!(a.cross, Cross::Edge(_)));
            (walks.filter(|a| of[a.to] == of[f])).for_each(|a| pieces.join(f, a.to));
        }
        let piece: Vec<usize> = (0..of.len()).map(|f| pieces.of(f)).collect();
        let mut deep = self.swum(&graph, &of, floor.level.child, state);
        (deep.iter_mut().zip(&graph.centers)).for_each(|(deep, &c)| *deep |= graph.deep(c));
        let on_top = (&deep[..], &vec![false; of.len()][..], false);
        let main: Vec<BTreeSet<usize>> = (places.iter().enumerate())
            .map(|(i, p)| mains(&graph, &own, &piece, on_top, i, p, first))
            .map(|faces| faces.into_iter().map(|f| piece[f]).collect())
            .collect();
        // Each zone's floor he may stand on, with how far round its middle it
        // runs.
        let mut floors: Vec<Vec<(usize, f32)>> = vec![vec![]; places.len()];
        for (f, &c) in graph.centers.iter().enumerate() {
            if let Some(p) = of[f].filter(|p| !deep[f] && main[*p].contains(&piece[f])) {
                let corners = graph.mesh.ring(f).iter().map(|e| graph.mesh.vertices[e.a]);
                floors[p].push((f, corners.map(|q| dist(q, c)).fold(0.0, f32::max)));
            }
        }
        let checks = checks_in(&floor.map, &every);
        let found = par_map(&checks, |(hash, name, root)| {
            let at = [root[0], root[1] + MIDDLE, root[2]];
            // A shot from above stops at the water.
            if graph.sunk(at) || !self.over(at, state).is_empty() {
                return vec![];
            }
            let nearest = |floor: &Vec<(usize, f32)>| {
                let near = (floor.iter())
                    .filter(|(f, wide)| dist(hand(graph.centers[*f]), at) - wide <= REACH_MAX);
                let mut spots: Vec<([f32; 3], f32)> = (near.flat_map(|(f, _)| spots(&graph, *f)))
                    .map(|q| (q, dist(hand(q), at)))
                    .filter(|(_, d)| !with(*d).is_empty())
                    .collect();
                spots.sort_by(|a, b| a.1.total_cmp(&b.1));
                spots.into_iter().find(|(q, _)| graph.sees(*q, at))
            };
            (floors.iter().enumerate())
                .filter_map(|(from, floor)| Some((from, nearest(floor)?)))
                .map(|(from, (stand, far))| Fetch {
                    hash: *hash,
                    name: name.clone(),
                    at: *root,
                    from,
                    stand,
                    far,
                    with: with(far),
                })
                .collect()
        });
        Ok(found.into_iter().flatten().collect())
    }
}

/// The spots of face `f` of `graph` he's tried at: its middle, and one each
/// [`APART`] m over it.
fn spots(graph: &Graph, f: usize) -> Vec<[f32; 3]> {
    let corners: Vec<[f32; 3]> = (graph.mesh.ring(f).iter())
        .map(|e| graph.mesh.vertices[e.a])
        .collect();
    let span = |i: usize| {
        let all = corners.iter().map(|q| q[i]);
        let low = all.clone().fold(f32::MAX, f32::min);
        let steps = ((all.fold(f32::MIN, f32::max) - low) / APART) as usize;
        (0..=steps).map(move |n| low + n as f32 * APART)
    };
    let over = span(0).flat_map(|x| span(2).map(move |z| (x, z)));
    (over.filter_map(|(x, z)| Some([x, graph.mesh.height_on(f, x, z)?, z])))
        .chain([graph.centers[f]])
        .collect()
}

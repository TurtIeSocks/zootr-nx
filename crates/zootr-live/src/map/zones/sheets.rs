//! The water Link swims where the navmesh lays no floor: each water's top.

use ounce_formats::NavMesh;
use zootr::map::rooms::Lookup;

use super::surfaces::{Surface, Surfaces};
use super::{CELL, across_by};
use crate::nav::Level;
use crate::nav::floors::{self, Grid, Tri};
use crate::nav::mesh::facing_up;
use crate::nav::water::{self, Water};
use crate::nav::{lens, refine};

/// How far round a spot of water its floor is looked for, in m: past the
/// navmesh's keep off the walls, so the strip it leaves along a moat's
/// wall stays with the moat's bed rather than a sheet over it.
const ROUND: f32 = 0.5;
/// How far over a water's surface floor still stands in it, in m.
const ABOVE: f32 = 0.5;

/// The water Link swims where nothing of `level` floors it (the Well's
/// west pool, a channel's far side): the top of each water he floats in,
/// cut to where the map paints water. A face floors a water when it lies
/// in it within [`ROUND`], at most [`ABOVE`] over its surface, on the map
/// floor its surface draws on: the Well's west pool runs down to its
/// lower floor, whose face under it the upper floor's map doesn't draw.
/// Floor only a flag's waters leave dry floors none.
pub(super) fn swum(level: &Level, surfaces: &Surfaces, rooms: Option<&Lookup>) -> Vec<Tri> {
    let float = water::float(level.child);
    let grid = Grid::faces(&level.mesh, CELL);
    let drawn = |y: f32| rooms.map(|r| r.heights.at(y));
    let floored = |w: &Water, [x, _, z]: [f32; 3]| {
        let surface = w.surface_at(x, z).unwrap_or(w.surface);
        let top = drawn(surface);
        let within = |h: f32| (surface - w.depth - ROUND..=surface + ABOVE).contains(&h);
        let round = [
            [0.0, 0.0],
            [ROUND, 0.0],
            [-ROUND, 0.0],
            [0.0, ROUND],
            [0.0, -ROUND],
        ];
        round.iter().map(|[dx, dz]| (x + dx, z + dz)).any(|(x, z)| {
            (grid.at(x, z).iter())
                .filter(|&&f| !level.flooded(f))
                .filter_map(|&f| level.mesh.height_on(f, x, z))
                .any(|h| within(h) && drawn(h) == top)
        })
    };
    let wet = |p| matches!(surfaces.at(p), Some(Surface::Water | Surface::PoisonWater));
    let mut out = vec![];
    for (i, w) in level
        .waters
        .iter()
        .enumerate()
        .filter(|(_, w)| w.depth >= float)
    {
        // Two waters at one height over one spot are one water: the
        // first's top is the one kept.
        let before = &level.waters[..i];
        let shared = |[x, _, z]: [f32; 3]| {
            let at = |v: &Water| v.surface_at(x, z);
            (before.iter()).any(|v| at(v).zip(at(w)).is_some_and(|(a, b)| (a - b).abs() < ROUND))
        };
        let open = |p| wet(p) && !floored(w, p) && !shared(p);
        let top = floors::joined(&NavMesh::default(), &[sheet(w)]);
        let (cut, _) = refine::refined(&top, |c| across_by(c, open), lens::FINE);
        for f in 0..cut.faces.len() {
            let corners: Vec<[f32; 3]> = cut.ring(f).iter().map(|e| cut.vertices[e.a]).collect();
            let Ok(t) = Tri::try_from(corners) else {
                continue;
            };
            if !floors::whole(&t) {
                continue;
            }
            let middle = std::array::from_fn(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
            if open(middle) {
                out.push(t);
            }
        }
    }
    out
}

/// Water `w`'s top, in triangles facing up: its model's, or its box's at
/// its surface where it has none.
fn sheet(w: &Water) -> Vec<Tri> {
    let [a, b, c, d] = w.corners.map(|[x, z]| [x, w.surface, z]);
    let tops = match w.cover.is_empty() {
        true => vec![[a, b, c], [a, c, d]],
        false => w.cover.clone(),
    };
    (tops.into_iter())
        .filter(floors::whole)
        .map(|[p, q, r]| match facing_up(&[p, q, r]) {
            true => [p, q, r],
            false => [p, r, q],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waters_top_faces_up_from_its_box_or_its_model() {
        let water = |cover| Water {
            name: "FakeWater".into(),
            hash: None,
            // Round the box clockwise seen from above.
            corners: [[0.0, 0.0], [0.0, 2.0], [2.0, 2.0], [2.0, 0.0]],
            cover,
            surface: 3.0,
            depth: 2.0,
            presence: None,
        };
        let boxed = sheet(&water(vec![]));
        assert_eq!(boxed.len(), 2);
        let modelled = sheet(&water(vec![[
            [0.0, 3.0, 0.0],
            [0.0, 3.0, 1.0],
            [1.0, 3.0, 0.0],
        ]]));
        assert_eq!(modelled.len(), 1);
        for t in boxed.iter().chain(&modelled) {
            assert!(facing_up(t), "{t:?}");
            assert!(t.iter().all(|c| c[1] == 3.0), "{t:?}");
        }
    }
}

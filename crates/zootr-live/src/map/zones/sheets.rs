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
///
/// Then the tops as each flag's waters (`drained`) lay them, where they
/// lie elsewhere: the Well's west pool once the Lullaby sinks it. The map
/// paints a water a flag moves where it lies before, so its art is read
/// there. No map floor draws it where it lies now, so what floors it is
/// read from the floor: he floats where its bed lies his float or more
/// under it.
pub(super) fn swum(
    level: &Level,
    surfaces: &Surfaces,
    rooms: Option<&Lookup>,
    drained: &[&[Water]],
) -> Vec<Tri> {
    let float = water::float(level.child);
    let grid = Grid::faces(&level.mesh, CELL);
    let drawn = |y: f32| rooms.map(|r| r.heights.at(y));
    let own = level.waters.iter().map(|w| (w, [0.0; 3], true));
    let moved = drained.iter().flat_map(|waters| waters.iter()).map(|w| {
        let base = |b: &&Water| b.hash.is_some() && b.hash == w.hash;
        let by = level.waters.iter().find(base).map(|b| w.since(b));
        (w, by.unwrap_or_default(), false)
    });
    let waters: Vec<(&Water, [f32; 3], bool)> = own.chain(moved).collect();
    let wet = |p| matches!(surfaces.at(p), Some(Surface::Water | Surface::PoisonWater));
    let mut out = vec![];
    for (i, &(w, by, own)) in (waters.iter().enumerate()).filter(|(_, (w, ..))| w.depth >= float) {
        let floored = |[x, _, z]: [f32; 3]| {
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
            let heights: Vec<f32> = (round.iter().map(|[dx, dz]| (x + dx, z + dz)))
                .flat_map(|(x, z)| {
                    (grid.at(x, z).iter())
                        .filter(|&&f| !own || !level.flooded(f))
                        .filter_map(move |&f| level.mesh.height_on(f, x, z))
                })
                .collect();
            let mut heights = heights.into_iter();
            match own {
                true => heights.any(|h| within(h) && drawn(h) == top),
                // He stands on floor less than his float under it, and
                // with no bed under it it lies in the rock: under a ledge
                // that stood in the water before it sank.
                false => {
                    let stood = |h: f32| (surface - float..=surface + ABOVE).contains(&h);
                    let bed = |h: f32| within(h) && h < surface - float;
                    let (stands, beds) =
                        heights.fold((false, false), |(s, b), h| (s || stood(h), b || bed(h)));
                    stands || !beds
                }
            }
        };
        // Two waters at one height over one spot are one water: the
        // first's top is the one kept.
        let before = &waters[..i];
        let shared = |[x, _, z]: [f32; 3]| {
            let at = |v: &Water| v.surface_at(x, z);
            (before.iter())
                .any(|(v, ..)| at(v).zip(at(w)).is_some_and(|(a, b)| (a - b).abs() < ROUND))
        };
        let painted = |p: [f32; 3]| wet(std::array::from_fn(|k| p[k] - by[k]));
        let open = |p| painted(p) && !floored(p) && !shared(p);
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

//! Paint on the ground: from one spot it spreads over the floor Link can
//! walk on to, a small square at a time, until something stops it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

use ounce_formats::par_map;
use zootr_logic::shape::{Rings, encloses};
use zootr_seed::map::shown::State;

use super::drape::height;
use super::{Ground, Level};
use crate::nav::floors::Tri;
use crate::nav::mesh::{floor_normal, through};

/// How wide a square of paint is, in m.
pub(super) const CELL: f32 = 0.5;
/// How many squares one go may paint.
const MOST: usize = 200_000;
/// Water shallower than this, in m, is only wet ground.
const WET: f32 = 0.05;
/// Two floors no farther apart than this, in m, are one.
pub(super) const SAME: f32 = 0.05;
/// How far over what may be stepped over a wall is looked for, and how high
/// at least, in m.
const OVER: f32 = 0.1;
const LOW: f32 = 0.3;

/// Which water stops paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wet {
    /// None does.
    Crossed,
    /// Any, where it starts or ends.
    Shore,
    /// Water this deep, in m, where Link starts to swim: wading is walking.
    Swum(f32),
}

/// What stops paint.
pub struct Edge<'a> {
    /// The highest ledge it crosses, up or down, in m.
    pub step: f32,
    /// The water it stops at.
    pub wet: Wet,
    /// The zones it stays out of, but for those it starts in.
    pub zones: &'a [(Rings, Level)],
    /// The area a spot is in, where its map holds several: it stays in the
    /// one it starts in.
    pub area: &'a dyn Fn([f32; 3]) -> Option<&'a str>,
}

/// The part of the map one move of a brush covers.
#[derive(Clone, Copy, Debug)]
pub struct Dab {
    pub to: [f32; 2],
    pub radius: f32,
}

/// One painted square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// Its middle.
    pub at: [f32; 3],
    /// How high its corners are: by x, then by z.
    pub corners: [f32; 4],
}

/// A floor at a square's middle.
#[derive(Clone, Copy)]
struct Spot {
    y: f32,
    triangle: usize,
    /// The surface of the water over it.
    surface: Option<f32>,
}

/// A square's place on the grid.
pub(super) type Place = [i32; 2];

pub(super) fn middle(at: Place) -> [f32; 2] {
    at.map(|k| (k as f32 + 0.5) * CELL)
}

/// How far `p` is from the line from `a` to `b`.
fn off([px, pz]: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let [dx, dz] = [b[0] - a[0], b[1] - a[1]];
    let long = dx * dx + dz * dz;
    let t = match long > 0.0 {
        true => (((px - a[0]) * dx + (pz - a[1]) * dz) / long).clamp(0.0, 1.0),
        false => 0.0,
    };
    (a[0] + dx * t - px).hypot(a[1] + dz * t - pz)
}

impl Ground {
    /// The floor paint from `from` covers in `state`, up to `edge`: all of
    /// it, or what a brush drawn to `dab` does.
    pub fn paint(
        &self,
        from: [f32; 3],
        edge: &Edge,
        dab: Option<Dab>,
        state: &impl State,
    ) -> Vec<Paint> {
        let start = [from[0], from[2]];
        let mut seen: HashMap<Place, Vec<Spot>> = HashMap::new();
        let first = start.map(|v| (v / CELL).floor() as i32);
        // Its own square's middle may be off the floor's edge.
        let near = (-1..=1).flat_map(|z| (-1..=1).map(move |x| [x, z]));
        let mut near: Vec<(Place, Spot)> = near
            .map(|by| [first[0] + by[0], first[1] + by[1]])
            .flat_map(|at| {
                let spots = self.spots(at, state);
                spots.into_iter().map(move |s| (at, s))
            })
            .collect();
        let far = |(at, s): &(Place, Spot)| {
            let [x, z] = middle(*at);
            (x - start[0]).hypot(z - start[1]) + (s.y - from[1]).abs() * 2.0
        };
        near.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let Some(first) = near.first().copied().filter(|n| far(n) < 3.0) else {
            return vec![];
        };
        let others: Vec<_> = (edge.zones.iter())
            .filter(|z| !self.within(z, middle(first.0), &first.1, state))
            .collect();
        let area = |at: Place, s: &Spot| {
            let [x, z] = middle(at);
            (edge.area)([x, s.y, z])
        };
        let home = area(first.0, &first.1);
        let covers = |at: Place, s: &Spot| {
            let p = middle(at);
            dab.is_none_or(|d| off(p, start, d.to) <= d.radius)
                && area(at, s) == home
                && !others.iter().any(|z| self.within(z, p, s, state))
        };
        self.flood(first, edge, covers, &mut seen, state)
    }

    /// Every patch of the floor from `lo` to `hi` (x, z) that `keep` keeps,
    /// each as far as paint would spread up to `edge`, the largest first.
    /// Set, `stop` ends it early, with what it has.
    pub fn patches(
        &self,
        [lo, hi]: [[f32; 2]; 2],
        edge: &Edge,
        keep: impl Fn([f32; 3]) -> bool + Sync,
        state: &(impl State + Sync),
        stop: &AtomicBool,
    ) -> Vec<Vec<Paint>> {
        let stopped = || stop.load(Ordering::Relaxed);
        let cell = |v: f32| (v / CELL).floor() as i32;
        let places: Vec<Place> = (cell(lo[1])..=cell(hi[1]))
            .flat_map(|z| (cell(lo[0])..=cell(hi[0])).map(move |x| [x, z]))
            .collect();
        let spots = par_map(&places, |at| {
            if stopped() {
                return vec![];
            }
            let [x, z] = middle(*at);
            let mut spots = self.spots(*at, state);
            spots.retain(|s| {
                !edge
                    .zones
                    .iter()
                    .any(|zone| self.within(zone, [x, z], s, state))
                    && keep([x, s.y, z])
            });
            spots
        });
        let mut seen: HashMap<Place, Vec<Spot>> =
            places.iter().copied().zip(spots.clone()).collect();
        let area = |at: Place, s: &Spot| {
            let [x, z] = middle(at);
            (edge.area)([x, s.y, z])
        };
        let mut done: HashSet<(Place, u32)> = HashSet::new();
        let mut out = vec![];
        for (at, spots) in places.iter().zip(spots) {
            for spot in spots {
                if done.contains(&(*at, spot.y.to_bits())) {
                    continue;
                }
                let home = area(*at, &spot);
                let covers = |to: Place, s: &Spot| {
                    let [x, z] = middle(to);
                    !stopped()
                        && (lo[0]..=hi[0]).contains(&x)
                        && (lo[1]..=hi[1]).contains(&z)
                        && area(to, s) == home
                        && !done.contains(&(to, s.y.to_bits()))
                };
                let patch = self.flood((*at, spot), edge, covers, &mut seen, state);
                done.extend(patch.iter().map(|p| {
                    let [x, y, z] = p.at;
                    ([cell(x), cell(z)], y.to_bits())
                }));
                out.push(patch);
            }
        }
        out.sort_by_key(|p| std::cmp::Reverse(p.len()));
        out
    }

    /// Whether `zone` holds the floor `s` at `p` in `state`.
    fn within(&self, zone: &(Rings, Level), p: [f32; 2], s: &Spot, state: &impl State) -> bool {
        encloses(&zone.0, p)
            && (self.meant(p, &zone.1, state).iter()).any(|(y, _)| (y - s.y).abs() < SAME)
    }

    /// The squares paint gets to from `first` over what `covers` says it
    /// may. The floors `seen` at each place are kept for the next.
    fn flood(
        &self,
        first: (Place, Spot),
        edge: &Edge,
        covers: impl Fn(Place, &Spot) -> bool,
        seen: &mut HashMap<Place, Vec<Spot>>,
        state: &impl State,
    ) -> Vec<Paint> {
        let mut done = HashSet::from([(first.0, first.1.triangle)]);
        let mut next = VecDeque::from([first]);
        let mut out = vec![];
        while let Some((at, spot)) = next.pop_front() {
            out.push(self.square(at, spot.y, spot.triangle));
            if out.len() >= MOST {
                break;
            }
            for by in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                let to = [at[0] + by[0], at[1] + by[1]];
                let spots = (seen.entry(to)).or_insert_with(|| self.spots(to, state));
                for &s in spots.iter() {
                    if done.contains(&(to, s.triangle))
                        || !self.passes((at, &spot), (to, &s), edge, state)
                        || !covers(to, &s)
                    {
                        continue;
                    }
                    done.insert((to, s.triangle));
                    next.push_back((to, s));
                }
            }
        }
        out
    }

    /// The floors at `at`'s middle in `state`, one of each height.
    fn spots(&self, at: Place, state: &impl State) -> Vec<Spot> {
        let p = middle(at);
        let mut found = self.stood(p, state, |_, _| false);
        found.dedup_by(|low, high| high.0 - low.0 < SAME);
        (found.into_iter())
            .map(|(y, triangle, _)| {
                let deep = (self.over([p[0], y, p[1]], state).first()).map(|w| w.deep);
                Spot {
                    y,
                    triangle,
                    surface: deep.filter(|d| *d > WET).map(|d| y + d),
                }
            })
            .collect()
    }

    /// Whether paint goes from one square to the next.
    fn passes(
        &self,
        (from, a): (Place, &Spot),
        (to, b): (Place, &Spot),
        edge: &Edge,
        state: &impl State,
    ) -> bool {
        let [p, q] = [from, to].map(middle);
        let half = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        // Each floor followed to where they meet: a slope is no ledge.
        let meets = |s: &Spot| height(&self.mesh.triangle(s.triangle), half);
        // The surface that counts: a wader's on the bed.
        let on = |s: &Spot| match edge.wet {
            Wet::Swum(deep) => s.surface.filter(|top| top - s.y >= deep),
            _ => s.surface,
        };
        let ([low, high], ledge) = match (on(a), on(b)) {
            // Afloat, the bed doesn't matter.
            (Some(m), Some(n)) => ([m, n], (m - n).abs()),
            (None, None) => ([a.y, b.y], (meets(a) - meets(b)).abs()),
            _ if edge.wet != Wet::Crossed => return false,
            _ => ([a.y, b.y], (meets(a) - meets(b)).abs()),
        };
        let up = edge.step.max(LOW) + OVER;
        ledge <= edge.step && !self.walled([p[0], low + up, p[1]], [q[0], high + up, q[1]], state)
    }

    /// Whether a wall stands between `a` and `b` in `state`, one Link
    /// doesn't see too.
    fn walled(&self, a: [f32; 3], b: [f32; 3], state: &impl State) -> bool {
        let lo = [a[0].min(b[0]), a[2].min(b[2])];
        let hi = [a[0].max(b[0]), a[2].max(b[2])];
        self.mesh.around(lo, hi).into_iter().any(|i| {
            let t: Tri = self.mesh.triangle(i);
            let piece = self.mesh.piece(i);
            !floor_normal(&t)
                && through(a, b, &t)
                && state.there(piece.placed, piece.presence.as_ref())
        })
    }

    /// The square at `at` on the floor `y` high there, a part of `triangle`.
    pub(super) fn square(&self, at: Place, y: f32, triangle: usize) -> Paint {
        let [x, z] = middle(at);
        let t = self.mesh.triangle(triangle);
        let half = CELL / 2.0;
        let corner = |dx: f32, dz: f32| height(&t, [x + dx, z + dz]);
        Paint {
            at: [x, y, z],
            corners: [
                corner(-half, -half),
                corner(half, -half),
                corner(-half, half),
                corner(half, half),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Presence;

    use super::super::tests::{ground, slab, water};
    use super::*;
    use crate::nav::mesh::Wall;

    const ALWAYS: fn(Option<&Presence>) -> bool = |_| true;
    const PLAIN: Edge = plain(&[]);

    const fn plain(zones: &[(Rings, Level)]) -> Edge<'_> {
        Edge {
            step: 0.5,
            wet: Wet::Shore,
            zones,
            area: &|_| None,
        }
    }

    /// `w` moved by `by` along x.
    fn beside(w: Wall, by: f32) -> Wall {
        let triangles = w.triangles.iter();
        Wall {
            triangles: triangles
                .map(|t| t.map(|[x, y, z]| [x + by, y, z]))
                .collect(),
            ..w
        }
    }

    /// How much of the ground `solid` and `waters` make is painted from its
    /// first slab, in m².
    fn area(solid: Vec<Wall>, edge: &Edge) -> f32 {
        let g = ground(solid, vec![]);
        painted(&g, edge, None)
    }

    fn painted(g: &Ground, edge: &Edge, dab: Option<Dab>) -> f32 {
        g.paint([1.2, 100.0, 5.2], edge, dab, &ALWAYS).len() as f32 * CELL * CELL
    }

    fn two(rise: f32) -> Vec<Wall> {
        let next = slab("next", 100.0 + rise, None);
        vec![slab("first", 100.0, None), beside(next, 10.0)]
    }

    #[test]
    fn it_crosses_a_step_and_stops_at_a_ledge() {
        assert_eq!(area(two(0.4), &PLAIN), 200.0);
        assert_eq!(area(two(0.8), &PLAIN), 100.0);
        assert_eq!(area(two(0.8), &Edge { step: 1.0, ..PLAIN }), 200.0);
    }

    #[test]
    fn it_never_jumps_to_a_floor_above() {
        let over = vec![slab("bed", 100.0, None), slab("bridge", 104.0, None)];
        assert_eq!(area(over, &PLAIN), 100.0);
    }

    #[test]
    fn it_stops_at_a_wall_too_thin_to_have_a_floor() {
        let [a, b, c, d] = [
            [5.0, 99.0, 0.0],
            [5.0, 99.0, 10.0],
            [5.0, 103.0, 10.0],
            [5.0, 103.0, 0.0],
        ];
        let fence = Wall::new("fence", vec![[a, b, c], [a, c, d]]);
        let solid = vec![slab("floor", 100.0, None), fence];
        assert_eq!(area(solid, &PLAIN), 50.0);
    }

    #[test]
    fn it_stops_at_the_water_unless_told_to_go_on() {
        // The far slab lies a little lower, under the pool over both.
        let g = ground(
            two(-0.4),
            vec![water(99.9, None), {
                let mut far = water(99.9, None);
                for p in far.triangles.iter_mut().flatten() {
                    p[0] += 10.0;
                }
                far
            }],
        );
        assert_eq!(painted(&g, &PLAIN, None), 100.0);
        let to = |wet| painted(&g, &Edge { wet, ..PLAIN }, None);
        assert_eq!(to(Wet::Crossed), 200.0);
        // 0.3 m deep: waded, or for one who floats that shallow, swum.
        assert_eq!(to(Wet::Swum(0.8)), 200.0);
        assert_eq!(to(Wet::Swum(0.2)), 100.0);
    }

    #[test]
    fn it_stays_out_of_another_zone_and_fills_its_own() {
        let half = |from: f32| {
            let ring = vec![
                [from, 0.0],
                [from + 5.0, 0.0],
                [from + 5.0, 10.0],
                [from, 10.0],
            ];
            [(vec![ring], Level::Near(100.0))]
        };
        let floor = || vec![slab("floor", 100.0, None)];
        let of = |zones: &[(Rings, Level)]| area(floor(), &plain(zones));
        assert_eq!(of(&half(5.0)), 50.0);
        assert_eq!(of(&half(0.0)), 100.0);
    }

    #[test]
    fn it_stays_in_the_area_it_starts_in() {
        let split = |[x, ..]: [f32; 3]| Some(if x < 4.0 { "FakeLake" } else { "FakeField" });
        let g = ground(vec![slab("floor", 100.0, None)], vec![]);
        let edge = Edge {
            area: &split,
            ..PLAIN
        };
        let from = |x| g.paint([x, 100.0, 5.2], &edge, None, &ALWAYS).len();
        assert_eq!([from(1.2), from(8.2)], [160, 240]);
    }

    #[test]
    fn a_brush_paints_what_its_move_covers() {
        let g = ground(vec![slab("floor", 100.0, None)], vec![]);
        let dab = |to| Some(Dab { to, radius: 1.0 });
        let still = painted(&g, &PLAIN, dab([1.2, 5.2]));
        assert!((2.0..4.5).contains(&still), "{still}");
        let moved = painted(&g, &PLAIN, dab([8.2, 5.2]));
        assert!((14.0..20.0).contains(&moved), "{moved}");
    }
}

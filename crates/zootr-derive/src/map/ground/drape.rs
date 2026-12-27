//! A shape seen from above laid over the floor it means (map in 3D spec, 3
//! and 5): what of the ground to tint, and its border along the ground.

use ounce_formats::par_map;
use ounce_formats::vec3::{bounds, cross, sub};
use zootr_game::world::Presence;
use zootr_logic::shape::{Corners, Rings, nearest};

use super::{Ground, Kind};
use crate::nav::floors::Tri;
use crate::nav::mesh::{facing_up, floor_normal};

/// How finely a border follows the ground, in m, and how finely a floor is
/// cut where another takes over.
const FINE: f32 = 0.5;
/// How wide each strip of [`Edges`] is, in m.
const STRIP: f32 = 1.0;
/// How many triangles one thread takes at a time.
const HANDFUL: usize = 2048;
/// Less than this, in m, is no width at all.
const THIN: f32 = 1e-4;
/// Two floors no farther apart than this, in m, are one: a mesh laid over
/// another at the same height.
const SAME: f32 = 0.01;

/// A spot on the map, x and z.
type Spot = [f32; 2];

/// Which floors at a spot a shape means.
#[derive(Clone, Debug, PartialEq)]
pub enum Level {
    /// The one nearest this height.
    Near(f32),
    /// Every one between these heights.
    Between([f32; 2]),
    /// The one a zone with these corners takes.
    Corners(Corners),
}

impl Level {
    /// Those of `floors` at `spot`, by their heights, it means.
    fn of<T: Copy>(&self, spot: Spot, floors: &[(f32, T)]) -> Vec<(f32, T)> {
        match self {
            Self::Near(y) => nearest(floors, *y).into_iter().collect(),
            Self::Between([lo, hi]) => (floors.iter().copied())
                .filter(|f| (lo..=hi).contains(&&f.0))
                .collect(),
            Self::Corners(c) => c.floor(spot, floors).into_iter().collect(),
        }
    }

    /// None of `t` is on a floor it means, by its height alone.
    fn misses(&self, t: &Tri) -> bool {
        match self {
            Self::Near(_) | Self::Corners(_) => false,
            Self::Between([lo, hi]) => t.iter().all(|p| p[1] < *lo) || t.iter().all(|p| p[1] > *hi),
        }
    }

    /// The height nearest which it lies at `spot`: a band open at one end's
    /// is its other end.
    fn middle(&self, spot: Spot) -> f32 {
        match self {
            Self::Near(y) => *y,
            Self::Corners(c) => c.at(spot),
            Self::Between([lo, hi]) => match (*lo > f32::MIN, *hi < f32::MAX) {
                (true, true) => (lo + hi) / 2.0,
                (true, false) => *lo,
                (false, true) => *hi,
                (false, false) => 0.0,
            },
        }
    }
}

/// A shape laid over the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drape {
    pub triangles: Vec<Tri>,
    /// The line round each of its rings, from its first corner back to it.
    pub borders: Vec<Vec<[f32; 3]>>,
}

impl Ground {
    /// The heights of the floors `level` means at `spot`, the highest first,
    /// among what's `there`.
    pub fn level(
        &self,
        spot: Spot,
        level: &Level,
        there: impl Fn(Option<&Presence>) -> bool,
    ) -> Vec<f32> {
        let floors = self.meant(spot, level, &there);
        floors.into_iter().map(|f| f.0).collect()
    }

    /// Where a mark stands at `spot`: on the highest floor `level` means
    /// there, or where it has none on whatever faces up nearest to it.
    pub fn stand(
        &self,
        spot: Spot,
        level: &Level,
        there: impl Fn(Option<&Presence>) -> bool,
    ) -> f32 {
        let floor = self.level(spot, level, &there).first().copied();
        let y = level.middle(spot);
        floor.unwrap_or_else(|| self.face(spot, y, &there).unwrap_or(y))
    }

    /// [`Self::level`]'s floors, each with its triangle.
    fn meant(
        &self,
        spot: Spot,
        level: &Level,
        there: &impl Fn(Option<&Presence>) -> bool,
    ) -> Vec<(f32, usize)> {
        let floors: Vec<(f32, usize)> = (self.stood(spot, there, |_, _| false).into_iter())
            .map(|(y, i, _)| (y, i))
            .collect();
        level.of(spot, &floors)
    }

    /// The shape `rings` draw, on the floors `level` means among what's
    /// `there`.
    pub fn drape(
        &self,
        rings: &Rings,
        level: &Level,
        there: impl Fn(Option<&Presence>) -> bool + Sync,
    ) -> Drape {
        self.drapes(&[(rings.clone(), level.clone())], there)
            .remove(0)
    }

    /// Each of `shapes`, as [`Self::drape`] lays one out.
    pub fn drapes(
        &self,
        shapes: &[(Rings, Level)],
        there: impl Fn(Option<&Presence>) -> bool + Sync,
    ) -> Vec<Drape> {
        let under = par_map(shapes, |(rings, _)| {
            let corners = || rings.iter().flatten().map(|c| [c[0], 0.0, c[1]]);
            corners().next()?;
            let (lo, hi) = bounds(corners());
            let found = self.mesh.around([lo[0], lo[2]], [hi[0], hi[2]]);
            Some((Edges::of(rings, lo[0], hi[0]), found))
        });
        // By handfuls of ground and not by shape: one shape can be most of
        // a map.
        let parts: Vec<_> = (under.iter().enumerate())
            .filter_map(|(s, u)| Some((s, u.as_ref()?)))
            .flat_map(|(s, (edges, found))| found.chunks(HANDFUL).map(move |some| (s, edges, some)))
            .collect();
        let tints = par_map(&parts, |(s, edges, some)| {
            self.tint(some, edges, &shapes[*s].1, &there)
        });
        let rings: Vec<_> = (shapes.iter().enumerate())
            .flat_map(|(s, (rings, level))| rings.iter().map(move |r| (s, r, level)))
            .collect();
        let borders = par_map(&rings, |(_, r, level)| self.border(r, level, &there));
        let mut out = vec![Drape::default(); shapes.len()];
        for ((s, ..), tint) in parts.iter().zip(tints) {
            out[*s].triangles.extend(tint);
        }
        for ((s, ..), border) in rings.iter().zip(borders) {
            out[*s].borders.push(border);
        }
        out
    }

    /// What of triangles `some` lies in the shape of `edges`, on the floors
    /// `level` means.
    fn tint(
        &self,
        some: &[usize],
        edges: &Edges,
        level: &Level,
        there: &impl Fn(Option<&Presence>) -> bool,
    ) -> Vec<Tri> {
        let mut out = vec![];
        for &i in some {
            let t = self.mesh.triangle(i);
            if level.misses(&t) {
                continue;
            }
            let piece = self.mesh.piece(i);
            let floor = piece.ridable
                && piece.kind != Kind::Unseen
                && there(piece.presence.as_ref())
                && floor_normal(&t)
                && facing_up(&t);
            if !floor {
                continue;
            }
            let lies = |p: Spot| {
                let y = height(&t, p);
                (self.meant(p, level, there).iter())
                    .any(|(at, by)| *by == i || (at - y).abs() < SAME)
            };
            for part in within(&t.map(|[x, _, z]| [x, z]), edges) {
                settle(part, &lies, &mut |[a, b, c]| {
                    out.push([a, b, c].map(|p| [p[0], height(&t, p), p[1]]));
                });
            }
        }
        out
    }

    /// The line round `ring` along the ground: on its floor, and where it
    /// has none on whatever faces up nearest to it.
    fn border(
        &self,
        ring: &[Spot],
        level: &Level,
        there: &impl Fn(Option<&Presence>) -> bool,
    ) -> Vec<[f32; 3]> {
        let ends = ring.iter().zip(ring.iter().cycle().skip(1));
        let spots = ends.flat_map(|(a, b)| {
            let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / FINE).ceil().max(1.0) as usize;
            (0..steps).map(move |k| {
                let t = k as f32 / steps as f32;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            })
        });
        let mut last = ring.first().map_or(0.0, |c| level.middle(*c));
        let mut line: Vec<[f32; 3]> = spots
            .map(|spot| {
                let floor = self.level(spot, level, there).first().copied();
                last = floor.unwrap_or_else(|| self.face(spot, last, there).unwrap_or(last));
                [spot[0], last, spot[1]]
            })
            .collect();
        line.extend(line.first().copied());
        line
    }

    /// The ground at `spot` nearest to `y` that faces up, however steep.
    fn face(
        &self,
        [x, z]: Spot,
        y: f32,
        there: &impl Fn(Option<&Presence>) -> bool,
    ) -> Option<f32> {
        (self.mesh.column(x, z).into_iter())
            .filter(|(_, i, piece)| {
                piece.kind != Kind::Unseen
                    && there(piece.presence.as_ref())
                    && facing_up(&self.mesh.triangle(*i))
            })
            .map(|f| f.0)
            .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
    }
}

/// How high `t`'s plane is at `p`.
fn height([a, b, c]: &Tri, p: Spot) -> f32 {
    let n = cross(sub(*b, *a), sub(*c, *a));
    a[1] - (n[0] * (p[0] - a[0]) + n[2] * (p[1] - a[2])) / n[1]
}

/// Hands `take` what of `t` `lies` on the floor meant. One that lies there
/// in part is halved until its parts don't, or are too small to matter.
fn settle(t: [Spot; 3], lies: &impl Fn(Spot) -> bool, take: &mut impl FnMut([Spot; 3])) {
    let [a, b, c] = t;
    let mid = |k: usize| (a[k] + b[k] + c[k]) / 3.0;
    let middle = [mid(0), mid(1)];
    let here = lies(middle);
    // Just inside each corner: on it, a neighbour answers too.
    let near = |p: Spot| [0, 1].map(|k| p[k] + (middle[k] - p[k]) * 0.05);
    let long = |p: Spot, q: Spot| (p[0] - q[0]).hypot(p[1] - q[1]);
    let sides = [long(a, b), long(b, c), long(c, a)];
    let most = sides.iter().copied().fold(0.0, f32::max);
    if most <= FINE || t.iter().all(|p| lies(near(*p)) == here) {
        if here {
            take(t);
        }
        return;
    }
    // Its longest side leads.
    let [p, q, r] = match sides.iter().position(|s| *s == most) {
        Some(1) => [b, c, a],
        Some(2) => [c, a, b],
        _ => t,
    };
    let half = [0, 1].map(|k| (p[k] + q[k]) / 2.0);
    settle([p, half, r], lies, take);
    settle([half, q, r], lies, take);
}

/// The edges of a shape's rings, by the strips of the map from north to
/// south they pass over: a field's are tens of thousands, and a triangle
/// lies over few of them.
struct Edges {
    left: f32,
    strips: Vec<Vec<[Spot; 2]>>,
}

impl Edges {
    /// Those of `rings`, which lie from `left` to `right`.
    fn of(rings: &Rings, left: f32, right: f32) -> Self {
        let count = ((right - left) / STRIP) as usize + 1;
        let mut found = Self {
            left,
            strips: vec![vec![]; count],
        };
        for (a, b) in rings
            .iter()
            .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
        {
            for k in found.strip(a[0].min(b[0]))..=found.strip(a[0].max(b[0])) {
                found.strips[k].push([*a, *b]);
            }
        }
        found
    }

    fn strip(&self, x: f32) -> usize {
        (((x - self.left) / STRIP).max(0.0) as usize).min(self.strips.len() - 1)
    }

    /// Each that may pass between `from` and `to`, once.
    fn between(&self, from: f32, to: f32) -> Vec<[Spot; 2]> {
        let first = self.strip(from);
        (first..=self.strip(to))
            .flat_map(|k| self.strips[k].iter().map(move |e| (k, e)))
            // One over many strips counts in the first of them it's in.
            .filter(|(k, [a, b])| {
                a[0].max(b[0]) >= from
                    && a[0].min(b[0]) <= to
                    && *k == self.strip(a[0].min(b[0])).max(first)
            })
            .map(|(_, e)| *e)
            .collect()
    }
}

/// What of triangle `t` lies in the rings of `edges`, as triangles that wind as it does.
///
/// It's cut into slabs at every corner and crossing. No two lines cross
/// inside one, so what lies in the rings there is between two of them.
fn within(t: &[Spot; 3], edges: &Edges) -> Vec<[Spot; 3]> {
    let span = |k: usize| {
        let of = t.map(|p| p[k]);
        (
            of.into_iter().fold(f32::MAX, f32::min),
            of.into_iter().fold(f32::MIN, f32::max),
        )
    };
    let ((left, right), (top, bottom)) = (span(0), span(1));
    let edges = edges.between(left, right);
    let near: Vec<&[Spot; 2]> = (edges.iter())
        .filter(|[a, b]| a[1].max(b[1]) >= top && a[1].min(b[1]) <= bottom)
        .collect();
    if near.is_empty() {
        // It's all in or all out, by how many edges are over it.
        let [x, z] = [0, 1].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
        let over = (edges.iter())
            .filter(|[a, b]| (a[0] > x) != (b[0] > x))
            .filter(|e| z_at(e, x) < z);
        return match over.count() % 2 {
            1 => vec![*t],
            _ => vec![],
        };
    }
    let sides = [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]];
    let mut cuts: Vec<f32> = t.iter().map(|p| p[0]).collect();
    for e in &near {
        cuts.extend(e.iter().map(|p| p[0]));
        cuts.extend(sides.iter().filter_map(|s| crossing(e, s)));
    }
    cuts.retain(|x| (left..=right).contains(x));
    cuts.sort_by(f32::total_cmp);
    let up = turns(t) > 0.0;
    let mut out = vec![];
    for (from, to) in cuts.iter().zip(&cuts[1..]) {
        if to - from < THIN {
            continue;
        }
        let mid = (from + to) / 2.0;
        // Each line across the slab, by its height in the middle.
        let across = |lines: &mut dyn Iterator<Item = &[Spot; 2]>| {
            let mut found: Vec<[f32; 3]> = lines
                .filter(|[a, b]| (a[0] > mid) != (b[0] > mid))
                .map(|e| [z_at(e, mid), z_at(e, *from), z_at(e, *to)])
                .collect();
            found.sort_by(|a, b| a[0].total_cmp(&b[0]));
            found
        };
        let [low, high] = across(&mut sides.iter())[..] else {
            continue;
        };
        // Every edge counts here, one over or under the triangle too.
        for pair in across(&mut edges.iter()).as_chunks::<2>().0 {
            let lo = if pair[0][0] > low[0] { pair[0] } else { low };
            let hi = if pair[1][0] < high[0] { pair[1] } else { high };
            if hi[0] - lo[0] < THIN {
                continue;
            }
            let [a, b] = [[*from, lo[1]], [*to, lo[2]]];
            let [d, c] = [[*from, hi[1]], [*to, hi[2]]];
            for part in [[a, b, c], [a, c, d]] {
                let turn = turns(&part);
                if turn.abs() > THIN * THIN {
                    let [p, q, r] = part;
                    out.push(if (turn > 0.0) == up { part } else { [p, r, q] });
                }
            }
        }
    }
    out
}

/// Twice `t`'s area, less than none where it winds the other way.
fn turns([a, b, c]: &[Spot; 3]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// How far down the line through `e` is at `x`.
fn z_at([a, b]: &[Spot; 2], x: f32) -> f32 {
    a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
}

/// The x at which `e` and `s` cross.
fn crossing([a, b]: &[Spot; 2], [c, d]: &[Spot; 2]) -> Option<f32> {
    let (e, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let det = e[0] * s[1] - e[1] * s[0];
    let off = [c[0] - a[0], c[1] - a[1]];
    let t = (off[0] * s[1] - off[1] * s[0]) / det;
    let u = (off[0] * e[1] - off[1] * e[0]) / det;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a[0] + e[0] * t)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{flag, ground, slab};
    use super::*;
    use crate::nav::mesh::Wall;

    fn area(t: &[Tri]) -> f32 {
        t.iter()
            .map(|t| turns(&t.map(|[x, _, z]| [x, z])).abs() / 2.0)
            .sum()
    }

    fn square([left, top]: Spot, size: f32) -> Vec<Spot> {
        let (right, bottom) = (left + size, top + size);
        vec![[left, top], [right, top], [right, bottom], [left, bottom]]
    }

    fn all(_: Option<&Presence>) -> bool {
        true
    }

    #[test]
    fn a_shape_is_cut_from_the_floor_its_hole_left_out() {
        let g = ground(vec![slab("bed", 100.0, None)], vec![]);
        let rings = vec![square([1.0, 1.0], 6.0), square([2.5, 2.0], 2.0)];
        let made = g.drape(&rings, &Level::Near(100.0), all);
        assert!((area(&made.triangles) - 32.0).abs() < 0.01);
        assert!(made.triangles.iter().all(facing_up));
        assert!(made.triangles.iter().flatten().all(|p| p[1] == 100.0));
    }

    /// One reaching past the floor's edge is tinted only on it, and one with
    /// a slanted, notched outline holds just what's in it.
    #[test]
    fn a_shape_past_the_floors_edge_or_slanted_is_cut_right() {
        let g = ground(vec![slab("bed", 100.0, None)], vec![]);
        let past = g.drape(&vec![square([6.0, -3.0], 8.0)], &Level::Near(0.0), all);
        assert!((area(&past.triangles) - 20.0).abs() < 0.01);
        let arrow = vec![vec![[1.0, 1.0], [9.0, 5.0], [1.0, 9.0], [4.0, 5.0]]];
        let made = g.drape(&arrow, &Level::Near(100.0), all);
        assert!((area(&made.triangles) - 20.0).abs() < 0.01);
    }

    #[test]
    fn a_shape_over_a_bridge_tints_only_the_floor_it_means() {
        let g = ground(
            vec![slab("bed", 100.0, None), slab("bridge", 104.0, None)],
            vec![],
        );
        let rings = vec![square([2.0, 2.0], 4.0)];
        let ys = |level: Level| {
            let made = g.drape(&rings, &level, all);
            let mut ys: Vec<f32> = made.triangles.iter().flatten().map(|p| p[1]).collect();
            ys.sort_by(f32::total_cmp);
            ys.dedup();
            assert_eq!(made.borders[0].first(), made.borders[0].last());
            (ys, made.borders[0][0][1])
        };
        assert_eq!(ys(Level::Near(101.0)), (vec![100.0], 100.0));
        assert_eq!(ys(Level::Near(103.0)), (vec![104.0], 104.0));
        assert_eq!(
            ys(Level::Between([99.0, 105.0])),
            (vec![100.0, 104.0], 104.0)
        );
        assert_eq!(ys(Level::Between([99.0, 101.0])), (vec![100.0], 100.0));
        assert_eq!(g.level([4.0, 4.0], &Level::Near(103.0), all), [104.0]);
        assert!(g.level([40.0, 4.0], &Level::Near(103.0), all).is_empty());
        // Its floor, the nearest where it has none, and its own height off
        // the ground.
        let stand = |x, level| g.stand([x, 4.0], &level, all);
        assert_eq!(stand(4.0, Level::Between([99.0, 105.0])), 104.0);
        assert_eq!(stand(4.0, Level::Between([f32::MIN, 90.0])), 100.0);
        assert_eq!(stand(40.0, Level::Between([110.0, f32::MAX])), 110.0);
    }

    /// A zone whose corners go from the bed up onto the bridge is tinted on
    /// each as far as it takes it.
    #[test]
    fn a_zone_is_tinted_on_the_floor_its_corners_give() {
        let g = ground(
            vec![slab("bed", 100.0, None), slab("bridge", 104.0, None)],
            vec![],
        );
        let ring = vec![square([0.0, 0.0], 10.0)];
        let corners = Corners::of(&ring, &vec![vec![100.0, 104.0, 104.0, 100.0]]).unwrap();
        let made = g.drape(&ring, &Level::Corners(corners), all);
        let on = |y: f32| {
            let of = made.triangles.iter().filter(|t| t[0][1] == y).copied();
            area(&of.collect::<Vec<_>>())
        };
        assert!((on(100.0) - 50.0).abs() < 3.0, "{}", on(100.0));
        assert!((on(104.0) - 50.0).abs() < 3.0, "{}", on(104.0));
        let y = |x: f32| made.borders[0].iter().find(|p| p[0] == x).unwrap()[1];
        assert_eq!((y(1.0), y(9.0)), (100.0, 104.0));
    }

    /// The bridge covers half the bed, in one big triangle of it.
    #[test]
    fn a_floor_is_cut_where_a_nearer_one_takes_over() {
        let half = Wall::new(
            "step",
            vec![
                [[0.0, 102.0, 0.0], [0.0, 102.0, 10.0], [5.0, 102.0, 10.0]],
                [[0.0, 102.0, 0.0], [5.0, 102.0, 10.0], [5.0, 102.0, 0.0]],
            ],
        );
        let g = ground(vec![slab("bed", 100.0, None), half], vec![]);
        let made = g.drape(&vec![square([0.0, 0.0], 10.0)], &Level::Near(102.0), all);
        let on = |y: f32| {
            let of = made.triangles.iter().filter(|t| t[0][1] == y).copied();
            area(&of.collect::<Vec<_>>())
        };
        assert!((on(102.0) - 50.0).abs() < 0.01, "{}", on(102.0));
        assert!((on(100.0) - 50.0).abs() < 3.0, "{}", on(100.0));
    }

    /// A cliff is no floor, and the border still climbs it.
    #[test]
    fn a_border_goes_along_the_ground_even_where_its_no_floor() {
        let cliff = Wall::new(
            "cliff",
            vec![
                [[0.0, 100.0, 0.0], [0.0, 100.0, 10.0], [4.0, 110.0, 10.0]],
                [[0.0, 100.0, 0.0], [4.0, 110.0, 10.0], [4.0, 110.0, 0.0]],
            ],
        );
        let g = ground(vec![cliff], vec![]);
        let made = g.drape(&vec![square([0.0, 2.0], 4.0)], &Level::Near(100.0), all);
        assert!(made.triangles.is_empty());
        let at = |x: f32| made.borders[0].iter().find(|p| p[0] == x).unwrap()[1];
        assert!((at(2.0) - 105.0).abs() < 0.01 && (at(4.0) - 110.0).abs() < 0.01);
    }

    #[test]
    fn what_isnt_there_is_neither_tinted_nor_covers() {
        let ice = slab("ice", 100.5, flag("FakeFrozen"));
        let g = ground(vec![slab("bed", 100.0, None), ice], vec![]);
        let rings = vec![square([2.0, 2.0], 4.0)];
        let y = |frozen: bool| {
            let there = |p: Option<&Presence>| p.is_none() || frozen;
            let made = g.drape(&rings, &Level::Near(100.0), there);
            assert!((area(&made.triangles) - 16.0).abs() < 0.01);
            made.triangles[0][0][1]
        };
        assert_eq!((y(true), y(false)), (100.5, 100.0));
    }

    #[test]
    fn no_shape_tints_nothing() {
        let g = ground(vec![slab("bed", 100.0, None)], vec![]);
        assert_eq!(g.drape(&vec![], &Level::Near(100.0), all), Drape::default());
    }
}

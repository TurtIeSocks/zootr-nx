//! How high a zone's floor is anywhere in its outline, from the height of
//! each corner (map in 3D spec, 5). What a zone takes and what's tinted for
//! it both ask here.

use super::{Rings, encloses};

/// The height of each corner of an outline, ring by ring, in m.
pub type Heights = Vec<Vec<f32>>;

/// Nearer than this, in m, a spot is on a corner or an edge.
const ON: f32 = 1e-3;

/// Whether `heights` has one for each corner of `rings`.
pub fn fits<T>(rings: &Rings, heights: &[Vec<T>]) -> bool {
    let corners = rings.iter().map(Vec::len);
    corners.eq(heights.iter().map(Vec::len))
}

/// The one of `floors`, by their heights, nearest `y`.
pub fn nearest<T: Copy>(floors: &[(f32, T)], y: f32) -> Option<(f32, T)> {
    let off = |f: &(f32, T)| (f.0 - y).abs();
    (floors.iter().copied()).min_by(|a, b| off(a).total_cmp(&off(b)))
}

/// A corner's x and z, and its height.
type Corner = ([f32; 2], f32);

/// An outline whose corners have heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Corners {
    /// Each ring's corners, x, z and height, all winding one way, with 1,
    /// or -1 for a hole.
    rings: Vec<(f32, Vec<Corner>)>,
    /// The lowest corner and the highest.
    span: [f32; 2],
}

impl Corners {
    /// `rings` with their `heights`: none where they don't fit, or there's
    /// no corner.
    pub fn of(rings: &Rings, heights: &Heights) -> Option<Self> {
        let all = || heights.iter().flatten().copied();
        all().next().filter(|_| fits(rings, heights))?;
        let hole = |i: usize| {
            let at = rings[i].first().copied().unwrap_or_default();
            let mut others = rings.clone();
            others.remove(i);
            encloses(&others, at)
        };
        let signed = (rings.iter().zip(heights).enumerate())
            .map(|(i, (r, h))| {
                let mut ring: Vec<_> = r.iter().copied().zip(h.iter().copied()).collect();
                if turned(r) {
                    ring.reverse();
                }
                (if hole(i) { -1.0 } else { 1.0 }, ring)
            })
            .collect();
        Some(Self {
            rings: signed,
            span: [
                all().fold(f32::INFINITY, f32::min),
                all().fold(f32::NEG_INFINITY, f32::max),
            ],
        })
    }

    /// How high its corners put it at `p`: along an edge what its two ends
    /// give, and inside the more of a corner the nearer it is, so one drawn
    /// on a slope keeps to it (mean value coordinates).
    pub fn at(&self, p: [f32; 2]) -> f32 {
        let (mut sum, mut all) = (0.0, 0.0);
        for (sign, ring) in &self.rings {
            for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let [u, v] = [a, b].map(|(c, _)| [c[0] - p[0], c[1] - p[1]]);
                let [near, far] = [u, v].map(|d| d[0].hypot(d[1]));
                if near < ON {
                    return a.1;
                }
                if far < ON {
                    return b.1;
                }
                let turn = u[0] * v[1] - u[1] * v[0];
                let along = u[0] * v[0] + u[1] * v[1];
                let long = (v[0] - u[0]).hypot(v[1] - u[1]);
                if along < 0.0 && turn.abs() < ON * long {
                    return (a.1 * far + b.1 * near) / (near + far);
                }
                // The tangent of half the angle the edge takes up from `p`.
                let half = sign * turn / (near * far + along).max(f32::EPSILON);
                sum += half * (a.1 / near + b.1 / far);
                all += half * (1.0 / near + 1.0 / far);
            }
        }
        let [low, high] = self.span;
        let y = sum / all;
        // Off the outline they may say nothing.
        if y.is_finite() {
            y.clamp(low, high)
        } else {
            (low + high) / 2.0
        }
    }

    /// The zone's floor at `p`, of `floors` there, by their heights.
    pub fn floor<T: Copy>(&self, p: [f32; 2], floors: &[(f32, T)]) -> Option<(f32, T)> {
        nearest(floors, self.at(p))
    }
}

/// Whether `ring` winds the other way from most.
fn turned(ring: &[[f32; 2]]) -> bool {
    let edges = ring.iter().zip(ring.iter().cycle().skip(1));
    edges.map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>() < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(low: f32, high: f32) -> Vec<[f32; 2]> {
        vec![[low, low], [high, low], [high, high], [low, high]]
    }

    /// A slope: 1 m up for each 2 m along x.
    fn up(rings: &Rings) -> Heights {
        (rings.iter())
            .map(|r| r.iter().map(|c| 100.0 + c[0] / 2.0).collect())
            .collect()
    }

    fn holds_to_the_slope(rings: &Rings, spots: &[[f32; 2]]) {
        let corners = Corners::of(rings, &up(rings)).unwrap();
        for p in spots {
            let y = corners.at(*p);
            assert!((y - 100.0 - p[0] / 2.0).abs() < 0.01, "{p:?}: {y}");
        }
    }

    #[test]
    fn a_zone_drawn_on_a_slope_keeps_to_it() {
        let spots = [[0.5, 0.5], [5.0, 9.0], [9.9, 5.0], [0.0, 0.0], [3.0, 10.0]];
        holds_to_the_slope(&vec![square(0.0, 10.0)], &spots);
        // Wound the other way, with a crowd of corners on one side, and
        // notched.
        let mut back = square(0.0, 10.0);
        back.reverse();
        holds_to_the_slope(&vec![back], &spots);
        let mut crowd = square(0.0, 10.0);
        crowd.splice(1..1, [[1.0, 0.0], [1.5, 0.0], [2.0, 0.0]]);
        crowd.push([3.0, 5.0]);
        holds_to_the_slope(&vec![crowd], &[[5.0, 9.0], [9.0, 5.0], [6.0, 5.0]]);
    }

    /// With a hole in it and a stretch of its own beside it, whichever way
    /// each is wound.
    #[test]
    fn a_zone_of_several_rings_keeps_to_its_slope() {
        let beside: Vec<_> = (square(0.0, 4.0).into_iter())
            .map(|[x, z]| [x + 11.0, z])
            .collect();
        for back in [false, true] {
            let mut hole = square(4.0, 6.0);
            if back {
                hole.reverse();
            }
            let rings = vec![square(0.0, 10.0), hole, beside.clone()];
            holds_to_the_slope(&rings, &[[1.0, 5.0], [3.9, 5.0], [9.5, 2.0], [12.0, 2.0]]);
        }
    }

    /// The bridge crosses a ridge's foot: each of its floors is the one its
    /// corners are near.
    #[test]
    fn a_zone_takes_the_floor_its_corners_give() {
        let ring = vec![square(0.0, 10.0)];
        let floors = [(110.0, 'b'), (100.0, 'a')];
        let at = |y: f32| {
            let corners = Corners::of(&ring, &vec![vec![y; 4]]).unwrap();
            corners.floor([5.0, 5.0], &floors).unwrap().1
        };
        assert_eq!((at(101.0), at(108.0)), ('a', 'b'));
        let corners = Corners::of(&ring, &vec![vec![100.0; 4]]).unwrap();
        assert_eq!(corners.floor::<char>([5.0, 5.0], &[]), None);
    }

    #[test]
    fn heights_that_dont_match_the_corners_make_none() {
        let ring = vec![square(0.0, 10.0)];
        for heights in [vec![], vec![vec![1.0; 3]], vec![vec![1.0; 4], vec![]]] {
            assert_eq!(Corners::of(&ring, &heights), None);
        }
        assert_eq!(Corners::of(&vec![], &vec![]), None);
    }
}

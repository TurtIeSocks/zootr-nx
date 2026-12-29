//! The gaps the Hover Boots or a Cucco carry Link over: further than he
//! jumps, onto floor as high as what he leaves or lower.

use ounce_formats::par_map;

use super::{Border, DROP_MIN, Graph, Hop, LOOK, STEP};
use crate::nav::limits::{Jumps, limits};

impl Graph<'_> {
    /// Each gap the Hover Boots carry Link over, onto level floor either way
    /// or onto floor no more than a drop below. Derive reads its own from
    /// [`Graph::gaps`]: this says what he may get to at all.
    pub fn floats(&self, jumps: &Jumps) -> Vec<Hop> {
        let level = (self.gaps(jumps.hover()).into_iter()).filter(|h| !self.risen(h.leave, h.land));
        let down = self.out_down(|h| jumps.floats(h), |_, _| true);
        level.chain(down).collect()
    }

    /// Each fall a Cucco held overhead carries him out over, from the faces
    /// `from` has: with a jump first, or with none.
    pub fn glides(&self, jumps: &Jumps, from: &[bool]) -> Vec<Hop> {
        self.out_down(|h| jumps.level() + jumps.glide(h), |f, _| from[f])
    }

    /// Each way out over a fall of `h` m no further than `reach(h)`, of those
    /// from a face to another that `keep` has.
    fn out_down(
        &self,
        reach: impl Fn(f32) -> f32 + Sync,
        keep: impl Fn(usize, usize) -> bool + Sync,
    ) -> Vec<Hop> {
        let off = |b: &Border| self.off_edge(b, &reach, &keep);
        par_map(&self.borders(), off).concat()
    }

    /// Those down off border edge `b`, and down onto it: a small floor's
    /// edge sees a wide one that never looks its way. Every floor in reach
    /// counts, as he drops where he likes.
    fn off_edge(
        &self,
        b: &Border,
        reach: impl Fn(f32) -> f32,
        keep: impl Fn(usize, usize) -> bool,
    ) -> Vec<Hop> {
        let drop = limits().drop();
        let mut found: Vec<Hop> = vec![];
        let steps = (reach(drop) / STEP) as usize;
        for d in (1..=steps).map(|i| i as f32 * STEP).filter(|d| *d > LOOK) {
            let past = b.at(d);
            for face in self.faces_over(past[0], past[2]).filter(|f| *f != b.face) {
                let Some(y) = self.mesh.height_on(face, past[0], past[2]) else {
                    continue;
                };
                let there = [past[0], y, past[2]];
                let fall = b.mid[1] - y;
                if !(DROP_MIN..=drop).contains(&fall.abs())
                    || d > reach(fall.abs())
                    || found.iter().any(|h| h.from == face || h.to == face)
                {
                    continue;
                }
                let (from, to, leave, land) = match fall > 0.0 {
                    true => (b.face, face, b.mid, there),
                    false => (face, b.face, there, b.mid),
                };
                if keep(from, to)
                    && self.solid_under(leave)
                    && self.solid_under(land)
                    && !self.leap_walled(leave, land)
                {
                    found.push(Hop {
                        from,
                        to,
                        leave,
                        land,
                    });
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::super::step_up;
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::mesh::{Wall, Walls};

    /// The ways between the floors from 0 to 2 at 10 m and from `x` to 20 at
    /// `y`, both on ground.
    fn on_two(x: f32, y: f32, find: impl Fn(&Graph) -> Vec<Hop>) -> Vec<(usize, usize)> {
        let slab = |x0: f32, x1: f32, y: f32| {
            let (p, q, r, t) = ([x0, y, 0.0], [x1, y, 0.0], [x1, y, 2.0], [x0, y, 2.0]);
            Wall::new("FakeFloor", vec![[p, q, r], [p, r, t]])
        };
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 10.0), quad(x, 0.0, 20.0, 2.0, y)]);
        let walls = Walls::solid_only(vec![slab(0.0, 2.0, 10.0), slab(x, 20.0, y)]);
        let g = Graph::build(&m, &[], step_up()).with_walls(&walls);
        let mut ways: Vec<_> = find(&g).iter().map(|h| (h.from, h.to)).collect();
        ways.sort_unstable();
        ways.dedup();
        ways
    }

    #[test]
    fn the_hover_boots_cross_a_level_gap_both_ways_and_a_lower_one_down() {
        let ways = |x, y| on_two(x, y, |g| g.floats(&limits().jumps()));
        assert_eq!(ways(5.5, 10.0), [(0, 1), (1, 0)]);
        assert_eq!(ways(5.5, 7.0), [(0, 1)]);
        assert_eq!(ways(5.5, 13.0), [(1, 0)]);
        assert!(ways(5.5, 4.0).is_empty(), "further than he drops");
        assert!(ways(7.5, 10.0).is_empty(), "further than he floats");
    }

    /// With a Cucco he goes nowhere level that he can't jump, and further than
    /// the boots a few metres down, from where he has it.
    #[test]
    fn a_cucco_carries_him_further_the_further_he_falls() {
        let jumps = limits().measured(1.0);
        let glides = |x, y, from: [bool; 2]| on_two(x, y, |g| g.glides(&jumps, &from));
        let past = 2.0 + jumps.level() + jumps.glide(3.0);
        assert_eq!(glides(past - 0.5, 7.0, [true, false]), [(0, 1)]);
        assert!(glides(past - 0.5, 7.0, [false, true]).is_empty());
        assert!(glides(past + 0.5, 7.0, [true, false]).is_empty());
        assert!(jumps.level() + jumps.glide(3.0) > jumps.floats(3.0));
    }

    /// Two metres down he gets a little further than across a level gap.
    #[test]
    fn the_hover_boots_carry_him_further_onto_lower_floor() {
        let jumps = limits().measured(1.0);
        let ways = |x, y| on_two(x, y, |g| g.floats(&jumps));
        let past = 2.0 + jumps.hover() + 0.6;
        assert!(ways(past, 10.0).is_empty());
        assert_eq!(ways(past, 8.0), [(0, 1)]);
        assert!(ways(past + 1.0, 8.0).is_empty());
    }
}

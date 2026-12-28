//! The gaps the Hover Boots carry Link over: further than he jumps, onto
//! floor as high as what he leaves or lower.

use ounce_formats::par_map;

use super::{Border, DROP_MIN, Graph, Hop, LOOK, STEP};
use crate::nav::limits::{Jumps, limits};

impl Graph<'_> {
    /// Each gap the Hover Boots carry Link over, onto level floor either way
    /// or onto floor no more than a drop below. Derive reads its own from
    /// [`Graph::gaps`]: this says what he may get to at all.
    pub fn floats(&self, jumps: &Jumps) -> Vec<Hop> {
        let level = (self.gaps(jumps.hover()).into_iter()).filter(|h| !self.risen(h.leave, h.land));
        let down = par_map(&self.borders(), |b| self.floats_down(b, jumps));
        level.chain(down.into_iter().flatten()).collect()
    }

    /// Those down off border edge `b`, and down onto it: a small floor's
    /// edge sees a wide one that never looks its way. Every floor in reach
    /// counts, as he drops where he likes.
    fn floats_down(&self, b: &Border, jumps: &Jumps) -> Vec<Hop> {
        let drop = limits().drop();
        let mut found: Vec<Hop> = vec![];
        let steps = (jumps.floats(drop) / STEP) as usize;
        for d in (1..=steps).map(|i| i as f32 * STEP).filter(|d| *d > LOOK) {
            let past = b.at(d);
            for face in self.faces_over(past[0], past[2]).filter(|f| *f != b.face) {
                let Some(y) = self.mesh.height_on(face, past[0], past[2]) else {
                    continue;
                };
                let there = [past[0], y, past[2]];
                let fall = b.mid[1] - y;
                if !(DROP_MIN..=drop).contains(&fall.abs())
                    || d > jumps.floats(fall.abs())
                    || found.iter().any(|h| h.from == face || h.to == face)
                {
                    continue;
                }
                let (from, to, leave, land) = match fall > 0.0 {
                    true => (b.face, face, b.mid, there),
                    false => (face, b.face, there, b.mid),
                };
                if self.solid_under(leave)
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

    /// The ways between the floors from 0 to 2 at 10 m and from `x` to 12 at
    /// `y`, both on ground.
    fn ways(jumps: &Jumps, x: f32, y: f32) -> Vec<(usize, usize)> {
        let slab = |x0: f32, x1: f32, y: f32| {
            let (p, q, r, t) = ([x0, y, 0.0], [x1, y, 0.0], [x1, y, 2.0], [x0, y, 2.0]);
            Wall::new("FakeFloor", vec![[p, q, r], [p, r, t]])
        };
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 10.0), quad(x, 0.0, 12.0, 2.0, y)]);
        let walls = Walls::solid_only(vec![slab(0.0, 2.0, 10.0), slab(x, 12.0, y)]);
        let g = Graph::build(&m, &[], step_up()).with_walls(&walls);
        let mut ways: Vec<_> = g.floats(jumps).iter().map(|h| (h.from, h.to)).collect();
        ways.sort_unstable();
        ways.dedup();
        ways
    }

    #[test]
    fn the_hover_boots_cross_a_level_gap_both_ways_and_a_lower_one_down() {
        let ways = |x, y| ways(&limits().jumps(), x, y);
        assert_eq!(ways(5.5, 10.0), [(0, 1), (1, 0)]);
        assert_eq!(ways(5.5, 7.0), [(0, 1)]);
        assert_eq!(ways(5.5, 13.0), [(1, 0)]);
        assert!(ways(5.5, 4.0).is_empty(), "further than he drops");
        assert!(ways(7.5, 10.0).is_empty(), "further than he floats");
    }

    /// Two metres down he gets a little further than across a level gap.
    #[test]
    fn the_hover_boots_carry_him_further_onto_lower_floor() {
        let jumps = limits().measured(1.0);
        let past = 2.0 + jumps.hover() + 0.6;
        assert!(ways(&jumps, past, 10.0).is_empty());
        assert_eq!(ways(&jumps, past, 8.0), [(0, 1)]);
        assert!(ways(&jumps, past + 1.0, 8.0).is_empty());
    }
}

//! A map cut to the ground its pause map draws (landmark derive spec, 9):
//! floor off the picture is no floor, but floor a crawl leads to off it,
//! like Hyrule Castle's fairy fountain, or a check past the picture's
//! edge stands on, like its courtyard's crates.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::{Cross, Graph, Via};
use crate::map::art::Pictured;
use crate::nav::Far;
use crate::warp::Placement;

/// How far past the picture's edge floor still counts as drawn, walked,
/// in m: the picture is true to a few metres. Hyrule Castle's fountain
/// crawl opens 2.4 m past it.
const FRINGE: f32 = 4.0;

/// How far under a check its floor is found, in m: a crate or a pot
/// stands on it.
const CHECK_FLOOR: f32 = 1.5;

impl Graph<'_> {
    /// [`Graph::clip`] to what `pic` draws, keeping the floor under each
    /// check among `placed` (`is_check` of its hash) past its frame.
    pub fn clip_to(
        &mut self,
        pic: &Pictured,
        placed: &[Placement],
        is_check: impl Fn(u64) -> bool,
    ) -> Vec<bool> {
        let off: Vec<usize> = (placed.iter())
            .filter(|p| p.hash.is_some_and(&is_check) && !pic.frames(p.pose.at[0], p.pose.at[2]))
            .filter_map(|p| self.nearest_floor(p.pose.at, CHECK_FLOOR, |_| true))
            .map(|s| s.face)
            .collect();
        self.clip(|c| pic.draws(c[0], c[2]), &off, |c| !pic.frames(c[0], c[2]))
    }

    /// Which faces are kept: those `draws`, those walked to within
    /// [`FRINGE`] of them, and those reached from either past a crawl,
    /// then any way on. Then `checked` (a check stands there, past the
    /// picture's edge) and the floor reached from it without coming back
    /// within the edge (`past`). Cuts each arc between a kept face and
    /// another.
    pub fn clip(
        &mut self,
        draws: impl Fn([f32; 3]) -> bool,
        checked: &[usize],
        past: impl Fn([f32; 3]) -> bool,
    ) -> Vec<bool> {
        let crawl = |cross: &Cross| {
            matches!(
                cross,
                Cross::Link {
                    via: Via::Crawl(_),
                    ..
                }
            )
        };
        let n = self.centers.len();
        let mut far = vec![f32::INFINITY; n];
        let mut heap = BinaryHeap::new();
        for f in (0..n).filter(|&f| draws(self.centers[f])) {
            far[f] = 0.0;
            heap.push(Reverse((Far(0.0), f)));
        }
        while let Some(Reverse((Far(d), f))) = heap.pop() {
            for a in self.arcs[f].iter().filter(|a| !crawl(&a.cross)) {
                let to = d + a.cost;
                if to <= FRINGE && to < far[a.to] {
                    far[a.to] = to;
                    heap.push(Reverse((Far(to), a.to)));
                }
            }
        }
        let mut kept: Vec<bool> = far.iter().map(|d| d.is_finite()).collect();
        let mut todo: Vec<usize> = (0..n).filter(|&f| kept[f]).collect();
        while let Some(f) = todo.pop() {
            for a in &self.arcs[f] {
                if !kept[a.to] && (far[f].is_infinite() || crawl(&a.cross)) {
                    kept[a.to] = true;
                    todo.push(a.to);
                }
            }
        }
        // Not past the edge again: Hyrule Castle's courtyard drains into
        // its moat, which runs on undrawn to the river.
        todo = checked.iter().copied().filter(|&f| !kept[f]).collect();
        while let Some(f) = todo.pop() {
            kept[f] = true;
            for a in &self.arcs[f] {
                if !kept[a.to] && past(self.centers[a.to]) {
                    todo.push(a.to);
                }
            }
        }
        for (f, arcs) in self.arcs.iter_mut().enumerate() {
            arcs.retain(|a| kept[a.to] == kept[f]);
        }
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Arc, step_up};
    use super::*;
    use crate::nav::fixture::{mesh, quad};

    /// Three squares in a row, the picture drawing the first: the second,
    /// walked onto from it past the fringe, is cut off. The third, off the
    /// picture too, is kept, since a crawl leads there.
    #[test]
    fn floor_off_the_picture_is_kept_only_past_a_crawl() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 12.0, 2.0, 0.0),
            quad(20.0, 0.0, 22.0, 2.0, 0.0),
        ]);
        let mut g = Graph::build(&m, &[], step_up());
        g.arcs[0].push(Arc {
            to: 2,
            cost: 8.0,
            cross: Cross::Link {
                via: Via::Crawl(None),
                from: [1.0, 0.0, 1.0],
                to: [21.0, 0.0, 1.0],
            },
        });
        assert_eq!(g.clip(|c| c[0] < 2.0, &[], |_| true), [true, false, true]);
        assert!(g.arcs[0].iter().all(|a| a.to != 1), "the edge's arc is cut");
    }

    /// Three squares in a row, the picture drawing the first and its
    /// frame ending past the second: the third, past it, is kept since a
    /// check stands on it, and the second, undrawn within the frame, isn't.
    #[test]
    fn floor_a_check_stands_on_past_the_picture_is_kept() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 12.0, 2.0, 0.0),
            quad(12.0, 0.0, 14.0, 2.0, 0.0),
        ]);
        let mut g = Graph::build(&m, &[], step_up());
        let kept = g.clip(|c| c[0] < 2.0, &[2], |c| c[0] > 12.0);
        assert_eq!(kept, [true, false, true]);
    }
}

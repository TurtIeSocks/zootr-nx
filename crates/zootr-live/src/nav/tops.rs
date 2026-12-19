//! A water's top and the walls stood in it: the walks over the top they
//! stop, and the dives that pass under them.

use super::floors::Round;
use super::graph::{BODY, Cross, Graph, Hop, RADIUS, Via, body_lines};
use super::limits::limits;
use super::mesh::Walls;

/// How far apart the depths a dive is tried at lie, in m.
const STEP: f32 = 0.1;

impl Graph<'_> {
    /// The graph without the walks between two faces laid on a water's
    /// top (those from `first` on) that run through one of `walls`' solid
    /// walls on the way from the one's middle to the other's. A walk to
    /// the floor past a border ends short of that floor's middle, so a
    /// face a wall stands in is walked into from one side and out of on
    /// the other with no wall crossed: the grate across the Well's west
    /// pool, which a face of the pool's top lies in.
    pub fn with_sheets(mut self, first: usize, walls: &Walls) -> Self {
        let round = Round::of(walls);
        self.sheets = Some(first);
        self.keeping(|graph, f, arc| {
            let walk = matches!(arc.cross, Cross::Link { via: Via::Walk, .. });
            let Some(path) = graph
                .walk_path(f, arc)
                .filter(|_| walk && f.min(arc.to) >= first)
            else {
                return true;
            };
            !graph.top_walled(&round, f, arc.to, &path)
        })
    }

    /// Whether a solid wall stands on the way over a water's top from
    /// face `from`'s middle, along `path`, to face `to`'s, at his waist
    /// and his head.
    fn top_walled(&self, round: &Round, from: usize, to: usize, path: &[[f32; 3]]) -> bool {
        let whole = [&[self.centers[from]], path, &[self.centers[to]]].concat();
        round.crosses_any(&body_lines(&whole, &BODY))
    }

    /// Whether a solid wall stands between faces `from` and `to` of a
    /// water's top, on a way that leaves the one at `leave` and lands on
    /// the other at `land`: tested from middle to middle, as its walks
    /// are ([`Graph::with_sheets`]). A top is laid where the map paints
    /// water, a hair past its basin's walls, so the line between two of
    /// its edges can lie in the rock and cross no wall's face.
    pub fn afloat_walled(&self, from: usize, to: usize, leave: [f32; 3], land: [f32; 3]) -> bool {
        self.top_walled(&Round::about(self), from, to, &[leave, land])
    }

    /// Each dive under a wall stood in a water's top: between two of the
    /// top's faces (from `first` on) that a walk would join but for the
    /// wall ([`Graph::with_sheets`]), each way, with how far under the
    /// top it goes. That's the least depth he passes at
    /// ([`Graph::dived`]), tried every [`STEP`] down to the deepest any
    /// scale dives. A wall he passes at the top is none he dives under:
    /// a bank that leans out over the water clears a swimmer's head.
    pub fn dives(&self, first: usize) -> Vec<(Hop, f32)> {
        let round = Round::about(self);
        let most = limits().dive.gold_scale.value;
        let depths = || (0..).map(|i| i as f32 * STEP).take_while(|&d| d <= most);
        let cut = |h: &Hop| {
            h.from.min(h.to) >= first && self.top_walled(&round, h.from, h.to, &[h.leave, h.land])
        };
        let under = |h: Hop| {
            let deep = depths().find(|&d| self.dived(&round, &h, d))?;
            if deep == 0.0 {
                return None;
            }
            let back = Hop {
                from: h.to,
                to: h.from,
                leave: h.land,
                land: h.leave,
            };
            Some([(h, deep), (back, deep)])
        };
        (self.joins().into_iter().filter(cut))
            .filter_map(under)
            .flatten()
            .collect()
    }

    /// Whether he passes from the middle of `h`'s first face to the
    /// middle of its second, `deep` m under the top they lie on: straight
    /// down, level along `h` and straight up, through no solid wall, his
    /// half-width over and under his line. Where the water is shallower,
    /// the way down meets its bed.
    fn dived(&self, round: &Round, h: &Hop, deep: f32) -> bool {
        let down = |p: [f32; 3]| [p[0], p[1] - deep, p[2]];
        let (a, b) = (self.centers[h.from], self.centers[h.to]);
        let way = [a, down(a), down(h.leave), down(h.land), down(b), b];
        !round.crosses_any(&body_lines(&way, &[-RADIUS, 0.0, RADIUS]))
    }
}

#[cfg(test)]
mod tests {
    use ounce_formats::NavMesh;

    use super::*;
    use crate::nav::floors::{Tri, joined};
    use crate::nav::mesh::Wall;

    /// Three strips of a water's top, a border apart.
    fn strips() -> NavMesh {
        let strip = |x0: f32, x1: f32| {
            let (a, b) = ([x0, 0.0, -0.25], [x1, 0.0, -0.25]);
            let (c, d) = ([x1, 0.0, 0.25], [x0, 0.0, 0.25]);
            vec![[a, c, b], [a, d, c]]
        };
        joined(
            &NavMesh::default(),
            &[strip(-1.0, -0.5), strip(-0.4, 0.1), strip(0.2, 0.7)],
        )
    }

    /// A grate in the middle strip, past where the walk onto it from the
    /// west lands, from 3 m over the top down to `foot`.
    fn grate(foot: f32) -> Wall {
        let (lo, hi) = ([0.05, foot, -1.0], [0.05, 3.0, 1.0]);
        let face: Vec<Tri> = vec![
            [lo, [0.05, 3.0, -1.0], [0.05, foot, 1.0]],
            [[0.05, 3.0, -1.0], hi, [0.05, foot, 1.0]],
        ];
        Wall::new("FakeGrate", face)
    }

    #[test]
    fn a_walk_over_a_waters_top_stops_at_a_wall_stood_in_one_of_its_faces() {
        let mesh = strips();
        let walls = Walls::solid_only(vec![grate(-1.0)]);
        // Whether the west strip's first face walks to the east strip.
        let east = |graph: &Graph| {
            let mut seen = vec![false; graph.arcs.len()];
            let mut next = vec![0];
            while let Some(f) = next.pop() {
                if !std::mem::replace(&mut seen[f], true) {
                    next.extend(graph.arcs[f].iter().map(|a| a.to));
                }
            }
            seen[4] || seen[5]
        };
        let graph = Graph::build(&mesh, &[], 1.0).with_floors(0, &walls);
        assert!(east(&graph), "the walks' own lines miss the grate");
        assert!(!east(&graph.with_sheets(0, &walls)));
    }

    /// He dives under a grate once his whole body is under its foot, and
    /// not where the bed lies too little under it.
    #[test]
    fn a_dive_passes_under_a_wall_stood_in_a_waters_top() {
        let mesh = strips();
        let dives = |walls: &Walls| {
            let graph = Graph::build(&mesh, &[], 1.0).with_floors(0, walls);
            graph.with_sheets(0, walls).with_walls(walls).dives(0)
        };
        let found = dives(&Walls::solid_only(vec![grate(-1.0)]));
        // Both ways between the middle strip and the east one.
        assert!(!found.is_empty());
        for (h, deep) in &found {
            assert_eq!(h.from.max(h.to) / 2, 2, "{h:?}");
            assert_eq!(h.from.min(h.to) / 2, 1, "{h:?}");
            assert!((1.3..=1.5).contains(deep), "{deep}");
        }
        let bed = |y: f32| {
            let (a, b) = ([-2.0, y, -2.0], [2.0, y, -2.0]);
            let (c, d) = ([2.0, y, 2.0], [-2.0, y, 2.0]);
            Wall::new("FakeBed", vec![[a, c, b], [a, d, c]])
        };
        let shallow = Walls::solid_only(vec![grate(-1.0), bed(-1.4)]);
        assert!(dives(&shallow).is_empty());
        let deep = Walls::solid_only(vec![grate(-1.0), bed(-3.0)]);
        assert_eq!(dives(&deep).len(), found.len());
    }
}

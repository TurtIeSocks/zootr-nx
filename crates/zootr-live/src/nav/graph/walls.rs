//! A graph's walls: which walks, jumps and falls an invisible or solid wall
//! stops, and where a fall starts from a ledge.

use ounce_formats::par_map;

use super::super::mesh::{WallSet, Walls, facing_up, floor_normal, through};
use super::hops::across;
use super::{Arc, BODY, Cross, DROP_MIN, Graph, RADIUS, STEP_MIN, Via, body_hits};

/// The height above the floor a jump or fall is tested against solid
/// walls at: over the lips and curbs a floor's mesh has at its edges.
const OVER: [f32; 1] = [1.0];
/// How far below and above the floor a solid under Link's feet is
/// looked for, past the mesh's edge.
const LIP: f32 = 0.3;
/// How far past the mesh's edge a ledge is looked for, and in what steps.
const LEDGE_MAX: f32 = 2.0;
const LEDGE_STEP: f32 = 0.05;

/// How far over a water's surface a swimmer's head is, in m.
const HEAD: f32 = 0.3;
/// How far out from each shore a swim's line is tested, in m: the shore
/// point sits on land, past its edge.
const SHORE_OFF: f32 = 1.0;

/// How far back on the floor, in m, a fall's path is tested from.
const BACK: f32 = 0.1;

/// `a` moved `d` along the level line toward `b`: back from it for a
/// negative `d`.
fn toward(a: [f32; 3], b: [f32; 3], d: f32) -> [f32; 3] {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let len = dx.hypot(dz).max(1e-6);
    [a[0] + dx / len * d, a[1], a[2] + dz / len * d]
}

/// [`body_hits`] against `walls`.
fn walls_hit(walls: &WallSet, path: &[[f32; 3]], heights: &[f32]) -> bool {
    body_hits(path, heights, |a, b| walls.crosses(a, b))
}

impl<'a> Graph<'a> {
    /// The graph with `walls` for its jumps and falls to hit, without the
    /// walks, steps and drops whose path passes through an invisible one at
    /// Link's waist or head: Link stops at an invisible wall the mesh runs
    /// through.
    pub fn with_walls(mut self, walls: &'a Walls) -> Self {
        (self.walls, self.solid, self.unread) = (&walls.air, &walls.solid, &walls.unread);
        self.keeping(|graph, f, arc| {
            let path = match arc.cross {
                // A swim crosses open water: a wall standing out of it
                // over the line between the shores stops it. Tested at
                // a swimmer's head, off the shores' own edges.
                Cross::Link {
                    via: Via::Swim(h),
                    from,
                    to,
                } => return !graph.swim_walled(h, from, to),
                Cross::Link {
                    via: Via::Drop,
                    from,
                    to,
                } => vec![from, to],
                _ => match graph.walk_path(f, arc) {
                    Some(path) => path,
                    None => return true,
                },
            };
            !(path.windows(2)).any(|leg| graph.walled(leg[0], leg[1]))
        })
    }

    /// The graph with only the arcs `keep` says to keep, asked of each
    /// with the face it leaves. No answer hangs on another's, so the faces
    /// are spread over the cores.
    pub(in crate::nav) fn keeping(
        mut self,
        keep: impl Fn(&Self, usize, &Arc) -> bool + Sync,
    ) -> Self {
        let faces: Vec<usize> = (0..self.arcs.len()).collect();
        let kept = par_map(&faces, |&f| -> Vec<bool> {
            self.arcs[f].iter().map(|arc| keep(&self, f, arc)).collect()
        });
        for (arcs, kept) in self.arcs.iter_mut().zip(kept) {
            let mut kept = kept.into_iter();
            arcs.retain(|_| kept.next().unwrap_or(true));
        }
        self
    }

    /// The path a walk or a step along `arc` from face `f` takes: from
    /// the face's middle over the middle of the edge it crosses to the
    /// next face's, or from where its link leaves to where it arrives. A
    /// step's starts at the height it steps up to: he climbs its riser,
    /// which is no wall to him. `None` for any other link.
    pub(in crate::nav) fn walk_path(&self, f: usize, arc: &Arc) -> Option<Vec<[f32; 3]>> {
        match arc.cross {
            Cross::Edge([a, b]) => Some(vec![
                self.centers[f],
                std::array::from_fn(|i| (a[i] + b[i]) / 2.0),
                self.centers[arc.to],
            ]),
            Cross::Link {
                via: Via::Step,
                from,
                to,
            } => Some(vec![[from[0], from[1].max(to[1]), from[2]], to]),
            Cross::Link {
                via: Via::Walk,
                from,
                to,
            } => Some(vec![from, to]),
            Cross::Link { .. } => None,
        }
    }

    /// Whether a wall stands over the water `hash` between shores `a` and
    /// `b`, at a swimmer's head and [`SHORE_OFF`] out from each.
    fn swim_walled(&self, hash: Option<u64>, a: [f32; 3], b: [f32; 3]) -> bool {
        let Some(w) = self
            .waters
            .iter()
            .find(|w| w.hash == hash && hash.is_some())
        else {
            return false;
        };
        let len = crate::checks::flat(a, b);
        if len <= 2.0 * SHORE_OFF {
            return false;
        }
        let at = |t: f32| {
            let (x, z) = (a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t);
            [x, w.surface_at(x, z).unwrap_or(w.surface) + HEAD, z]
        };
        let (s, e) = (at(SHORE_OFF / len), at(1.0 - SHORE_OFF / len));
        self.walls.crosses(s, e) || self.solid.crosses(s, e)
    }

    /// Whether an invisible wall stands on the way from floor `a` to floor
    /// `b`, at Link's waist or head.
    pub fn walled(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        walls_hit(self.walls, &[a, b], &BODY)
    }

    /// Whether a jump or a fall from floor `a` to floor `b` hits a wall,
    /// seen or not. A jump goes level with the higher floor. A fall goes
    /// out to `b` or past the real ledge (the mesh stops short of it),
    /// whichever is further, then straight down: whatever it meets on the
    /// way, Link lands on instead.
    pub fn leap_walled(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        self.walled_from(a, b, 0.0)
    }

    /// [`Self::leap_walled`] for a fall off `a`, tested from a step back on
    /// the floor: a wall rising at the floor's very edge is missed by a
    /// line starting on it, and the fall runs down inside the wall or
    /// behind it. Off a climb's face (vines) the step back lies inside the
    /// wall it hangs on, and the step out leaves solid: tested from the
    /// face.
    pub fn fall_walled(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        self.walled_from(a, b, BACK)
    }

    /// Whether a wall, seen or not, stands on a climb's last step between
    /// floors `a` and `b`: from over the lower one, at the higher one's
    /// height, level onto the higher. The face he climbs is no wall to
    /// him. It stops [`RADIUS`] short of the floor: its edge may lie at
    /// the foot of a wall standing behind it.
    pub fn climb_walled(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let (low, high) = if a[1] <= b[1] { (a, b) } else { (b, a) };
        let over = [low[0], high[1], low[2]];
        let short = RADIUS.min(crate::checks::flat(over, high));
        let path = [over, toward(high, over, short)];
        walls_hit(self.walls, &path, &BODY) || walls_hit(self.solid, &path, &OVER)
    }

    /// Whether a solid wall stands on a level jump from floor `a` to
    /// floor `b`, tested from his half-width back on each floor. The
    /// mesh runs up to a wall's face and a little into it, so the line
    /// between two floors either side of one wall starts and ends inside
    /// it and crosses neither face: a locked room of the Well's and the
    /// corridor beside it, 1.1 m of wall between them. He stands no
    /// nearer a wall than his half-width, so a floor less than that deep
    /// before a wall is no place a jump leaves or lands.
    pub fn jump_walled(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let y = a[1].max(b[1]);
        let back = |p: [f32; 3], from: [f32; 3]| {
            let q = toward(p, from, -RADIUS);
            [q[0], y, q[2]]
        };
        walls_hit(self.solid, &[back(a, b), back(b, a)], &OVER)
    }

    fn walled_from(&self, a: [f32; 3], b: [f32; 3], back: f32) -> bool {
        let path = if b[1] < a[1] - DROP_MIN {
            let Some(p) = self.ledge(a, b) else {
                return true;
            };
            let behind = toward(a, b, -back);
            let up = |q: [f32; 3]| [q[0], q[1] + OVER[0], q[2]];
            let start = if self.solid.leaves(up(behind), up(a)) {
                a
            } else {
                behind
            };
            vec![start, [p[0], a[1], p[2]], [p[0], b[1], p[2]]]
        } else if b[1] > a[1] {
            vec![a, [a[0], b[1], a[2]], b]
        } else {
            vec![a, [b[0], a[1], b[2]], b]
        };
        walls_hit(self.walls, &path, &BODY) || walls_hit(self.solid, &path, &OVER)
    }

    /// Whether open air joins `a` and `b` at height `y`: no floor near
    /// `y` anywhere under the line between them, and no wall across it.
    /// Two falls into one pit see each other over it; a walkway or a wall
    /// between two pits parts them.
    pub fn open_between(&self, a: [f32; 3], b: [f32; 3], y: f32) -> bool {
        const STEP: f32 = 0.25;
        let (pa, pb) = ([a[0], y, a[2]], [b[0], y, b[2]]);
        let n = ((b[0] - a[0]).hypot(b[2] - a[2]) / STEP).ceil().max(1.0) as usize;
        let at = |i: usize| {
            let t = i as f32 / n as f32;
            [pa[0] + (pb[0] - pa[0]) * t, y, pa[2] + (pb[2] - pa[2]) * t]
        };
        (0..=n).all(|i| self.floor(at(i), DROP_MIN).is_none())
            && !walls_hit(self.walls, &[pa, pb], &BODY)
            && !walls_hit(self.solid, &[pa, pb], &OVER)
    }

    /// Whether floor rises into a level gap from `a` to `b`, a step or
    /// more over the line, under the line's height over the floor: floor
    /// the mesh refused Link (under a roof too low, inside a wall), so no
    /// open air to float or jump over, though the line clears it.
    pub fn risen(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let y = a[1].max(b[1]);
        across(a, b).into_iter().any(|p| {
            let (lo, hi) = ([p[0], y + STEP_MIN, p[2]], [p[0], y + OVER[0], p[2]]);
            (self.solid).any_near(lo, hi, |_, t| {
                floor_normal(t) && facing_up(t) && through(lo, hi, t)
            })
        })
    }

    /// Where Link starts down from floor `a` heading for `b` below: over
    /// `b`, or past the last solid under his feet and his body's width
    /// more, whichever is further. `None` when the floor runs on further
    /// than a fall looks.
    fn ledge(&self, a: [f32; 3], b: [f32; 3]) -> Option<[f32; 3]> {
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let len = dx.hypot(dz).max(1e-6);
        let at = |d: f32| [a[0] + dx / len * d, a[1], a[2] + dz / len * d];
        let clear = (0..=(LEDGE_MAX / LEDGE_STEP) as usize)
            .map(|i| i as f32 * LEDGE_STEP)
            .find(|&d| !self.solid_under(at(d)))?;
        Some(at((clear + RADIUS).max(len)))
    }

    /// Whether a solid stands under Link's feet at `p`, within [`LIP`]
    /// over or under it.
    pub(super) fn solid_under(&self, p: [f32; 3]) -> bool {
        let (top, foot) = ([p[0], p[1] + LIP, p[2]], [p[0], p[1] - LIP, p[2]]);
        self.solid.crosses(top, foot)
    }
}

//! The jumps and falls a graph adds across its mesh's borders: gaps, leaps
//! and plunges, and the borders they leave from. Hookshot pulls too.

use std::collections::{HashMap, HashSet};

use ounce_formats::closest;
use ounce_formats::par_map;

use super::{Border, DROP_MIN, Graph, Hop, LOOK, STEP, Snap, dist};
use crate::nav::lens;
use crate::nav::limits::limits;

/// The widest gap in the navmesh read as unknown floor, in m: a doorway's
/// strip the bake left out (Jabu-Jabu's corridors, 3 to 4.5 m).
pub const BLIND_REACH: f32 = 5.0;
/// How steeply unknown floor may rise across its gap: a walkable ramp.
const BLIND_SLOPE: f32 = 0.5;
/// How far under a spot collision still says what's there, in m: a pit's
/// floor or rim. Not further: the room below's ceiling (Jabu-Jabu's Scrub
/// Room, 17 m under the Moving Floor Hall) says nothing about this floor.
const BLIND_DEPTH: f32 = 3.0;
/// How high over his floor Link fires the hookshot from, in m.
pub const HAND: f32 = 1.2;
/// How far from a target the floor Link lands on is looked for, and how
/// far over the target that floor may stand (a ledge he's pulled onto).
const PULL_LAND: f32 = 3.0;
const PULL_UP: f32 = 1.5;
/// How far under a target Link may drop from it, when no floor stands
/// within [`PULL_LAND`] of it, in m.
const PULL_DROP: f32 = 6.0;
/// How far short of a target its line is tested: the target stands in
/// its own wall.
const PULL_SHORT: f32 = 0.5;
/// How far back from a target its line is tested for running in the
/// ground under its floor ([`Graph::in_ground`]), in steps of how far, and
/// how deep under that floor counts, in m.
const GROUND_NEAR: f32 = 3.0;
const GROUND_STEP: f32 = 0.25;
const GROUND_DEEP: f32 = 2.0;
/// How far back from the face its tip hit a pull stops Link, across the
/// ground: his body's half-width. He lands under that point, on his own
/// side of the target: a chest hit from behind leaves him behind it.
const PULL_STOP: f32 = 0.4;
/// How many spots of one walk part try their line before it gives up.
const PULL_TRIES: usize = 8;

impl<'a> Graph<'a> {
    /// Each gap across which another face sits within `reach` of a border
    /// edge and no more than a step above or below it: the floor a jump
    /// lands on. Both ways: a level gap seen only from one side (a short
    /// edge facing a doorway, a long wall edge on the other) is jumped
    /// back across the same line.
    pub fn gaps(&self, reach: f32) -> Vec<Hop> {
        self.both_ways(self.gaps_out(reach, false))
    }

    /// [`Self::gaps`], with the landing looked for `reach` out too. The
    /// spots looked at stand a quarter metre apart and stop up to that
    /// short of `reach`, so a gap nearly as wide as the jump has its far
    /// side past the last of them (the false floor over Dead Hand's room:
    /// 2.66 m, a child's jump 2.72 and the last spot 2.5).
    pub fn gaps_to(&self, reach: f32) -> Vec<Hop> {
        self.both_ways(self.gaps_out(reach, true))
    }

    /// `found`, and each hop of it back the way it came where none goes.
    fn both_ways(&self, mut found: Vec<Hop>) -> Vec<Hop> {
        let ways: HashSet<(usize, usize)> = found.iter().map(|h| (h.from, h.to)).collect();
        let back: Vec<Hop> = (found.iter())
            .filter(|h| !ways.contains(&(h.to, h.from)))
            .map(|h| Hop {
                from: h.to,
                to: h.from,
                leave: h.land,
                land: h.leave,
            })
            .collect();
        found.extend(back);
        found
    }

    /// The hops `hop` finds from each border edge, in the borders' order.
    /// Each edge is looked at alone, so they're spread over the cores.
    fn hops_out<H>(&self, hop: impl Fn(&Border) -> H + Sync) -> Vec<Hop>
    where
        H: IntoIterator<Item = Hop> + Send,
    {
        let found = par_map(&self.borders(), hop);
        found.into_iter().flatten().collect()
    }

    /// Each gap a border edge's midpoint looks straight out across: onto
    /// the first floor within a step over or under the edge, and when
    /// that lies deeper than a drop's start under it, on past it to floor
    /// as high as the edge. Floor in the gap a step down lies under the
    /// jump, and he flies on over it to the ledge across (Death Mountain
    /// Trail's Boulder 4 ledge, over the trail 2.5 m down). With `far`,
    /// `reach` out is looked at as well.
    fn gaps_out(&self, reach: f32, far: bool) -> Vec<Hop> {
        let rise = self.step_up;
        self.hops_out(|b| {
            let (face, mid) = (b.face, b.mid);
            let level = |h: f32| h >= mid[1] - DROP_MIN;
            // The floor nearest the edge's height `d` out, within `low` under
            // it and a step over it.
            let under = |d: f32, low: f32| {
                let past = b.at(d);
                (self.faces_over(past[0], past[2]))
                    .filter_map(|f| Some((f, self.mesh.height_on(f, past[0], past[2])?)))
                    .filter(|&(_, h)| (mid[1] - low..=mid[1] + rise).contains(&h))
                    .min_by(|a, b| (a.1 - mid[1]).abs().total_cmp(&(b.1 - mid[1]).abs()))
                    .map(|(to, h)| (d, to, [past[0], h, past[2]]))
            };
            let steps = || {
                (0..)
                    .map(|i| LOOK + i as f32 * STEP)
                    .take_while(|&d| d <= reach)
                    .chain(far.then_some(reach))
            };
            let first = steps().find_map(|d| under(d, rise));
            let on = first.filter(|f| !level(f.2[1])).and_then(|f| {
                steps()
                    .filter(|&d| d > f.0)
                    .find_map(|d| under(d, DROP_MIN))
            });
            [first, on]
                .into_iter()
                .flatten()
                .filter_map(move |(d, to, land)| {
                    let clear = to != face && d > LOOK && !self.leap_walled(mid, land);
                    clear.then_some(Hop {
                        from: face,
                        to,
                        leave: mid,
                        land,
                    })
                })
                .collect::<Vec<_>>()
        })
    }

    /// Each gap Link clears by running off an edge onto floor below it,
    /// further out than a plain drop lands: the first floor under his path
    /// within a drop's fall, no further out than a running jump carries
    /// him for that fall ([`super::limits::Limits::leap`]). Both ends stand
    /// on the level's collision: floor with none under it (terrain, not read
    /// yet) has no walls to stop a leap either.
    pub fn leaps(&self) -> Vec<Hop> {
        let l = limits();
        let (rise, fall) = (self.step_up, l.drop());
        let far = l.leap(fall);
        // The highest floor under `p`, from a step over it to a fall under.
        let under = |p: [f32; 3]| {
            (self.faces_over(p[0], p[2]))
                .filter_map(|f| Some((f, self.mesh.height_on(f, p[0], p[2])?)))
                .filter(|&(_, h)| h <= p[1] + rise && h >= p[1] - fall)
                .max_by(|a, b| a.1.total_cmp(&b.1))
        };
        self.hops_out(|b| {
            let (face, mid) = (b.face, b.mid);
            // Floor just past the edge: he walks on or drops, no leap.
            if under(b.at(LOOK)).is_some() {
                return None;
            }
            let mut d = LOOK + STEP;
            while d <= far {
                let past = b.at(d);
                if let Some((floor, h)) = under(past) {
                    let land = [past[0], h, past[2]];
                    let hop = Hop {
                        from: face,
                        to: floor,
                        leave: mid,
                        land,
                    };
                    let low = mid[1] - h >= DROP_MIN;
                    let far_enough = d <= l.leap(mid[1] - h);
                    let known = self.solid_under(mid) && self.solid_under(land);
                    let clear = low && floor != face && far_enough && known;
                    return (clear && !self.leap_walled(mid, land)).then_some(hop);
                }
                d += STEP;
            }
            None
        })
    }

    /// Each hookshot pull to the target at `at`, with how far it shoots:
    /// from every walk part with a floor spot whose hand is within
    /// `reach` of it and sees it past every solid wall, its nearest such
    /// spot, to the floor under where the pull stops him.
    /// With `drop`, a target high over its ledge leaves Link hanging, and
    /// he drops onto the floor under it.
    pub fn pulls(&self, at: [f32; 3], reach: f32, drop: bool) -> Vec<(Hop, f32)> {
        self.pulls_to(at, reach, drop, 0.0, &|hand| dist(hand, at))
    }

    /// [`Graph::pulls`] measured to a target with a body: `far` says how
    /// far a hand stands from its nearest face, none of which is more than
    /// `spread` from `at`.
    pub fn pulls_to(
        &self,
        at: [f32; 3],
        reach: f32,
        drop: bool,
        spread: f32,
        far: &dyn Fn([f32; 3]) -> f32,
    ) -> Vec<(Hop, f32)> {
        let part = self.walk_parts();
        let hand = |p: [f32; 3]| [p[0], p[1] + HAND, p[2]];
        let mesh = self.mesh;
        let mut spots: Vec<(f32, usize, [f32; 3])> =
            (self.faces_near(at[0], at[2], reach + spread))
                .into_iter()
                .flat_map(|f| {
                    (mesh.ring(f).iter())
                        .map(move |e| (f, closest(mesh.vertices[e.a], mesh.vertices[e.b], at)))
                })
                .map(|(f, p)| (far(hand(p)), f, p))
                .filter(|s| s.0 <= reach)
                .collect();
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut tried, mut done) = (HashMap::new(), HashSet::new());
        let mut found = vec![];
        for (d, f, p) in spots {
            let tries = tried.entry(part[f]).or_insert(0);
            if done.contains(&part[f]) || *tries >= PULL_TRIES {
                continue;
            }
            *tries += 1;
            let stop = pull_stop(hand(p), at, d);
            let Some(land) = self.pull_land(stop, drop) else {
                continue;
            };
            if part[land.face] != part[f] && self.sees(p, at) {
                done.insert(part[f]);
                let hop = Hop {
                    from: f,
                    to: land.face,
                    leave: p,
                    land: land.at,
                };
                found.push((hop, d));
            }
        }
        found
    }

    /// The floor a pull to the target at `at` lands Link on: the nearest
    /// within [`PULL_LAND`] of his feet, a [`HAND`] under the target where
    /// the pull leaves him, and no more than [`PULL_UP`] over the target.
    /// With `drop`, else the floor he drops onto under it.
    pub fn pull_land(&self, at: [f32; 3], drop: bool) -> Option<Snap> {
        let feet = [at[0], at[1] - HAND, at[2]];
        let under = |p: [f32; 3]| p[1] <= at[1] && (p[0] - at[0]).hypot(p[2] - at[2]) <= PULL_LAND;
        (self.nearest(feet, PULL_LAND, |_, p| p[1] <= at[1] + PULL_UP)).or_else(|| {
            drop.then(|| self.nearest(at, PULL_DROP, |_, p| under(p)))
                .flatten()
        })
    }

    /// Whether Link on floor `p` sees `at` from his hand, past every
    /// solid wall: what a shot or a pull from there needs. The line's last
    /// [`PULL_SHORT`] is left out, as the target stands in its own wall,
    /// but not a floor it rises through there, nor ground under the floor
    /// it stands on: a chest seen from under its floor.
    pub fn sees(&self, p: [f32; 3], at: [f32; 3]) -> bool {
        let from = [p[0], p[1] + HAND, p[2]];
        let t = (1.0 - PULL_SHORT / dist(from, at).max(PULL_SHORT)).max(0.0);
        let end = std::array::from_fn(|i| from[i] + (at[i] - from[i]) * t);
        !self.solid.crosses(from, end)
            && !self.solid.rises_through_floor(end, at)
            && !self.in_ground(from, at)
    }

    /// Whether Link on floor `p` sees all the way to `at`, a point in open
    /// air, from his hand.
    pub fn sees_to(&self, p: [f32; 3], at: [f32; 3]) -> bool {
        !self.solid.crosses([p[0], p[1] + HAND, p[2]], at)
    }

    /// Whether the line from `from` to `at` runs in the ground within
    /// [`GROUND_NEAR`] of `at`: under navmesh floor no higher than `at`,
    /// and no more than [`GROUND_DEEP`] under it. The floor a target stands
    /// on may have no collision to cross (the Dodongo's Cavern's corridor
    /// behind its crack).
    fn in_ground(&self, from: [f32; 3], at: [f32; 3]) -> bool {
        let len = dist(from, at);
        let steps = (GROUND_NEAR.min(len) / GROUND_STEP).ceil() as usize;
        (1..=steps).any(|i| {
            let back = (i as f32 * GROUND_STEP).min(len) / len;
            let q: [f32; 3] = std::array::from_fn(|k| at[k] + (from[k] - at[k]) * back);
            (self.faces_over(q[0], q[2]))
                .filter_map(|f| self.mesh.height_on(f, q[0], q[2]))
                .any(|h| h <= at[1] && h > q[1] && h - q[1] <= GROUND_DEEP)
        })
    }

    /// Each gap in the navmesh with no collision under it, inside a piece whose mesh the dump lacks: floor the game data
    /// leaves out (an elastic body's, which the game builds as it runs),
    /// across which another face sits within
    /// [`BLIND_REACH`] on a walkable slope. Not a jump: nothing says
    /// there's a hole to jump.
    pub fn blind_gaps(&self) -> Vec<Hop> {
        if self.unread.is_empty() {
            return vec![];
        }
        let unknown = |p: [f32; 3]| {
            let (top, deep) = ([p[0], p[1] + LOOK, p[2]], [p[0], p[1] - BLIND_DEPTH, p[2]]);
            !self.solid.crosses(top, deep) && self.unread_at(p)
        };
        // Every point on the way out from the edge, over unknown floor with
        // no navmesh under it.
        let open = |mid: [f32; 3], land: [f32; 3]| {
            (across(mid, land).into_iter()).all(|p| unknown(p) && self.floor(p, LOOK).is_none())
        };
        let part = self.walk_parts();
        self.hops_out(|b| {
            let (face, mid) = (b.face, b.mid);
            // The nearest floor ahead of the edge, not straight out of it:
            // a doorway's edges run slantwise to the way through. The edge
            // itself may stand on known floor (a gate's frame).
            let ahead = |f: usize, q: [f32; 3]| {
                let (dx, dz) = (q[0] - mid[0], q[2] - mid[2]);
                let d = dx.hypot(dz);
                part[f] != part[face]
                    && dx * b.out[0] + dz * b.out[1] >= LOOK
                    && (q[1] - mid[1]).abs() <= d * BLIND_SLOPE
                    && open(mid, q)
            };
            let land = self.nearest(mid, BLIND_REACH, ahead)?;
            (!self.leap_walled(mid, land.at)).then_some(Hop {
                from: face,
                to: land.face,
                leave: mid,
                land: land.at,
            })
        })
    }

    /// Whether `p` stands inside a placed piece whose collision the dump
    /// lacks, where nothing says what floor there is.
    fn unread_at(&self, p: [f32; 3]) -> bool {
        (self.unread.iter())
            .any(|s| s.holds([p[0], p[2]]) && p[1] >= s.low - LOOK && p[1] <= s.high + LOOK)
    }

    /// Whether floor runs under the whole of a gap from `leave` to `land`,
    /// level with the line between them: floor the navmesh leaves out
    /// where a placed piece stood when it was baked (the seam under a
    /// door, a rock's footprint), which Link walks once the piece lets
    /// him. A pit, a chasm or a gorge has no collision under its middle.
    /// Inside a piece the dump has no collision for (Jabu-Jabu's flesh),
    /// nothing says there's a hole: it counts as floor.
    pub fn floored(&self, leave: [f32; 3], land: [f32; 3]) -> bool {
        (across(leave, land).into_iter()).all(|p| self.solid_under(p) || self.unread_at(p))
    }

    /// Whether floor carries Link over the whole of a gap from `leave` to
    /// `land`: under every spot of the line, floor level with one end or
    /// the other, which he walks, stepping up or down where the two
    /// heights meet. Wider than [`Self::floored`], which wants the floor
    /// level with the line: the ledge behind the Well's giant Skulltula
    /// rises 0.6 m over a gap of 0.75 m, and its foot lies 0.3 m under
    /// the line's middle. A slope from one height to the other is
    /// neither end's floor.
    pub fn stepped(&self, leave: [f32; 3], land: [f32; 3]) -> bool {
        let level = |p: [f32; 3]| {
            [leave[1], land[1]]
                .into_iter()
                .any(|y| self.solid_under([p[0], y, p[2]]))
        };
        (across(leave, land).into_iter()).all(|p| level(p) || self.unread_at(p))
    }

    /// Each edge off which Link falls further than a drop, into water deep
    /// enough to float in, which breaks the fall: it lands on the floor
    /// under the water.
    pub fn plunges(&self) -> Vec<Hop> {
        self.deep_falls(true)
    }

    /// Each edge off which Link falls further than a drop, onto floor or
    /// into water: a hard landing hurts him, but he lands.
    pub fn falls(&self) -> Vec<Hop> {
        self.deep_falls(false)
    }

    /// Each edge off which Link falls further than a drop, into water deep
    /// enough to float in alone when `wet`. Off a lens hole's rim he falls
    /// from the nearest spot on the hole whose drop is clear, since he
    /// stands nowhere on it: under the Bottom of the Well's hole by the
    /// Compass Chest, a ledge rings the shaft he falls down. With no floor
    /// at all under the edge, he's carried out as a run off it carries
    /// him for that fall ([`super::limits::Limits::leap`]), onto the first
    /// floor under his path: down a cliff too steep to stand on (Death
    /// Mountain Trail's heart piece ledge).
    fn deep_falls(&self, wet: bool) -> Vec<Hop> {
        let l = limits();
        let lowest = (self.centers.iter()).fold(f32::MAX, |low, c| low.min(c[1]));
        self.hops_out(|b| {
            let hole = |d: f32| lens::over(self.holes, b.at(d));
            let far = l.leap(b.mid[1] - lowest);
            let air = |d: f32| d <= far && self.nothing_under(b.mid, b.at(d - STEP));
            (0..)
                .map(|i| LOOK + i as f32 * STEP)
                .take_while(|&d| d == LOOK || hole(d) || air(d))
                // Floor level past the edge: he walks on, no fall.
                .take_while(|&d| self.floor(b.at(d), DROP_MIN).is_none())
                .find_map(|d| {
                    let hop = self.fall(b.face, b.mid, b.at(d), wet)?;
                    let carried = d > LOOK && !hole(d);
                    (!carried || d <= l.leap(b.mid[1] - hop.land[1])).then_some(hop)
                })
        })
    }

    /// Whether no floor stands under `past`, below Link's feet at `mid`.
    fn nothing_under(&self, mid: [f32; 3], past: [f32; 3]) -> bool {
        (self.faces_over(past[0], past[2]))
            .filter_map(|f| self.mesh.height_on(f, past[0], past[2]))
            .all(|h| h >= mid[1] - DROP_MIN)
    }

    /// The fall off `face` at `mid` that passes over `past`, onto the
    /// first floor under it, when that floor is further down than a drop.
    fn fall(&self, face: usize, mid: [f32; 3], past: [f32; 3], wet: bool) -> Option<Hop> {
        let under = (self.faces_over(past[0], past[2]))
            .filter_map(|f| Some((f, self.mesh.height_on(f, past[0], past[2])?)))
            .filter(|&(_, h)| h < mid[1] - DROP_MIN)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let (floor, h) = under.filter(|&(_, h)| h < mid[1] - limits().drop())?;
        let floats = (self.waters.iter()).any(|w| {
            (w.surface_at(past[0], past[2])).is_some_and(|s| s < mid[1] && s - h >= self.float)
        });
        let land = [past[0], h, past[2]];
        ((floats || !wet) && floor != face && !self.fall_walled(mid, land)).then_some(Hop {
            from: face,
            to: floor,
            leave: mid,
            land,
        })
    }

    /// Each face's walkable part: faces joined by shared edges alone.
    fn walk_parts(&self) -> Vec<usize> {
        let mut part = vec![usize::MAX; self.arcs.len()];
        for start in 0..part.len() {
            if part[start] != usize::MAX {
                continue;
            }
            let mut stack = vec![start];
            while let Some(f) = stack.pop() {
                if std::mem::replace(&mut part[f], start) != usize::MAX {
                    continue;
                }
                let next = (self.arcs[f].iter())
                    .filter(|a| {
                        matches!(a.cross, super::Cross::Edge(_)) && part[a.to] == usize::MAX
                    })
                    .map(|a| a.to);
                stack.extend(next);
            }
        }
        part
    }

    /// Every edge of the mesh's border with a length: off the faces on no
    /// floor (lava, a lens hole), an edge into one too.
    pub(in crate::nav) fn borders(&self) -> Vec<Border> {
        let mesh = self.mesh;
        let mut found = vec![];
        for face in (0..mesh.faces.len()).filter(|&f| !self.no_floor[f]) {
            let open = |e: &&ounce_formats::Edge| e.across.is_none_or(|to| self.no_floor[to]);
            for e in mesh.ring(face).iter().filter(open) {
                let (a, b) = (mesh.vertices[e.a], mesh.vertices[e.b]);
                let mid: [f32; 3] = std::array::from_fn(|i| (a[i] + b[i]) / 2.0);
                let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
                let len = dx.hypot(dz);
                if len < 1e-4 {
                    continue;
                }
                // Out of the face: the normal that points away from its center.
                let mut out = [dz / len, -dx / len];
                let c = self.centers[face];
                if out[0] * (mid[0] - c[0]) + out[1] * (mid[2] - c[2]) < 0.0 {
                    out = [-out[0], -out[1]];
                }
                found.push(Border { face, mid, out });
            }
        }
        found
    }
}

/// The points a gap from `leave` to `land` is tested at: past the edge's
/// lip and short of the landing, every [`STEP`] m, and the middle always,
/// however short the gap.
pub(super) fn across(leave: [f32; 3], land: [f32; 3]) -> Vec<[f32; 3]> {
    let len = (land[0] - leave[0]).hypot(land[2] - leave[2]);
    let at =
        |d: f32| -> [f32; 3] { std::array::from_fn(|i| leave[i] + (land[i] - leave[i]) * d / len) };
    let mut ds = vec![len / 2.0];
    ds.extend(
        (1..)
            .map(|k| k as f32 * STEP)
            .take_while(|d| *d < len - LOOK)
            .filter(|d| *d >= LOOK),
    );
    ds.into_iter().map(at).collect()
}

/// Where a pull from `hand` toward `at` stops Link: hanging from the spot
/// its tip hit, `far` along the line, [`PULL_STOP`] back from it across
/// the ground (but no further back than his hand).
fn pull_stop(hand: [f32; 3], at: [f32; 3], far: f32) -> [f32; 3] {
    let t = (far / dist(hand, at).max(f32::EPSILON)).min(1.0);
    let hit: [f32; 3] = std::array::from_fn(|i| hand[i] + (at[i] - hand[i]) * t);
    let flat = (hit[0] - hand[0]).hypot(hit[2] - hand[2]);
    let back = PULL_STOP.min(flat) / flat.max(f32::EPSILON);
    [
        hit[0] - (hit[0] - hand[0]) * back,
        hit[1],
        hit[2] - (hit[2] - hand[2]) * back,
    ]
}

#[cfg(test)]
mod tests {
    use super::super::step_up;
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::mesh::{Wall, Walls};
    use crate::nav::shape::Solid;

    /// A 1.5 m gap between two level floors is a gap, a 3 m one past the
    /// reach isn't.
    #[test]
    fn a_level_gap_within_reach_is_a_gap() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(3.5, 0.0, 5.5, 2.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        let gaps: Vec<(usize, usize)> = g.gaps(2.0).iter().map(|h| (h.from, h.to)).collect();
        assert!(gaps.contains(&(0, 1)) && gaps.contains(&(1, 0)), "{gaps:?}");
        let far = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(5.0, 0.0, 7.0, 2.0, 0.0)]);
        assert!(Graph::build(&far, &[], step_up()).gaps(2.0).is_empty());
    }

    /// A gap whose far side begins past the last spot looked at, and within
    /// the reach, is one only when the reach itself is looked at.
    #[test]
    fn a_gap_nearly_as_wide_as_the_reach_is_found_at_the_reach() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(4.66, 0.0, 6.0, 2.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        assert!(g.gaps(2.72).is_empty());
        let gaps: Vec<(usize, usize)> = g.gaps_to(2.72).iter().map(|h| (h.from, h.to)).collect();
        assert!(gaps.contains(&(0, 1)) && gaps.contains(&(1, 0)), "{gaps:?}");
    }

    /// Floor under the gap a step down doesn't end the jump: he flies over
    /// it to the ledge across (Death Mountain Trail's Boulder 4 ledge, the
    /// trail 2.5 m under the gap, an adult's step 2.52 m).
    #[test]
    fn a_level_gap_jumps_over_the_floor_a_step_under_it() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 10.0),
            quad(2.0, 0.0, 4.5, 2.0, 7.6),
            quad(4.5, 0.0, 7.0, 2.0, 10.0),
        ]);
        let g = Graph::build(&m, &[], 2.6);
        let gaps: Vec<(usize, usize)> = g.gaps(3.0).iter().map(|h| (h.from, h.to)).collect();
        assert!(gaps.contains(&(0, 2)), "{gaps:?}");
    }

    /// A gap seen only from a short edge facing it is jumped back too: a
    /// corridor's end 1.5 m from the side of a wide floor whose facing
    /// edge's middle looks past the corridor.
    #[test]
    fn a_level_gap_seen_from_one_side_goes_both_ways() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 1.0, 0.0),
            quad(3.5, -8.0, 5.5, 2.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let gaps: Vec<(usize, usize)> = g.gaps(2.0).iter().map(|h| (h.from, h.to)).collect();
        assert!(gaps.contains(&(0, 1)) && gaps.contains(&(1, 0)), "{gaps:?}");
        assert_eq!(
            g.gaps_out(2.0, false)
                .iter()
                .filter(|h| h.from == 1)
                .count(),
            0
        );
    }

    /// A wall's face standing in the yz plane at `x`, `h` m tall.
    fn face_at(x: f32, h: f32) -> Wall {
        let (p, q, r, t) = ([x, -1.0, -1.0], [x, h, -1.0], [x, h, 3.0], [x, -1.0, 3.0]);
        Wall::new("FakeWall", vec![[p, q, r], [p, r, t]])
    }

    /// A wall of one face at `x`, `h` m tall.
    fn wall_at(x: f32, h: f32) -> Walls {
        Walls::solid_only(vec![face_at(x, h)])
    }

    /// A solid wall across a level gap cuts it; one lower than a body's
    /// height, a lip, doesn't.
    #[test]
    fn a_solid_wall_cuts_a_level_gap_and_a_lip_does_not() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(3.5, 0.0, 5.5, 2.0, 0.0)]);
        let (wall, lip) = (wall_at(2.75, 3.0), wall_at(2.75, 0.6));
        let g = Graph::build(&m, &[], step_up()).with_walls(&wall);
        assert!(g.gaps(2.0).is_empty());
        let g = Graph::build(&m, &[], step_up()).with_walls(&lip);
        assert!(!g.gaps(2.0).is_empty());
    }

    /// A floor from `x0` to `x1` at height `y`, 4 m deep.
    fn slab(x0: f32, x1: f32, y: f32) -> Wall {
        let (p, q, r, t) = ([x0, y, -1.0], [x1, y, -1.0], [x1, y, 3.0], [x0, y, 3.0]);
        Wall::new("FakeFloor", vec![[p, q, r], [p, r, t]])
    }

    /// Floor with no mesh face rising a step or more into a level gap is
    /// floor the mesh refused Link (snow under the Ice Cavern's low ice,
    /// 2026-12-09), not open air to float over. One rising less isn't.
    #[test]
    fn refused_floor_rising_into_a_level_gap_cuts_it() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(4.0, 0.0, 6.0, 2.0, 0.0)]);
        let open = |rise: f32| {
            // Wound to face up, the side Link stands on.
            let [p, q, r, t] = [
                [2.6, rise, -1.0],
                [2.6, rise, 3.0],
                [3.4, rise, 3.0],
                [3.4, rise, -1.0],
            ];
            let floor = Wall::new("FakeSnow", vec![[p, q, r], [p, r, t]]);
            let walls = Walls::solid_only(vec![floor]);
            let g = Graph::build(&m, &[], step_up()).with_walls(&walls);
            let hops = g.gaps(2.5);
            assert_eq!(hops.len(), 2);
            hops.iter().filter(|h| !g.risen(h.leave, h.land)).count()
        };
        assert_eq!(open(0.7), 0);
        assert_eq!(open(0.3), 2);
    }

    /// A gap over collision floor level with it is floor the navmesh
    /// left out (the seam under a door); over floor far below, or none, or
    /// floor that stops short of the far edge, it's a pit to jump. Inside
    /// a piece with no mesh, nothing says it's a pit.
    #[test]
    fn a_gap_over_level_collision_floor_is_floored() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(3.5, 0.0, 5.5, 2.0, 0.0)]);
        let floored = |solid: Vec<Wall>, unread: Vec<Solid>| {
            let walls = Walls {
                solid: solid.into(),
                unread,
                ..Walls::default()
            };
            let g = Graph::build(&m, &[], step_up()).with_walls(&walls);
            let hop = g.gaps(2.0)[0];
            g.floored(hop.leave, hop.land)
        };
        assert!(floored(vec![slab(-1.0, 7.0, 0.0)], vec![]));
        assert!(!floored(vec![slab(-1.0, 7.0, -3.0)], vec![]));
        assert!(!floored(vec![], vec![]));
        assert!(!floored(vec![slab(-1.0, 2.5, 0.0)], vec![]));
        let piece = Solid {
            name: "Land_FakeFlesh".into(),
            hash: Some(9),
            ring: vec![[-1.0, -1.0], [7.0, -1.0], [7.0, 3.0], [-1.0, 3.0]],
            low: -1.0,
            high: 4.0,
        };
        assert!(floored(vec![], vec![piece]));
    }

    /// A gap up onto a ledge is stepped where floor runs to the ledge's
    /// foot, at the lower end's height, and on from its top: he walks to
    /// it and up. Over a pit, or up a slope between the two heights, it
    /// isn't, and floor level with the line was never there to find.
    #[test]
    fn a_gap_up_a_ledge_with_floor_to_its_foot_is_stepped() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(3.5, 0.0, 5.5, 2.0, 0.9)]);
        let hop = |solid: Vec<Wall>| {
            let walls = Walls {
                solid: solid.into(),
                ..Walls::default()
            };
            let g = Graph::build(&m, &[], step_up()).with_walls(&walls);
            let hop = g.gaps(2.0)[0];
            (
                g.stepped(hop.leave, hop.land),
                g.floored(hop.leave, hop.land),
            )
        };
        let ledge = vec![slab(-1.0, 3.2, 0.0), slab(3.0, 7.0, 0.9)];
        assert_eq!(hop(ledge), (true, false));
        assert_eq!(hop(vec![slab(3.0, 7.0, 0.9)]), (false, false));
        let [p, q, r, t] = [
            [2.0, 0.0, -1.0],
            [3.5, 0.9, -1.0],
            [3.5, 0.9, 3.0],
            [2.0, 0.0, 3.0],
        ];
        let slope = Wall::new("FakeSlope", vec![[p, q, r], [p, r, t]]);
        let sloped = vec![slab(-1.0, 2.0, 0.0), slope, slab(3.5, 7.0, 0.9)];
        assert_eq!(hop(sloped), (false, true));
    }

    /// A 3.5 m gap rising 0.8 m inside a piece with no mesh, and no
    /// collision anywhere under it, is unknown floor. The same gap over a
    /// collision floor deep below is a chasm; one outside every unread
    /// piece is a hole the data shows; one past the reach is neither.
    #[test]
    fn a_gap_inside_an_unread_piece_is_unknown_floor() {
        let piece = Solid {
            name: "Land_FakeFlesh".into(),
            hash: Some(9),
            ring: vec![[-1.0, -1.0], [10.0, -1.0], [10.0, 3.0], [-1.0, 3.0]],
            low: -1.0,
            high: 4.0,
        };
        let blind = |far: f32, rise: f32, solid: Vec<Wall>, unread: Vec<Solid>| {
            let m = mesh(&[
                quad(0.0, 0.0, 2.0, 2.0, 0.0),
                quad(far, 0.0, far + 2.0, 2.0, rise),
            ]);
            let walls = Walls {
                solid: solid.into(),
                unread,
                ..Walls::default()
            };
            let g = Graph::build(&m, &[], step_up()).with_walls(&walls);
            let found: Vec<(usize, usize)> =
                g.blind_gaps().iter().map(|h| (h.from, h.to)).collect();
            found
        };
        let found = blind(5.5, 0.8, vec![], vec![piece.clone()]);
        assert!(
            found.contains(&(0, 1)) && found.contains(&(1, 0)),
            "{found:?}"
        );
        assert!(blind(5.5, 0.8, vec![slab(-1.0, 9.0, -2.0)], vec![piece.clone()]).is_empty());
        assert!(blind(5.5, 0.8, vec![], vec![]).is_empty());
        assert!(blind(8.0, 0.8, vec![], vec![piece.clone()]).is_empty());
        // A gap shorter than two looks still has its middle read: known
        // floor there, or no unread piece over it, and it's no blind gap.
        let elsewhere = Solid {
            ring: vec![[20.0, 20.0], [30.0, 20.0], [30.0, 30.0], [20.0, 30.0]],
            ..piece.clone()
        };
        assert!(!blind(2.6, 0.0, vec![], vec![piece]).is_empty());
        assert!(blind(2.6, 0.0, vec![], vec![elsewhere]).is_empty());
        assert!(blind(2.6, 0.0, vec![], vec![]).is_empty());
    }

    /// A ledge 2 m over a floor 1.5 m out is a leap; the same floor with no
    /// collision under either end (terrain) or past a leap's reach isn't.
    #[test]
    fn a_leap_lands_on_collision_floor_within_its_reach() {
        let floors = |far: f32| {
            Walls::solid_only(vec![slab(-1.0, 2.2, 2.0), slab(far - 0.2, far + 2.2, 0.0)])
        };
        let leaps = |far: f32, walls: Option<Walls>| {
            let m = mesh(&[
                quad(0.0, 0.0, 2.0, 2.0, 2.0),
                quad(far, 0.0, far + 2.0, 2.0, 0.0),
            ]);
            let g = Graph::build(&m, &[], step_up());
            let g = match &walls {
                Some(w) => g.with_walls(w),
                None => g,
            };
            g.leaps().iter().map(|h| (h.from, h.to)).collect::<Vec<_>>()
        };
        assert_eq!(leaps(3.5, Some(floors(3.5))), [(0, 1)]);
        assert!(leaps(3.5, None).is_empty());
        assert!(leaps(8.0, Some(floors(8.0))).is_empty());
    }

    /// A target 8 m across a pit pulls Link from the near floor to the
    /// far one; a solid wall between or a shorter reach stops it.
    #[test]
    fn a_hookshot_pulls_across_a_pit_to_the_floor_at_its_target() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(8.0, 0.0, 10.0, 2.0, 0.0),
        ]);
        let target = [10.3, 1.5, 1.0];
        let pulls = |walls: &Walls, reach: f32| {
            let g = Graph::build(&m, &[], step_up()).with_walls(walls);
            g.pulls(target, reach, false)
                .iter()
                .map(|(h, _)| (h.from, h.to))
                .collect::<Vec<_>>()
        };
        assert_eq!(pulls(&Walls::solid_only(vec![]), 10.0), [(0, 1)]);
        assert!(pulls(&wall_at(5.0, 3.0), 10.0).is_empty());
        assert!(pulls(&Walls::solid_only(vec![]), 5.0).is_empty());
    }

    /// A pull stops Link short of the face its tip hits, on his own side:
    /// a chest on a ledge, its back hanging over the floor he fires from,
    /// leaves him there (Goron City's maze chest seen from the strip
    /// behind it). Aimed at its middle alone, it would pull him up.
    #[test]
    fn a_pull_stops_link_on_his_side_of_the_face_it_hits() {
        let m = mesh(&[
            quad(0.0, 0.0, 5.9, 2.0, 0.0),
            quad(6.6, 0.0, 10.0, 2.0, 1.5),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let chest = [6.9, 2.0, 1.0];
        let body = |hand: [f32; 3]| (dist(hand, chest) - 1.0).max(0.0);
        let pulls = |far: &dyn Fn([f32; 3]) -> f32| {
            (g.pulls_to(chest, 10.0, false, 1.0, far).iter())
                .map(|(h, _)| (h.from, h.to))
                .collect::<Vec<_>>()
        };
        assert!(pulls(&body).is_empty());
        assert_eq!(pulls(&|hand| dist(hand, chest)), [(0, 1)]);
    }

    /// A target on a floor only the navmesh holds isn't seen from under
    /// that floor, but is from its height, and one hung under a ceiling is
    /// seen from below.
    #[test]
    fn a_target_is_not_seen_from_under_the_floor_it_stands_on() {
        let m = mesh(&[quad(5.0, 0.0, 10.0, 2.0, 3.0)]);
        let g = Graph::build(&m, &[], step_up());
        let on_floor = [7.0, 3.2, 1.0];
        assert!(!g.sees([3.0, 0.0, 1.0], on_floor), "from under it");
        assert!(g.sees([3.0, 3.0, 1.0], on_floor), "from its height");
        assert!(g.sees([3.0, 0.0, 1.0], [7.0, 2.0, 1.0]), "under a ceiling");
    }

    /// A pull leaves Link's feet a hand under the target: a dungeon's
    /// target 3.6 m over a stand lands him on it, one 4.4 m over doesn't.
    #[test]
    fn a_pull_lands_link_where_his_feet_end_under_the_target() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(8.0, 0.0, 10.0, 2.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let lands = |y: f32| g.pull_land([9.0, y, 1.0], false).is_some();
        assert!(lands(3.6));
        assert!(!lands(4.4));
    }

    /// The Sacred Forest Meadow's temple target hangs 4.3 m over the
    /// ledge it pulls Link to: he lets go and drops onto it.
    #[test]
    fn a_hookshot_target_high_over_its_ledge_drops_link_onto_it() {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(8.0, 0.0, 10.0, 2.0, 5.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let pulls = |target| {
            (g.pulls(target, 15.0, true).iter())
                .map(|(h, _)| (h.from, h.to))
                .collect::<Vec<_>>()
        };
        assert_eq!(pulls([9.0, 9.4, 1.0]), [(0, 1)]);
        assert!(pulls([9.0, 15.0, 1.0]).is_empty(), "too high to drop");
        assert!(
            g.pulls([9.0, 9.4, 1.0], 15.0, false).is_empty(),
            "a dungeon's"
        );
    }

    /// A ledge under a lens hole's rim (the Bottom of the Well's funnel by
    /// the Compass Chest) stops a fall straight down: Link falls from
    /// further onto the hole, where the drop is clear.
    #[test]
    fn a_fall_off_a_lens_holes_rim_crosses_it_to_a_clear_drop() {
        use crate::nav::water::{Water, tests::placed};
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 10.0),
            quad(2.0, 0.0, 6.0, 2.0, 10.0),
            quad(0.0, 0.0, 8.0, 2.0, 0.0),
        ]);
        let plate = ([-2.0, -0.1, -1.0], [2.0, 0.0, 1.0]);
        let hole = [Water::of(&placed([4.0, 10.0, 1.0], 0.0, [1.0; 3]), plate)];
        let ledge = Walls::solid_only(vec![slab(2.0, 3.5, 7.0)]);
        let mut g = Graph::build_without_floor(&m, &[], step_up(), &hole).with_walls(&ledge);
        let lands = |g: &Graph| -> Vec<f32> {
            (g.falls().iter())
                .filter(|h| (h.from, h.to) == (0, 2))
                .map(|h| h.land[0])
                .collect()
        };
        assert!(lands(&g).is_empty(), "straight down onto the ledge");
        g.holes = &hole;
        let past = lands(&g);
        assert!(
            !past.is_empty() && past.iter().all(|&x| x > 3.5),
            "{past:?}"
        );
    }

    /// A fall leaves past the real ledge, which the mesh stops short of,
    /// and meets whatever floor lies under it on the way down.
    #[test]
    fn a_fall_clears_the_ledge_and_hits_a_floor_on_the_way_down() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 5.0)]);
        let (from, to) = ([2.0, 5.0, 1.0], [2.5, 0.0, 1.0]);
        let ledge = Walls::solid_only(vec![slab(-1.0, 2.4, 5.0)]);
        let g = Graph::build(&m, &[], step_up()).with_walls(&ledge);
        assert!(!g.leap_walled(from, to));
        let under = Walls::solid_only(vec![slab(-1.0, 2.4, 5.0), slab(-1.0, 4.0, 2.0)]);
        let g = Graph::build(&m, &[], step_up()).with_walls(&under);
        assert!(g.leap_walled(from, to));
    }

    /// A climb tops out onto the floor at its top. A wall between its
    /// foot's side and that floor stops it, either way. One the floor's
    /// edge stands at the foot of doesn't.
    #[test]
    fn a_wall_over_a_climbs_top_stops_it() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(3.0, 0.0, 5.0, 2.0, 3.0)]);
        let (foot, top) = ([2.0, 0.0, 1.0], [4.0, 3.0, 1.0]);
        let (between, behind) = (wall_at(3.0, 6.0), wall_at(4.0, 6.0));
        let g = Graph::build(&m, &[], step_up());
        assert!(!g.climb_walled(foot, top));
        let g = Graph::build(&m, &[], step_up()).with_walls(&between);
        assert!(g.climb_walled(foot, top) && g.climb_walled(top, foot));
        let g = Graph::build(&m, &[], step_up()).with_walls(&behind);
        assert!(!g.climb_walled(foot, top));
    }

    /// Two floors with a wall between them, each running a little into
    /// it: the line from one edge to the other lies inside the wall and
    /// crosses neither of its faces, and is still no jump. A gap with no
    /// wall in it is.
    #[test]
    fn a_jump_between_two_edges_inside_one_wall_is_walled() {
        let m = mesh(&[quad(0.0, 0.0, 2.1, 2.0, 0.0), quad(2.9, 0.0, 5.0, 2.0, 0.0)]);
        let (from, to) = ([2.1, 0.0, 1.0], [2.9, 0.0, 1.0]);
        let g = Graph::build(&m, &[], step_up());
        assert!(!g.jump_walled(from, to));
        let faces = Walls::solid_only(vec![face_at(2.0, 6.0), face_at(3.0, 6.0)]);
        let g = Graph::build(&m, &[], step_up()).with_walls(&faces);
        assert!(!g.leap_walled(from, to), "the line alone misses both faces");
        assert!(g.jump_walled(from, to) && g.jump_walled(to, from));
        // A ledge 0.2 m deep at a wall's foot is nowhere he lands, and
        // one deeper than he is wide is.
        let (near, far) = (wall_at(3.1, 6.0), wall_at(3.3, 6.0));
        let g = Graph::build(&m, &[], step_up()).with_walls(&near);
        assert!(g.jump_walled(from, to) && g.jump_walled(to, from));
        let g = Graph::build(&m, &[], step_up()).with_walls(&far);
        assert!(!g.jump_walled(from, to) && !g.jump_walled(to, from));
    }

    /// With no floor under the edge, a fall carries Link out onto the
    /// first floor under his path, as far as a run off the edge carries
    /// him for that fall: 2 m out and 12 m down, not 7 m out.
    #[test]
    fn a_fall_with_no_floor_under_the_edge_carries_out_to_the_first_floor() {
        let lands = |x0: f32| {
            let m = mesh(&[
                quad(0.0, 0.0, 2.0, 2.0, 12.0),
                quad(x0, 0.0, x0 + 4.0, 2.0, 0.0),
            ]);
            let g = Graph::build(&m, &[], step_up());
            (g.falls().iter())
                .filter(|h| (h.from, h.to) == (0, 1))
                .map(|h| h.land[0])
                .collect::<Vec<_>>()
        };
        let near = lands(4.0);
        assert!(
            !near.is_empty() && near.iter().all(|&x| x >= 4.0),
            "{near:?}"
        );
        assert!(lands(9.0).is_empty(), "past the carry");
    }
}

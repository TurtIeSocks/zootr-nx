//! The faces of a map's navmesh as a graph. Faces that share an edge are
//! linked both ways. A door, a climb, a drop and a step up add links the
//! mesh alone doesn't have, and a route keeps each as a waypoint. `hops` finds
//! the jumps and falls, and `walls` the walls that stop them.

use std::fmt;

use ounce_formats::{Footing, NavMesh, closest};
use serde::Serialize;

use super::Level;
use super::climb::Climb;
use super::crawl::Crawl;
use super::floors::Grid;
use super::kinds;
use super::lava::on_lava;
use super::limits::limits;
use super::mesh::WallSet;
use super::shape::Solid;
use super::water::{Shore, Water};
// The distance between two positions, which lives with their reader.
pub use crate::checks::dist;
use crate::warp::{self, Placement, Side};

mod hops;
pub use hops::HAND;
mod walls;

/// The highest ledge Link gets onto from below, in m, from
/// `player/limits.toml`.
pub fn step_up() -> f32 {
    limits().step_up()
}
/// A drop is a border with mesh past it at least `DROP_MIN` below, and at
/// most the drop limit in `player/limits.toml`.
pub(crate) const DROP_MIN: f32 = 0.5;
/// A step up starts at this height.
pub(super) const STEP_MIN: f32 = 0.5;
/// How far past a border to look for the mesh across it.
pub(crate) const LOOK: f32 = 0.5;
/// How far apart the spots a jump's landing is looked for past a border
/// are.
const STEP: f32 = LOOK / 2.0;
/// How far on each side of a door the nearest face may be.
const DOOR_REACH: f32 = 2.5;
/// How far above or below a doorway the floor either side of it lies at
/// most, in m.
const DOOR_RISE: f32 = 1.0;
/// How far from a climb's foot or top the floor there may be. The mesh
/// keeps off the wall a climb stands on, and a vine can hang down past the
/// ledge it starts from (Kokiri Forest's, 2.9 m).
pub const CLIMB_REACH: f32 = 3.5;
/// How far from a crawl's anchor the floor at its end may be, in m: the
/// navmesh stops short of the hole.
const CRAWL_REACH: f32 = 2.0;
/// How far off the mesh a start or goal snaps to the nearest face.
const SNAP: f32 = 1.5;
/// How far from a point's height the floor under it may be.
pub(super) const FLOOR: f32 = 3.0;
/// The size of the cells faces are looked up by.
const CELL: f32 = 4.0;
/// The heights above the floor a path is tested against walls at: a
/// child Link's waist and head, which an adult's body spans too.
pub(super) const BODY: [f32; 2] = [0.5, 1.0];
/// Link's body radius, which clears the ledge before he falls.
pub const RADIUS: f32 = 0.3;
/// Whether a path over the floor through `path` meets a wall at any of
/// `heights`, by `hits` from one end of a leg to the other.
pub(super) fn body_hits(
    path: &[[f32; 3]],
    heights: &[f32],
    hits: impl Fn([f32; 3], [f32; 3]) -> bool,
) -> bool {
    heights.iter().any(|&h| {
        let up = |p: [f32; 3]| [p[0], p[1] + h, p[2]];
        (path.windows(2)).any(|leg| hits(up(leg[0]), up(leg[1])))
    })
}

/// The lines [`body_hits`] tests: each leg of `path`, at each of `heights`
/// over the floor.
pub(super) fn body_lines(path: &[[f32; 3]], heights: &[f32]) -> Vec<[[f32; 3]; 2]> {
    let mut lines = Vec::with_capacity(heights.len() * path.len().saturating_sub(1));
    for &h in heights {
        for leg in path.windows(2) {
            lines.push([leg[0], leg[1]].map(|p| [p[0], p[1] + h, p[2]]));
        }
    }
    lines
}

/// A jump or fall between faces the mesh doesn't link: off face `from` at
/// `leave` on its border, onto face `to` at `land`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hop {
    pub from: usize,
    pub to: usize,
    pub leave: [f32; 3],
    pub land: [f32; 3],
}

/// How a waypoint is reached from the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    Walk,
    /// Through the door placed with this hash.
    Door(Option<u64>),
    Drop,
    Step,
    /// Up or down the ladder or climb wall placed with this hash.
    Climb(Option<u64>),
    /// Through the crawl hole whose first anchor has this hash: a child
    /// only.
    Crawl(Option<u64>),
    /// Across the water placed with this hash.
    Swim(Option<u64>),
}

impl Via {
    /// Whether it goes up or down a climb.
    pub fn is_climb(&self) -> bool {
        matches!(self, Via::Climb(_))
    }
}

impl fmt::Display for Via {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Via::Walk => write!(f, "walk"),
            Via::Door(Some(hash)) => write!(f, "door {hash}"),
            Via::Door(None) => write!(f, "door"),
            Via::Drop => write!(f, "drop"),
            Via::Step => write!(f, "step"),
            Via::Climb(Some(hash)) => write!(f, "climb {hash}"),
            Via::Climb(None) => write!(f, "climb"),
            Via::Crawl(Some(hash)) => write!(f, "crawl {hash}"),
            Via::Crawl(None) => write!(f, "crawl"),
            Via::Swim(Some(hash)) => write!(f, "swim {hash}"),
            Via::Swim(None) => write!(f, "swim"),
        }
    }
}

/// What a route crosses to get from one face to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cross {
    /// The edge two faces share, its ends as seen from the first face.
    Edge([[f32; 3]; 2]),
    /// A link: leave the first face at `from`, arrive on the second at `to`.
    Link {
        via: Via,
        from: [f32; 3],
        to: [f32; 3],
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub to: usize,
    pub cost: f32,
    pub cross: Cross,
}

/// An edge of the mesh's border: where a wall, a drop or a shore begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Border {
    pub face: usize,
    /// The middle of the edge.
    pub mid: [f32; 3],
    /// Flat and of length 1, out of the face.
    pub out: [f32; 2],
}

impl Border {
    /// The spot `d` m out from the edge's middle, at its height.
    pub fn at(&self, d: f32) -> [f32; 3] {
        let (mid, out) = (self.mid, self.out);
        [mid[0] + out[0] * d, mid[1], mid[2] + out[1] * d]
    }
}

/// Why a climb has no link: the end the mesh has no floor at, or no rise
/// between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoClimb {
    Foot,
    Top,
    NoRise,
}

said!(NoClimb {
    Foot => "no floor at its foot",
    Top => "no floor at its top",
    NoRise => "its top is no higher than its foot",
});

/// A spot on a face: where a point off the mesh was put.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub face: usize,
    pub at: [f32; 3],
}

pub struct Graph<'a> {
    pub mesh: &'a NavMesh,
    /// The placed solids the mesh doesn't know, which a route goes round.
    pub solids: &'a [Solid],
    /// The invisible walls the mesh runs through, which Link stops at.
    pub walls: &'a WallSet,
    /// The walls and floors Link sees, which a jump or a fall hits.
    pub solid: &'a WallSet,
    /// Where placed pieces stand whose collision the dump lacks.
    pub unread: &'a [Solid],
    /// The level's lens holes, which a fall off one's rim crosses.
    pub holes: &'a [Water],
    /// The level's fake walls ([`super::lens::Fakes`]).
    pub fakes: &'a [Water],
    pub centers: Vec<[f32; 3]>,
    pub arcs: Vec<Vec<Arc>>,
    /// The waters a route swims, and the shore points it swims between.
    pub waters: Vec<Water>,
    pub shores: Vec<Shore>,
    /// How deep water is before Link floats in it, at his age.
    pub float: f32,
    /// Of its faces, which stand on lava or a lens hole
    /// ([`super::lava::on_lava`]): no floor, in no arc and off the cells,
    /// their edges the mesh's border.
    pub no_floor: Vec<bool>,
    /// The highest ledge it steps up, or jumps a gap onto, in m.
    step_up: f32,
    /// The faces, by the cells their corners' bounds touch.
    cells: Grid,
    /// Each face's [`NavMesh::span`].
    spans: Vec<[[f32; 2]; 2]>,
}

/// What a graph worked out from a level's mesh, which borrows nothing of it:
/// its face centers, links, swim sheets and lookup grid. [`Level::graph`]
/// keeps one with the level, so the next graph of that level copies these
/// instead of working them out again.
#[derive(Clone)]
pub(in crate::nav) struct Work {
    centers: Vec<[f32; 3]>,
    arcs: Vec<Vec<Arc>>,
    waters: Vec<Water>,
    shores: Vec<Shore>,
    float: f32,
    no_floor: Vec<bool>,
    step_up: f32,
    cells: Grid,
    spans: Vec<[[f32; 2]; 2]>,
}

impl<'a> Graph<'a> {
    /// The graph of `mesh`, with a door link for each door in `placed` and
    /// a step up link for each ledge up to `step_up` high.
    pub fn build(mesh: &'a NavMesh, placed: &[Placement], step_up: f32) -> Self {
        Self::build_without_floor(mesh, placed, step_up, &[])
    }

    /// [`Graph::build`], each face standing on one of `gone` left out: the
    /// level's lava and its lens holes, floor that isn't there to stand on.
    pub fn build_without_floor(
        mesh: &'a NavMesh,
        placed: &[Placement],
        step_up: f32,
        gone: &[Water],
    ) -> Self {
        let centers: Vec<[f32; 3]> = (0..mesh.faces.len())
            .map(|f| {
                let ring = mesh.ring(f);
                let sum = ring.iter().fold([0.0; 3], |s, e| {
                    let v = mesh.vertices[e.a];
                    [s[0] + v[0], s[1] + v[1], s[2] + v[2]]
                });
                sum.map(|c| c / ring.len().max(1) as f32)
            })
            .collect();
        let no_floor: Vec<bool> = (centers.iter()).map(|&c| on_lava(gone, c)).collect();
        // A face on no floor has no corners in the grid, so no cell holds it.
        let corners = (0..mesh.faces.len()).map(|f| {
            let ring = if no_floor[f] { &[][..] } else { mesh.ring(f) };
            ring.iter().map(|e| &mesh.vertices[e.a])
        });
        let mut graph = Self {
            mesh,
            solids: &[],
            walls: WallSet::none(),
            solid: WallSet::none(),
            unread: &[],
            holes: &[],
            fakes: &[],
            arcs: vec![vec![]; centers.len()],
            waters: vec![],
            shores: vec![],
            float: super::water::float(false),
            step_up,
            cells: Grid::of(CELL, corners),
            spans: (0..mesh.faces.len()).map(|f| mesh.span(f)).collect(),
            no_floor,
            centers,
        };
        graph.edge_arcs();
        graph.border_arcs();
        graph.door_arcs(placed.iter().filter(|p| kinds::is_door(&p.name)), false);
        graph
    }

    /// The graph with a door link through each of `doors` besides the
    /// placements named doors: the ones Link pushes through. One whose
    /// front and back find the same face faces along its wall, and is
    /// crossed the other way: the Fire Temple's lone lock, on the upper
    /// Flare Dancer's door, is turned 45° and reads so.
    pub fn with_doors(mut self, doors: &[Placement]) -> Self {
        self.door_arcs(doors.iter(), true);
        self
    }

    /// The graph with the link through each of `doors` in place of the one
    /// it has: posed by the middle of their doorways, so each side's floor
    /// is the one under a spot `off` m from it, or the nearest to it.
    pub fn with_doorways(mut self, doors: &[Placement], off: f32) -> Self {
        let posed = |h: u64| doors.iter().any(|p| p.hash == Some(h));
        for out in &mut self.arcs {
            out.retain(
                |arc| !matches!(arc.cross, Cross::Link { via: Via::Door(Some(h)), .. } if posed(h)),
            );
        }
        for door in doors {
            let [x, y, z] = door.pose.at;
            let side = |side| {
                let [sx, _, sz] = warp::landing_at(&door.pose, side, 1.0);
                let ahead = |q: [f32; 3]| (q[0] - x) * (sx - x) + (q[2] - z) * (sz - z);
                let spot = [x + (sx - x) * off, y, z + (sz - z) * off];
                let under = self.floor(spot, DOOR_RISE).map(|g| Snap {
                    face: g.face,
                    at: [spot[0], g.height, spot[2]],
                });
                under.or_else(|| self.nearest(spot, DOOR_REACH, |_, q| ahead(q) > 0.0))
            };
            if let (Some(front), Some(back)) = (side(Side::Front), side(Side::Back))
                && front.face != back.face
            {
                let via = Via::Door(door.hash);
                self.link(front.face, back.face, via, front.at, back.at);
                self.link(back.face, front.face, via, back.at, front.at);
            }
        }
        self
    }

    /// The graph with a link both ways up each of `climbs` whose foot and
    /// top [`Graph::climb_ends`] finds. With collision floor from face
    /// `floors` on, a foot on it also has the navmesh's floor beside it.
    pub fn with_climbs(mut self, climbs: &[Climb], floors: Option<usize>) -> Self {
        for c in climbs {
            let Ok((foot, top)) = self.climb_ends(c) else {
                continue;
            };
            let ledge = floors.and_then(|first| self.navmesh_foot(c, foot.face, top, first));
            for low in std::iter::once(foot).chain(ledge) {
                self.link(low.face, top.face, Via::Climb(c.hash), low.at, top.at);
                self.link(top.face, low.face, Via::Climb(c.hash), top.at, low.at);
            }
        }
        self.climbs_into_water();
        self
    }

    /// The graph with a link both ways through each of `crawls` with floor
    /// at both ends, within [`CRAWL_REACH`] of its anchor and level with it.
    pub fn with_crawls(mut self, crawls: &[Crawl]) -> Self {
        for c in crawls {
            let end =
                |p: [f32; 3]| self.nearest(p, CRAWL_REACH, |_, q| (q[1] - p[1]).abs() < STEP_MIN);
            if let (Some(a), Some(b)) = (end(c.ends[0]), end(c.ends[1])) {
                self.link(a.face, b.face, Via::Crawl(c.hash), a.at, b.at);
                self.link(b.face, a.face, Via::Crawl(c.hash), b.at, a.at);
            }
        }
        self
    }

    /// The floor at the foot of `c` and at its top, or why there's no
    /// climb: the mesh nearest each, within [`CLIMB_REACH`], below its
    /// middle for the foot and above it for the top.
    pub fn climb_ends(&self, c: &Climb) -> Result<(Snap, Snap), NoClimb> {
        let middle = (c.foot[1] + c.top[1]) / 2.0;
        // Floor under the sheet Link swims on is the pool's bed, not where he
        // grabs on, unless the mesh has no sheet there.
        let low = |q: [f32; 3]| q[1] <= middle;
        let foot = (self.nearest(c.foot, CLIMB_REACH, |_, q| low(q) && !self.sunk(q)))
            .or_else(|| self.nearest(c.foot, CLIMB_REACH, |_, q| low(q)))
            .ok_or(NoClimb::Foot)?;
        let top = (self.nearest(c.top, CLIMB_REACH, |_, q| q[1] >= middle)).ok_or(NoClimb::Top)?;
        if top.face == foot.face || top.at[1] - foot.at[1] < STEP_MIN {
            return Err(NoClimb::NoRise);
        }
        Ok((foot, top))
    }

    /// The navmesh floor a climb starts from when its foot lands on
    /// collision floor (face `first` on): the nearest under its middle,
    /// within [`CLIMB_REACH`], that rises to its `top`. Kokiri Forest's
    /// vine hangs past the path Link grabs it from, down to a scrap of
    /// floor under the path that only the vine reaches.
    fn navmesh_foot(&self, c: &Climb, foot: usize, top: Snap, first: usize) -> Option<Snap> {
        if foot < first {
            return None;
        }
        let middle = (c.foot[1] + c.top[1]) / 2.0;
        let at = [c.foot[0], middle, c.foot[2]];
        let low = |q: [f32; 3]| q[1] <= middle && !self.sunk(q);
        let navmesh = self.nearest(at, CLIMB_REACH, |f, q| f < first && low(q))?;
        let rises = top.at[1] - navmesh.at[1] >= STEP_MIN;
        (navmesh.face != top.face && rises).then_some(navmesh)
    }

    /// The graph with `solids` for its routes to go round.
    pub fn with_solids(self, solids: &'a [Solid]) -> Self {
        Self { solids, ..self }
    }

    /// What it worked out, moved out of it, for keeping with the level it
    /// was built from.
    pub(in crate::nav) fn work(self) -> Work {
        let Self {
            centers,
            arcs,
            waters,
            shores,
            float,
            no_floor,
            step_up,
            cells,
            spans,
            ..
        } = self;
        Work {
            centers,
            arcs,
            waters,
            shores,
            float,
            no_floor,
            step_up,
            cells,
            spans,
        }
    }

    /// A graph of `level` from `work`: the same faces, links, swim sheets
    /// and grid, copied from what was worked out once instead of worked out
    /// again. `work` must be [`Graph::work`] of this very level, since a
    /// level keeps its own and its faces are numbered by its own mesh.
    pub(in crate::nav) fn of(level: &'a Level, work: &Work) -> Self {
        Self {
            mesh: &level.mesh,
            solids: &level.solids,
            walls: &level.walls.air,
            solid: &level.walls.solid,
            unread: &level.walls.unread,
            holes: &level.holes,
            fakes: &level.fake_walls,
            centers: work.centers.clone(),
            arcs: work.arcs.clone(),
            waters: work.waters.clone(),
            shores: work.shores.clone(),
            float: work.float,
            no_floor: work.no_floor.clone(),
            step_up: work.step_up,
            cells: work.cells.clone(),
            spans: work.spans.clone(),
        }
    }

    /// The faces that may lie within `r` of (x, z).
    fn faces_near(&self, x: f32, z: f32, r: f32) -> Vec<usize> {
        self.cells.near(x, z, r)
    }

    /// The faces that may have floor at (x, z), in order: those of its
    /// cell whose span holds it.
    fn faces_over(&self, x: f32, z: f32) -> impl Iterator<Item = usize> + '_ {
        let holds = move |f: &usize| {
            let [lo, hi] = self.spans[*f];
            x >= lo[0] && x <= hi[0] && z >= lo[1] && z <= hi[1]
        };
        self.cells.at(x, z).iter().copied().filter(holds)
    }

    /// The corners of the mesh's border (where a wall or a drop begins)
    /// within `r` of (x, z), measured flat.
    pub fn border_corners(&self, x: f32, z: f32, r: f32) -> Vec<[f32; 3]> {
        let mesh = self.mesh;
        let ends = |f: usize| {
            (mesh.ring(f).iter())
                .filter(|e| e.across.is_none())
                .flat_map(|e| [e.a, e.b])
        };
        let mut found: Vec<usize> = (self.faces_near(x, z, r).into_iter())
            .flat_map(ends)
            .filter(|&v| (mesh.vertices[v][0] - x).hypot(mesh.vertices[v][2] - z) <= r)
            .collect();
        found.sort_unstable();
        found.dedup();
        found.into_iter().map(|v| mesh.vertices[v]).collect()
    }

    /// The floor under `p` nearest its height, within `reach`.
    pub fn floor(&self, p: [f32; 3], reach: f32) -> Option<Footing> {
        self.mesh
            .footing_among(self.faces_over(p[0], p[2]), p, reach)
    }

    /// The spot of the mesh's edges nearest `p` within `reach`, among
    /// those `keep` allows by face and spot.
    fn nearest(
        &self,
        p: [f32; 3],
        reach: f32,
        keep: impl Fn(usize, [f32; 3]) -> bool,
    ) -> Option<Snap> {
        let mesh = self.mesh;
        (self.faces_near(p[0], p[2], reach).into_iter())
            .flat_map(|f| {
                mesh.ring(f)
                    .iter()
                    .map(move |e| (f, closest(mesh.vertices[e.a], mesh.vertices[e.b], p)))
            })
            .filter(|&(f, at)| dist(at, p) <= reach && keep(f, at))
            .min_by(|a, b| dist(a.1, p).total_cmp(&dist(b.1, p)))
            .map(|(face, at)| Snap { face, at })
    }

    /// The highest floor straight under `p`, no further than `reach` down,
    /// on a face `keep` allows.
    pub fn floor_under(
        &self,
        p: [f32; 3],
        reach: f32,
        keep: impl Fn(usize) -> bool,
    ) -> Option<Snap> {
        (self.faces_over(p[0], p[2]))
            .filter(|&f| keep(f))
            .filter_map(|face| {
                let height = self.mesh.height_on(face, p[0], p[2])?;
                (height <= p[1] && p[1] - height <= reach).then_some(Snap {
                    face,
                    at: [p[0], height, p[2]],
                })
            })
            .max_by(|a, b| a.at[1].total_cmp(&b.at[1]))
    }

    /// The floor spot nearest `p` within `reach`, on a face `keep` allows:
    /// straight under it, or else the nearest edge.
    pub fn nearest_floor(
        &self,
        p: [f32; 3],
        reach: f32,
        keep: impl Fn(usize) -> bool,
    ) -> Option<Snap> {
        let under = self.floor_under(p, reach, &keep);
        let edge = self.nearest(p, reach, |f, _| keep(f));
        (under.into_iter().chain(edge)).min_by(|a, b| dist(a.at, p).total_cmp(&dist(b.at, p)))
    }

    /// Each face within `reach` of `p`, measured flat, at its spot nearest
    /// `p`: straight under or over it where the face spans it, or else on
    /// its edge.
    pub fn floors_near(&self, p: [f32; 3], reach: f32) -> Vec<Snap> {
        let mesh = self.mesh;
        let flat = |q: [f32; 3]| (q[0] - p[0]).hypot(q[2] - p[2]);
        (self.faces_near(p[0], p[2], reach).into_iter())
            .filter_map(|face| {
                let at = match mesh.height_on(face, p[0], p[2]) {
                    Some(h) => [p[0], h, p[2]],
                    None => (mesh.ring(face).iter())
                        .map(|e| closest(mesh.vertices[e.a], mesh.vertices[e.b], p))
                        .min_by(|a, b| dist(*a, p).total_cmp(&dist(*b, p)))?,
                };
                (flat(at) <= reach).then_some(Snap { face, at })
            })
            .collect()
    }

    /// Where `p` stands on the mesh, or the nearest face within 1.5 m of
    /// it when it's off.
    pub fn locate(&self, p: [f32; 3]) -> Option<Snap> {
        self.locate_where(p, |_| true)
    }

    /// Whether `p` lies sealed under the mesh: floor straight over it and
    /// none under it, like the frozen Zora's Domain's pool bed under its
    /// ice. A spot in mid-air, with floor below to fall to, isn't.
    pub fn under_floor(&self, p: [f32; 3]) -> bool {
        let heights: Vec<f32> = (self.faces_over(p[0], p[2]))
            .filter_map(|f| self.mesh.height_on(f, p[0], p[2]))
            .collect();
        self.locate(p).is_none() && !heights.is_empty() && heights.iter().all(|&h| h > p[1])
    }

    /// [`Graph::locate`] among the faces `keep` allows.
    pub fn locate_where(&self, p: [f32; 3], keep: impl Fn(usize) -> bool) -> Option<Snap> {
        let near = self.faces_over(p[0], p[2]).filter(|&f| keep(f));
        match self.mesh.footing_among(near, p, FLOOR) {
            Some(f) => Some(Snap {
                face: f.face,
                at: [p[0], f.height, p[2]],
            }),
            None => self.nearest(p, SNAP, |f, _| keep(f)),
        }
    }

    fn edge_arcs(&mut self) {
        let mesh = self.mesh;
        for f in 0..mesh.faces.len() {
            for e in mesh.ring(f) {
                let Some(to) = e
                    .across
                    .filter(|&to| to != f && !self.no_floor[f] && !self.no_floor[to])
                else {
                    continue;
                };
                self.arcs[f].push(Arc {
                    to,
                    cost: dist(self.centers[f], self.centers[to]),
                    cross: Cross::Edge([mesh.vertices[e.a], mesh.vertices[e.b]]),
                });
            }
        }
    }

    /// Add the link leaving face `from` at `leave` and arriving on face
    /// `to` at `arrive`.
    pub(super) fn link(
        &mut self,
        from: usize,
        to: usize,
        via: Via,
        leave: [f32; 3],
        arrive: [f32; 3],
    ) {
        self.link_weighted(from, to, via, [leave, arrive], 1.0);
    }

    /// [`Graph::link`], each m from `leave` to `arrive` costing `weight`
    /// m walked.
    pub(super) fn link_weighted(
        &mut self,
        from: usize,
        to: usize,
        via: Via,
        [leave, arrive]: [[f32; 3]; 2],
        weight: f32,
    ) {
        let cost = dist(self.centers[from], leave)
            + weight * dist(leave, arrive)
            + dist(arrive, self.centers[to]);
        self.arcs[from].push(Arc {
            to,
            cost,
            cross: Cross::Link {
                via,
                from: leave,
                to: arrive,
            },
        });
    }

    /// A drop from each border with mesh 0.5 m to the drop limit below past
    /// it, a step up from each with mesh 0.5 m to its step up above.
    fn border_arcs(&mut self) {
        let (drop, step_up) = (limits().drop(), self.step_up);
        for b in self.borders() {
            let (face, mid, past) = (b.face, b.mid, b.at(LOOK));
            let Some(g) = self.floor(past, FLOOR.max(step_up).max(drop)) else {
                continue;
            };
            let rel = g.height - mid[1];
            let via = if (-drop..=-DROP_MIN).contains(&rel) {
                Via::Drop
            } else if (STEP_MIN..=step_up).contains(&rel) {
                Via::Step
            } else {
                continue;
            };
            if g.face != face {
                self.link(face, g.face, via, mid, [past[0], g.height, past[2]]);
            }
        }
    }

    /// A link both ways through each door: the nearest face on each side of
    /// it, by its facing, within 2.5 m. The mesh around a doorway is not
    /// centered on the door, so the faces are the nearest anywhere on a
    /// side, not the first along a line through its center.
    /// With `across`, a door whose front and back find one face is crossed
    /// at right angles to its facing.
    fn door_arcs<'p>(&mut self, doors: impl Iterator<Item = &'p Placement>, across: bool) {
        for door in doors {
            let [x, y, z] = door.pose.at;
            let [ahead_x, _, ahead_z] = warp::landing_at(&door.pose, Side::Front, 1.0);
            let sides = |facing: [f32; 2]| {
                let side = |sign: f32| {
                    let keep = |_, q: [f32; 3]| {
                        sign * ((q[0] - x) * facing[0] + (q[2] - z) * facing[1]) > 0.0
                    };
                    self.nearest([x, y, z], DOOR_REACH, keep)
                };
                (side(1.0), side(-1.0))
            };
            let facing = [ahead_x - x, ahead_z - z];
            let found = match sides(facing) {
                (Some(f), Some(b)) if across && f.face == b.face => sides([-facing[1], facing[0]]),
                found => found,
            };
            let (Some(front), Some(back)) = found else {
                continue;
            };
            if front.face != back.face {
                let via = Via::Door(door.hash);
                self.link(front.face, back.face, via, front.at, back.at);
                self.link(back.face, front.face, via, back.at, front.at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::actor;
    use crate::nav::fixture::{mesh, placed, quad, turned};

    fn door(at: [f32; 3]) -> Placement {
        placed(actor::OBJ_KOKIRI_DOOR_A_02, Some(7), at)
    }

    fn links(graph: &Graph, from: usize) -> Vec<(usize, Via)> {
        graph.arcs[from]
            .iter()
            .filter_map(|a| match a.cross {
                Cross::Link { via, .. } => Some((a.to, via)),
                Cross::Edge(_) => None,
            })
            .collect()
    }

    #[test]
    fn the_faces_over_a_spot_are_all_of_its_cell_with_floor_there_in_order() {
        // Floors side by side, one over another, and one far off.
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(1.0, 0.5, 3.0, 1.5, 3.0),
            quad(0.5, 2.0, 2.5, 9.0, 1.0),
            quad(40.0, 40.0, 47.0, 41.0, 0.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let floored = |faces: Vec<usize>, x: f32, z: f32| -> Vec<usize> {
            let on = |f: &usize| m.height_on(*f, x, z).is_some();
            faces.into_iter().filter(on).collect()
        };
        let mut found = 0;
        // Every 13 cm over the floors and past their edges, which lands on
        // edges and corners too.
        for (i, j) in (-10..400).flat_map(|i| (-10..400).map(move |j| (i, j))) {
            let (x, z) = (i as f32 * 0.125, j as f32 * 0.125);
            let over = floored(g.faces_over(x, z).collect(), x, z);
            assert_eq!(
                over,
                floored(g.faces_near(x, z, 0.0), x, z),
                "at ({x}, {z})"
            );
            found += over.len();
        }
        assert!(found > 1000, "only {found} floors found");
    }

    #[test]
    fn faces_that_share_an_edge_link_both_ways() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(2.0, 0.0, 4.0, 2.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        assert_eq!(g.arcs[0].iter().map(|a| a.to).collect::<Vec<_>>(), [1]);
        assert_eq!(g.arcs[1].iter().map(|a| a.to).collect::<Vec<_>>(), [0]);
        assert!(links(&g, 0).is_empty());
    }

    #[test]
    fn a_door_links_the_faces_on_each_side_both_ways() {
        needs_names!();
        // A 3 m doorway between two rooms, the door in its middle facing +Z.
        let m = mesh(&[
            quad(0.0, -3.0, 2.0, 0.5, 0.0),
            quad(0.0, 3.5, 2.0, 7.0, 0.0),
        ]);
        let g = Graph::build(&m, &[door([1.0, 0.0, 2.0])], step_up());
        assert_eq!(links(&g, 0), [(1, Via::Door(Some(7)))]);
        assert_eq!(links(&g, 1), [(0, Via::Door(Some(7)))]);
    }

    /// A ladder 4 m up a wall at z 0.4, from the floor before it to the
    /// ledge over it.
    fn ladder() -> Climb {
        Climb {
            name: "Obj_FakeLadder".into(),
            hash: Some(9),
            foot: [1.0, 0.0, 0.4],
            top: [1.0, 4.0, 0.4],
            out: [0.0, 1.0],
            half: 0.1,
        }
    }

    #[test]
    fn a_climb_links_the_floor_at_its_foot_and_the_ledge_at_its_top_both_ways() {
        let m = mesh(&[
            quad(0.0, -3.0, 2.0, 0.2, 0.0),
            quad(0.0, 0.6, 2.0, 4.0, 4.0),
        ]);
        let g = Graph::build(&m, &[], step_up()).with_climbs(&[ladder()], None);
        assert_eq!(links(&g, 0), [(1, Via::Climb(Some(9)))]);
        // Down, the 4 m ledge is also within the drop limit.
        let down = links(&g, 1);
        assert!(down.contains(&(0, Via::Climb(Some(9)))), "{down:?}");
        assert!(down.contains(&(0, Via::Drop)), "{down:?}");
    }

    /// Kokiri Forest's vine hangs 3 m past the path Link grabs it from,
    /// down to a scrap of collision floor under the path.
    #[test]
    fn a_vine_hanging_past_the_navmesh_climbs_from_it_too() {
        let vine = Climb {
            top: [1.0, 6.1, 0.4],
            ..ladder()
        };
        let m = mesh(&[
            quad(0.0, -3.0, 2.0, -1.2, 2.9),
            quad(0.0, 0.6, 2.0, 4.0, 6.1),
            quad(0.0, -0.5, 2.0, 0.2, 0.0),
        ]);
        let climb = |floors| {
            Graph::build(&m, &[], step_up()).with_climbs(std::slice::from_ref(&vine), floors)
        };
        let g = climb(Some(2));
        assert!(links(&g, 2).contains(&(1, Via::Climb(Some(9)))));
        assert!(links(&g, 0).contains(&(1, Via::Climb(Some(9)))));
        assert!(links(&g, 1).contains(&(0, Via::Climb(Some(9)))));
        // All navmesh, the foot is the floor at its foot alone.
        assert!(!links(&climb(None), 0).contains(&(1, Via::Climb(Some(9)))));
    }

    #[test]
    fn a_climb_with_no_ledge_at_its_top_links_nothing() {
        let m = mesh(&[
            quad(0.0, -3.0, 2.0, 0.2, 0.0),
            quad(0.0, 0.6, 2.0, 4.0, 9.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        assert_eq!(g.climb_ends(&ladder()), Err(NoClimb::Top));
        assert!(links(&g.with_climbs(&[ladder()], None), 0).is_empty());
    }

    #[test]
    fn a_soft_placement_links_like_a_door() {
        needs_names!();
        // No door by name (a pot stands in for a flesh gate), linked
        // through all the same once it's among the soft placements.
        let m = mesh(&[
            quad(0.0, -3.0, 2.0, 0.5, 0.0),
            quad(0.0, 3.5, 2.0, 7.0, 0.0),
        ]);
        let gate = placed(actor::OBJ_POT_A_01, Some(7), [1.0, 0.0, 2.0]);
        let bare = Graph::build(&m, std::slice::from_ref(&gate), step_up());
        assert!(links(&bare, 0).is_empty());
        let g = bare.with_doors(&[gate]);
        assert_eq!(links(&g, 0), [(1, Via::Door(Some(7)))]);
        assert_eq!(links(&g, 1), [(0, Via::Door(Some(7)))]);
    }

    #[test]
    fn a_doorways_link_takes_the_place_of_its_doors_own() {
        needs_names!();
        // Posed by its hinge, the door links the far room to the near one's
        // side. Its doorway lies between two floors nearer by.
        let m = mesh(&[
            quad(0.0, -3.0, 2.0, 0.0, 0.0),
            quad(0.0, 3.5, 2.0, 7.0, 0.0),
            quad(0.0, 0.2, 2.0, 2.0, 0.0),
        ]);
        let g = Graph::build(&m, &[door([1.0, 0.0, 2.8])], step_up());
        assert!(links(&g, 2).contains(&(1, Via::Door(Some(7)))));
        let g = g.with_doorways(&[door([1.0, 0.0, 0.1])], 0.7);
        assert!(links(&g, 0).contains(&(2, Via::Door(Some(7)))));
        assert!(links(&g, 2).contains(&(0, Via::Door(Some(7)))));
        assert!(!links(&g, 2).contains(&(1, Via::Door(Some(7)))));
    }

    #[test]
    fn a_lock_facing_along_its_wall_is_crossed_the_other_way() {
        needs_names!();
        // Two floors east and west of a gap, a lock 0.2 m off the west
        // one's edge facing north: north and south of it lie on one face.
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(3.0, 0.0, 5.0, 2.0, 0.0)]);
        let lock = turned(
            actor::OBJ_DOOR_CHAIN_LOCK_A_01,
            Some(7),
            [2.2, 0.0, 1.0],
            [0.0; 3],
        );
        let bare = Graph::build(&m, &[], step_up());
        let mut plain = Graph::build(&m, &[], step_up());
        plain.door_arcs([&lock].into_iter(), false);
        assert_eq!(links(&plain, 0), links(&bare, 0), "no arc by its facing");
        let g = bare.with_doors(std::slice::from_ref(&lock));
        assert!(links(&g, 0).contains(&(1, Via::Door(Some(7)))));
        assert!(links(&g, 1).contains(&(0, Via::Door(Some(7)))));
    }

    #[test]
    fn a_door_with_no_face_within_reach_links_nothing() {
        let m = mesh(&[
            quad(0.0, -3.0, 2.0, 0.5, 0.0),
            quad(0.0, 5.5, 2.0, 9.0, 0.0),
        ]);
        let g = Graph::build(&m, &[door([1.0, 0.0, 2.0])], step_up());
        assert!(links(&g, 0).is_empty() && links(&g, 1).is_empty());
    }

    /// A floor and a second one `rise` above it, 0.3 m past its east edge,
    /// so the mesh keeps its gap from the ledge.
    fn ledge_links(rise: f32, step_up: f32) -> [Vec<(usize, Via)>; 2] {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.3, 0.0, 5.0, 2.0, rise),
        ]);
        let g = Graph::build(&m, &[], step_up);
        [links(&g, 0), links(&g, 1)]
    }

    #[test]
    fn a_drop_goes_down_one_way() {
        let [up, down] = ledge_links(-2.0, step_up());
        assert_eq!(up.first(), Some(&(1, Via::Drop)));
        assert!(down.is_empty(), "{down:?}");
    }

    #[test]
    fn a_step_goes_up_only_up_to_the_limit() {
        let [low, high] = ledge_links(0.8, step_up());
        assert_eq!(low.first(), Some(&(1, Via::Step)));
        // The same ledge from above is a drop, so each way has its own kind.
        assert_eq!(high, [(0, Via::Drop)]);
        // Above the limit it is no link, and a drop of 0.3 is just a slope.
        assert!(ledge_links(1.5, step_up())[0].is_empty());
        assert_eq!(ledge_links(1.5, 2.0)[0].first(), Some(&(1, Via::Step)));
        assert!(
            ledge_links(0.3, step_up())[0].is_empty() && ledge_links(-0.3, step_up())[1].is_empty()
        );
        // Down to the measured drop limit it is a drop, past it a fall.
        let drop = limits().drop();
        assert_eq!(
            ledge_links(-(drop - 0.5), step_up())[0].first(),
            Some(&(1, Via::Drop))
        );
        assert!(ledge_links(-(drop + 0.5), step_up())[0].is_empty());
    }

    #[test]
    fn a_spot_off_the_mesh_snaps_to_the_nearest_face_within_reach() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 5.0)]);
        let g = Graph::build(&m, &[], step_up());
        let on = g.locate([1.0, 5.2, 1.0]).unwrap();
        assert_eq!((on.face, on.at), (0, [1.0, 5.0, 1.0]));
        let off = g.locate([3.0, 5.0, 1.0]).unwrap();
        assert_eq!((off.face, off.at), (0, [2.0, 5.0, 1.0]));
        assert_eq!(g.locate([4.0, 5.0, 1.0]), None);
    }

    #[test]
    fn the_nearest_floor_is_straight_under_or_else_the_nearest_edge_of_a_kept_face() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(4.0, 0.0, 6.0, 2.0, 3.0)]);
        let g = Graph::build(&m, &[], step_up());
        let first = |f: usize| f == 0;
        assert_eq!(
            g.nearest_floor([1.0, 8.0, 1.0], 20.0, first).unwrap().at,
            [1.0, 0.0, 1.0]
        );
        assert_eq!(
            g.nearest_floor([3.0, 8.0, 1.0], 20.0, first).unwrap().at,
            [2.0, 0.0, 1.0]
        );
        let higher = g.nearest_floor([5.0, 8.0, 1.0], 20.0, |_| true).unwrap();
        assert_eq!((higher.face, higher.at), (1, [5.0, 3.0, 1.0]));
        assert!(g.nearest_floor([1.0, 8.0, 1.0], 5.0, first).is_none());
    }
}

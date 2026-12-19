//! Water Link swims in: placed water planes, which the navmesh leaves out
//! past the shallows. Each is its model's box (its water volume's, when it
//! has one) at its surface, scaled and turned by its placement. A route
//! swims one as a link between two stretches of its shore, like a climb's.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use ounce_formats::{ActorPack, Romfs, par_map};

use super::disjoint::DisjointSet;
use super::graph::{Border, Cross, Graph, Snap, Via, dist};
use super::kinds;
use super::limits::limits;
use super::mesh::height_in;
use super::shape::{cached, place, turn};
use crate::checks::flat;
use crate::warp::Placement;
use crate::world::Presence;

/// How deep a water model with no volume of its own reaches under its
/// surface before its placement scales it, in m: the plain water tiles'
/// cutscene copies (the Water Temple's and Lake Hylia's) have that volume.
const DEEP: f32 = 10.0;
/// The meshes of a water model that hold its volume.
const VOLUME: &str = "WaterVolume";

/// The lowest and highest corner of a box.
pub type Bounds = ([f32; 3], [f32; 3]);
/// A model's triangles, each its three corners.
pub type Triangles = Vec<[[f32; 3]; 3]>;
/// How far apart two overlapping waters' surfaces may be and still be one
/// water, in m: Zora's River steps down 3 m from plane to plane.
const FALLS: f32 = 3.0;
/// How far a swim may rise, from the water it leaves to the water it
/// reaches, in m: no one swims up a waterfall.
const UPSTREAM: f32 = 0.5;
/// How fast Link swims, in m a second: the child's `SwimMaxSpeedMps`
/// (the child player's game params). The adult's isn't set there.
pub const SWIM_SPEED: f32 = 3.3;
/// The button that dashes Link through water, and how fast he goes then,
/// in m a second: `SwimDashSpeedMpsReverseStream`, the slowest dash, up a
/// stream. Swimming alone, Zora's River's current swept him 20 m past a
/// shore 8 m off (Mac, 2026-11-18).
pub const DASH: &str = "X";
pub const DASH_SPEED: f32 = 4.0;
/// How deep water is before Link floats in it, at his age, from
/// `player/limits.toml`. Swimming, he stands that far under the surface,
/// so a floor that deep is water.
pub fn float(child: bool) -> f32 {
    limits().float(child)
}
/// How far past a shore its water is looked for, in m.
const OFF_SHORE: f32 = 1.0;
/// How near, flat, two shore points are to be one stretch of shore, in m.
const STRETCH: f32 = 2.0;
/// How far apart a swim's line is checked for land, in m.
const SAMPLE: f32 = 1.0;
/// The most pairs of shore points tried between two stretches, nearest
/// first, before they count as unlinked.
const TRIES: usize = 64;
/// How far over a water's surface Link may be and still be in it, in m:
/// he swims with his head above it.
const IN: f32 = 1.0;
/// How far off Link's float depth the navmesh's swim sheet may lie, in m.
const SHEET: f32 = 0.05;
/// How far under another triangle of its model a triangle of a water's
/// top may lie, in m: two halves of one surface meet at their edges.
const TOP: f32 = 0.01;

/// Whether `p` lies on the top of one of `waters`, within [`SHEET`] of
/// its surface there.
pub fn on_top(waters: &[Water], p: [f32; 3]) -> bool {
    let at = |w: &Water| w.surface_at(p[0], p[2]);
    (waters.iter()).any(|w| at(w).is_some_and(|s| (s - p[1]).abs() <= SHEET))
}

/// A placed water plane, in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    pub name: String,
    pub hash: Option<u64>,
    /// Its box's corners in x, z, in turn round it.
    pub corners: [[f32; 2]; 4],
    /// Its model's top, placed: the triangles nothing of it lies over,
    /// which say where it spreads and how high its surface stands there
    /// ([`Water::surface_at`]).
    pub cover: Vec<[[f32; 3]; 3]>,
    /// Its box's top: its highest surface.
    pub surface: f32,
    /// How far under the surface it reaches, in m.
    pub depth: f32,
    /// `None` when it's always there.
    pub presence: Option<Presence>,
}

impl Water {
    /// The water of a placement whose model spans `min` to `max`, its
    /// surface at the top.
    pub fn of(placed: &Placement, (min, max): Bounds) -> Self {
        let corner = |x: f32, z: f32| {
            let p = place([x, max[1], z], &placed.pose);
            [p[0], p[2]]
        };
        let surface = place([min[0], max[1], min[2]], &placed.pose)[1];
        Self {
            name: placed.name.clone(),
            hash: placed.hash,
            corners: [
                corner(min[0], min[2]),
                corner(max[0], min[2]),
                corner(max[0], max[2]),
                corner(min[0], max[2]),
            ],
            cover: vec![],
            surface,
            depth: (max[1] - min[1]) * placed.pose.scale[1].abs(),
            presence: placed.presence.clone(),
        }
    }

    /// [`Water::of`], with the `triangles` its model draws: their top.
    pub fn shaped(placed: &Placement, bounds: Bounds, triangles: &Triangles) -> Self {
        let all: Triangles = (triangles.iter())
            .map(|t| t.map(|c| place(c, &placed.pose)))
            .collect();
        let top = |t: &&[[f32; 3]; 3]| {
            let [x, z] = [0, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
            height_in(t, x, z).is_some_and(|h| {
                (all.iter())
                    .filter_map(|o| height_in(o, x, z))
                    .all(|o| o <= h + TOP)
            })
        };
        Self {
            cover: all.iter().filter(top).copied().collect(),
            ..Self::of(placed, bounds)
        }
    }

    /// Its surface's height over (x, z): its model's highest triangle
    /// there, or its box's top when it has no triangles. `None` off it.
    /// Hyrule Castle's river steps down 20 m along its triangles: its box's
    /// top stood 1.8 m over the riverbed Link wades.
    pub fn surface_at(&self, x: f32, z: f32) -> Option<f32> {
        if !self.covers(x, z) {
            return None;
        }
        if self.cover.is_empty() {
            return Some(self.surface);
        }
        (self.cover.iter())
            .filter_map(|t| height_in(t, x, z))
            .max_by(f32::total_cmp)
    }

    /// Whether its box covers (x, z), edges included.
    pub fn covers(&self, x: f32, z: f32) -> bool {
        inside(&self.corners, [x, z])
    }

    /// Whether its surface spreads over (x, z): its box, narrowed to its
    /// model's triangles when it has any. The Hyrule Castle moat's box
    /// spans the dry road Link enters by, its triangles don't.
    pub fn spreads(&self, x: f32, z: f32) -> bool {
        self.surface_at(x, z).is_some()
    }

    /// Whether `y` over (x, z) lies from `under` m under its surface there
    /// to `over` m over it.
    fn spans(&self, [x, y, z]: [f32; 3], under: f32, over: f32) -> bool {
        (self.surface_at(x, z)).is_some_and(|s| (s - under..=s + over).contains(&y))
    }

    /// Whether Link at `p` is in it: where it spreads, from its depth
    /// under the surface to [`IN`] over it.
    pub fn holds(&self, p: [f32; 3]) -> bool {
        self.spans(p, self.depth + IN, IN)
    }

    /// Whether floor at `p` lies in it: where it spreads, from its
    /// bottom (and [`IN`] under it) up to its surface, at any depth.
    pub fn floors(&self, p: [f32; 3]) -> bool {
        self.spans(p, self.depth + IN, SHEET)
    }

    /// How far it lies from `base`, the same water before a flag moved it.
    pub fn since(&self, base: &Water) -> [f32; 3] {
        let [x, z] = std::array::from_fn(|k| self.corners[0][k] - base.corners[0][k]);
        [x, self.surface - base.surface, z]
    }

    /// It, `by` from where it's placed: where the game moves its group
    /// once a flag is set ([`crate::warp::moved_in`]).
    pub fn moved(mut self, by: [f32; 3]) -> Self {
        for c in &mut self.corners {
            *c = [c[0] + by[0], c[1] + by[2]];
        }
        for p in self.cover.iter_mut().flatten() {
            *p = std::array::from_fn(|k| p[k] + by[k]);
        }
        self.surface += by[1];
        self
    }

    /// Whether it's there, with `set` saying which flags are set.
    pub fn shown(&self, set: impl Fn(&str) -> bool) -> bool {
        self.presence
            .as_ref()
            .is_none_or(|p| set(&p.flag) != p.negated)
    }

    /// Whether it and `other` are one water: their footprints overlapping
    /// and their surfaces within [`FALLS`] of each other.
    pub fn joins(&self, other: &Self) -> bool {
        let inside = |a: &Self, b: &Self| a.corners.iter().any(|c| b.covers(c[0], c[1]));
        (self.surface - other.surface).abs() <= FALLS
            && (inside(self, other) || inside(other, self))
    }
}

/// Whether the convex ring `ring` holds `p`, edges included. A flat ring
/// (a wall's triangle, seen from above) holds only its own line.
fn inside(ring: &[[f32; 2]], p: [f32; 2]) -> bool {
    let sides = (0..ring.len()).map(|i| turn(ring[i], ring[(i + 1) % ring.len()], p));
    let (mut left, mut right) = (false, false);
    for t in sides {
        left |= t > 1e-6;
        right |= t < -1e-6;
    }
    !(left && right)
}

/// The box `points` span.
fn span(points: impl IntoIterator<Item = [f32; 3]>) -> Option<Bounds> {
    points.into_iter().fold(None, |acc, p| {
        let (lo, hi) = acc.unwrap_or((p, p));
        Some((
            std::array::from_fn(|i| lo[i].min(p[i])),
            std::array::from_fn(|i| hi[i].max(p[i])),
        ))
    })
}

/// The box an actor's water model spans, and its triangles: its volume
/// meshes' when it has them, else all its meshes', [`DEEP`] deep. `None`
/// when it has no model.
pub fn volume(romfs: &Romfs, game: &Path, actor: &str) -> Result<Option<(Bounds, Triangles)>> {
    Ok(
        spanned(romfs, game, actor)?.map(|((mut min, max), has_volume, triangles)| {
            if !has_volume {
                min[1] = max[1] - DEEP;
            }
            ((min, max), triangles)
        }),
    )
}

/// The box an actor's model spans as it is: its volume meshes' when it
/// has them, else all its meshes'. `None` when it has no model.
pub fn model_box(romfs: &Romfs, game: &Path, actor: &str) -> Result<Option<Bounds>> {
    Ok(spanned(romfs, game, actor)?.map(|(b, ..)| b))
}

/// The box an actor's model spans as it is, and its triangles: a lava
/// plane's or a bog's, which [`Water::spreads`] narrows its box to.
pub fn model_shape(romfs: &Romfs, game: &Path, actor: &str) -> Result<Option<(Bounds, Triangles)>> {
    Ok(spanned(romfs, game, actor)?.map(|(b, _, triangles)| (b, triangles)))
}

/// The box an actor's model spans, whether it has volume meshes, and
/// their triangles: none when a mesh's can't be read.
fn spanned(romfs: &Romfs, game: &Path, actor: &str) -> Result<Option<(Bounds, bool, Triangles)>> {
    let Some((project, model)) = crate::standins::model_file(&ActorPack::load(romfs, actor)?)?
    else {
        return Ok(None);
    };
    let path = format!("Model/{project}.{model}.bfres.zs");
    let [(path, data)] = &crate::game::search(game, &path)?[..] else {
        anyhow::bail!("no one model file {path} in the game");
    };
    let data = romfs.dicts().decompress(path, data)?;
    // A mesh whose vertices aren't plain floats (the Water Temple's water
    // surface) is left out: the rest of the model still spans its box.
    let meshes: Vec<(bool, Vec<[f32; 3]>, Option<Triangles>)> = (ounce_formats::shape_names(&data)
        .into_iter())
    .filter_map(|shape| {
        let points = ounce_formats::positions(&data, &shape).ok()?;
        let corners = |t: &[usize; 3]| {
            Some([points.get(t[0])?, points.get(t[1])?, points.get(t[2])?].map(|p| *p))
        };
        let triangles = (ounce_formats::triangles(&data, &shape).ok())
            .and_then(|t| t.as_chunks::<3>().0.iter().map(corners).collect());
        Some((shape.contains(VOLUME), points, triangles))
    })
    .collect();
    let has_volume = meshes.iter().any(|(v, ..)| *v);
    let used: Vec<_> = (meshes.into_iter())
        .filter(|(v, ..)| *v || !has_volume)
        .collect();
    let triangles = (used.iter())
        .map(|(_, _, t)| t.clone())
        .collect::<Option<Vec<_>>>()
        .map(|t| t.concat())
        .unwrap_or_default();
    let points = used.into_iter().flat_map(|(_, points, _)| points);
    Ok(span(points).map(|b| (b, has_volume, triangles)))
}

/// The waters among `placed` that `set` shows: each placement
/// [`kinds::water`] names whose actor has a model. Each actor's model is
/// read once.
pub fn waters(
    romfs: &Romfs,
    game: &Path,
    placed: &[Placement],
    set: impl Fn(&str) -> bool,
) -> Result<Vec<Water>> {
    let volume = |actor: &str| volume(romfs, game, actor);
    planes(placed, kinds::water, volume, set)
}

/// The planes among `placed` that `set` shows, posed as waters are: each
/// placement `is` names whose actor `model` gives a box and its triangles
/// (none when it draws none). Each actor's model is read once.
pub fn planes(
    placed: &[Placement],
    is: impl Fn(&str) -> bool,
    model: impl Fn(&str) -> Result<Option<(Bounds, Triangles)>>,
    set: impl Fn(&str) -> bool,
) -> Result<Vec<Water>> {
    let mut models: HashMap<&str, Option<(Bounds, Triangles)>> = HashMap::new();
    let mut out = vec![];
    for p in placed.iter().filter(|p| is(&p.name)) {
        if let Some((b, t)) = cached(&mut models, &p.name, || model(&p.name))? {
            out.extend(Some(Water::shaped(p, *b, t)).filter(|w| w.shown(&set)));
        }
    }
    Ok(out)
}

/// `0..n` in groups, chaining every pair `joined` says is together, each
/// group in order and the groups by their first.
fn groups(n: usize, joined: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let mut sets = DisjointSet::new(n);
    for a in 0..n {
        for b in a + 1..n {
            if joined(a, b) {
                sets.union(a, b);
            }
        }
    }
    let mut out: Vec<Vec<usize>> = vec![];
    let mut at = HashMap::new();
    for (i, r) in sets.roots().into_iter().enumerate() {
        let g = *at.entry(r).or_insert_with(|| {
            out.push(vec![]);
            out.len() - 1
        });
        out[g].push(i);
    }
    out
}

/// The `most` of `each` that are least `far`, nearest first, and of two as
/// far, the one that came first: what sorting them all by `far` starts
/// with, without sorting them all.
fn nearest<T>(each: impl Iterator<Item = T>, far: impl Fn(&T) -> f32, most: usize) -> Vec<T> {
    let mut all: Vec<(f32, usize, T)> = (each.enumerate())
        .map(|(came, one)| (far(&one), came, one))
        .collect();
    let nearer = |a: &(f32, usize, T), b: &(f32, usize, T)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    if most > 0 && all.len() > most {
        all.select_nth_unstable_by(most - 1, nearer);
    }
    all.truncate(most);
    all.sort_unstable_by(nearer);
    all.into_iter().map(|(_, _, one)| one).collect()
}

/// `waters` in groups that are one water ([`Water::joins`], chained), as
/// indexes into it.
pub fn bodies(waters: &[Water]) -> Vec<Vec<usize>> {
    groups(waters.len(), |a, b| waters[a].joins(&waters[b]))
}

/// A spot on the mesh's border where Link gets into or out of a water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shore {
    pub face: usize,
    pub at: [f32; 3],
    /// The water past it, as an index into the waters.
    pub water: usize,
    /// That water's surface past it.
    pub surface: f32,
}

/// Two stretches of one water's shore, and the swim between them or why
/// there is none.
#[derive(Clone, Debug, PartialEq)]
pub struct Crossing {
    pub body: usize,
    pub from: Shore,
    pub to: Shore,
    /// Why Link doesn't swim it, or `None` when he does.
    pub not: Option<NoSwim>,
}

/// Why a crossing isn't swum, at the first spot of its line that fails.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoSwim {
    /// Mesh near the surface: Link walks there, or a wall stands there.
    Land([f32; 3]),
    /// No water of its body covers it.
    Dry([f32; 3]),
}

impl Graph<'_> {
    /// The graph with a link both ways across each water between each two
    /// stretches of its shore that [`Graph::crossings`] swims.
    pub fn with_swims(mut self, waters: &[Water], child: bool) -> Self {
        self.float = float(child);
        self.shores = self.find_shores(waters);
        self.waters = waters.to_vec();
        for c in self.crossings().into_iter().filter(|c| c.not.is_none()) {
            let via = Via::Swim(waters[c.from.water].hash);
            let weight = super::drive::SPEED / SWIM_SPEED;
            for (a, b) in [(c.from, c.to), (c.to, c.from)] {
                if b.surface - a.surface <= UPSTREAM {
                    self.link_weighted(a.face, b.face, via, [a.at, b.at], weight);
                }
            }
        }
        self
    }

    /// A climb down into water lands Link in it, not on the floor under
    /// it: he swims ashore from the surface over its foot. Each such climb
    /// also links its top and that shore, both ways. The Deku Tree's ivy
    /// ends in a pool 2.9 m deep, whose floor touches nothing else, or on
    /// the sheet a child swims on over it. Run once the climbs are in.
    pub(super) fn climbs_into_water(&mut self) {
        let mut wet = vec![];
        for (top, arcs) in self.arcs.iter().enumerate() {
            for arc in arcs {
                let Cross::Link {
                    via: via @ Via::Climb(_),
                    from,
                    to,
                } = arc.cross
                else {
                    continue;
                };
                let into = to[1] < from[1] && (self.deep(to) || self.above(to).is_some());
                let Some(surface) = into.then(|| self.surface_over(to)).flatten() else {
                    continue;
                };
                if let Some((shore, _)) = self.ashore(surface) {
                    wet.push((top, via, from, shore));
                }
            }
        }
        for (top, via, at, shore) in wet {
            self.link(top, shore.face, via, at, shore.at);
            self.link(shore.face, top, via, shore.at, at);
        }
    }

    /// Whether `p` stands on land Link walks: mesh under it from
    /// above his [`float`] depth under `surface` to his climb out of the
    /// water over it.
    fn land(&self, p: [f32; 3], surface: f32) -> bool {
        let up = limits().climb_out();
        (self.floor([p[0], surface, p[2]], self.float.max(up)))
            .is_some_and(|f| f.height > surface - self.float && f.height <= surface + up)
    }

    /// The shores of each water: each border edge's middle from Link's
    /// [`float`] depth under its surface to his climb out of the water
    /// over it, with that water and no land [`OFF_SHORE`] past it.
    pub fn find_shores(&self, waters: &[Water]) -> Vec<Shore> {
        let up = limits().climb_out();
        let mut found = vec![];
        for Border { face, mid, out } in self.borders() {
            let past = [
                mid[0] + out[0] * OFF_SHORE,
                mid[1],
                mid[2] + out[1] * OFF_SHORE,
            ];
            let water = waters.iter().enumerate().find_map(|(i, w)| {
                let s = w.surface_at(past[0], past[2])?;
                ((s - self.float..=s + up).contains(&mid[1]) && !self.land(past, s))
                    .then_some((i, s))
            });
            if let Some((water, surface)) = water {
                found.push(Shore {
                    face,
                    at: mid,
                    water,
                    surface,
                });
            }
        }
        found
    }

    /// Whether Link swims straight from `a` to `b` in the body `body`, or
    /// the first spot that stops him: every [`SAMPLE`] m between them, past
    /// [`OFF_SHORE`] from each, is over its water and not over land.
    fn swims(&self, waters: &[Water], body: &[usize], a: [f32; 3], b: [f32; 3]) -> Option<NoSwim> {
        let far = flat(a, b);
        let steps = (far / SAMPLE).ceil() as usize;
        (0..=steps)
            .map(|i| i as f32 / steps.max(1) as f32)
            .filter(|t| t * far >= OFF_SHORE && (1.0 - t) * far >= OFF_SHORE)
            .find_map(|t| {
                let p: [f32; 3] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
                let over: Vec<f32> = (body.iter())
                    .filter_map(|&w| waters[w].surface_at(p[0], p[2]))
                    .collect();
                if over.is_empty() {
                    Some(NoSwim::Dry(p))
                } else if over.iter().all(|&s| self.land(p, s)) {
                    Some(NoSwim::Land(p))
                } else {
                    None
                }
            })
    }

    /// Whether Link at `p` on the mesh swims: water over it his float
    /// depth deep or more. The navmesh lays a sheet over swum water at
    /// that depth (the Deku Tree basement pool: 0.80 m under its surface,
    /// with no floor under it within 1 m).
    pub fn deep(&self, p: [f32; 3]) -> bool {
        self.under(p, self.float - SHEET).is_some()
    }

    /// Which faces lie on a water's bed, under the sheet Link swims on
    /// ([`Graph::sunk`] at their middles): he floats over them, or sinks to
    /// them in the Iron Boots.
    pub fn bottoms(&self) -> Vec<bool> {
        self.centers.iter().map(|&c| self.sunk(c)).collect()
    }

    /// Whether `p` lies under the sheet Link swims on, where he can't be
    /// without diving: under a water's surface ([`Water::spreads`]), not
    /// just its box.
    pub fn sunk(&self, p: [f32; 3]) -> bool {
        self.under(p, self.float + SHEET).is_some()
    }

    /// The surface over `p` of the first water it lies in, at least
    /// `depth` under that surface and within the water's depth (and
    /// [`IN`]) under it.
    fn under(&self, p: [f32; 3], depth: f32) -> Option<f32> {
        self.waters.iter().find_map(|w| {
            let s = w.surface_at(p[0], p[2])?;
            (s - w.depth - IN..=s - depth).contains(&p[1]).then_some(s)
        })
    }

    /// The spot on the surface over `p`, when `p` lies under a water the
    /// graph swims, deeper than Link floats and within its depth: where he
    /// sinks from to reach it.
    pub fn above(&self, p: [f32; 3]) -> Option<[f32; 3]> {
        (self.under(p, self.float)).map(|s| [p[0], s, p[2]])
    }

    /// The spot on the surface of the water `p` lies in.
    fn surface_over(&self, p: [f32; 3]) -> Option<[f32; 3]> {
        (self.under(p, 0.0)).map(|s| [p[0], s, p[2]])
    }

    /// Whether Link at `p` swims: a water holds him, with no land under him
    /// near its surface.
    pub fn in_water(&self, p: [f32; 3]) -> bool {
        (self.waters.iter())
            .filter(|w| w.holds(p))
            .filter_map(|w| w.surface_at(p[0], p[2]))
            .any(|s| !self.land(p, s))
    }

    /// Where Link, in water at `p` off the mesh, swims ashore: the nearest
    /// shore point of the water he's in that he [`Graph::swims`] straight
    /// to, and the way there. `None` when no water the graph swims holds
    /// him, or no shore of it is in reach.
    pub fn ashore(&self, p: [f32; 3]) -> Option<(Snap, Via)> {
        let waters = &self.waters;
        let w = waters.iter().position(|w| w.holds(p))?;
        let body = bodies(waters).into_iter().find(|b| b.contains(&w))?;
        let mut near: Vec<&Shore> = (self.shores.iter())
            .filter(|s| body.contains(&s.water))
            .collect();
        near.sort_by(|a, b| flat(a.at, p).total_cmp(&flat(b.at, p)));
        let s = (near.into_iter().take(TRIES))
            .find(|s| self.swims(waters, &body, p, s.at).is_none())?;
        Some((
            Snap {
                face: s.face,
                at: s.at,
            },
            Via::Swim(waters[s.water].hash),
        ))
    }

    /// Each two stretches of shore of each body of water: its shore points
    /// within [`STRETCH`] of each other and at one water's shore, chained. The nearest pair between
    /// them that [`Graph::swims`], or the nearest pair and why not when none
    /// does.
    pub fn crossings(&self) -> Vec<Crossing> {
        let waters = &self.waters;
        let mut found = vec![];
        for (n, body) in bodies(waters).iter().enumerate() {
            let on: Vec<Shore> = (self.shores.iter())
                .filter(|s| body.contains(&s.water))
                .copied()
                .collect();
            let stretches = groups(on.len(), |a, b| {
                on[a].water == on[b].water && flat(on[a].at, on[b].at) <= STRETCH
            });
            // Each two stretches' swim hangs on no other's: over the cores.
            let twos: Vec<_> = (stretches.iter().enumerate())
                .flat_map(|(i, one)| stretches[i + 1..].iter().map(move |other| (one, other)))
                .collect();
            found.extend(par_map(&twos, |(one, other)| {
                let pairs = nearest(
                    (one.iter()).flat_map(|&a| other.iter().map(move |&b| (a, b))),
                    |&(a, b)| dist(on[a].at, on[b].at),
                    TRIES,
                );
                let tried = (pairs.iter())
                    .map(|&(a, b)| (a, b, self.swims(waters, body, on[a].at, on[b].at)));
                let mut first = None;
                for (a, b, not) in tried {
                    first = first.or(Some((a, b, not)));
                    if not.is_none() {
                        first = Some((a, b, None));
                        break;
                    }
                }
                let (a, b, not) = first.expect("two stretches have a pair");
                Crossing {
                    body: n,
                    from: on[a],
                    to: on[b],
                    not,
                }
            }));
        }
        found
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::f32::consts::FRAC_PI_4;

    use super::*;
    use crate::warp::Pose;

    #[test]
    fn the_nearest_few_are_what_sorting_them_all_starts_with() {
        // Many as far as each other, so which came first matters.
        let all: Vec<(usize, f32)> = (0..500).map(|i| (i, (i * 37 % 11) as f32)).collect();
        for most in [0, 1, 7, 64, 499, 500, 900] {
            let mut sorted = all.clone();
            sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
            sorted.truncate(most);
            assert_eq!(nearest(all.iter().copied(), |one| one.1, most), sorted);
        }
        assert!(nearest(std::iter::empty::<f32>(), |f| *f, 3).is_empty());
    }

    pub(crate) fn placed(at: [f32; 3], yaw: f32, scale: [f32; 3]) -> Placement {
        Placement {
            name: "Obj_FakeWaterPlane".into(),
            hash: Some(7),
            label: None,
            pose: Pose {
                at,
                rotate: [0.0, yaw, 0.0],
                scale,
            },
            presence: None,
        }
    }

    /// Zora's River as a child, from the dump.
    fn zora_river() -> Option<crate::nav::Level> {
        let romfs = crate::game::dev_dump()?;
        let game = std::path::Path::new("../../dump/oot.nup");
        Some(crate::nav::Level::of(&romfs, game, crate::known::map::ZORA_RIVER_CHILD).unwrap())
    }

    /// Zora's River's Gossip Stone stands on a bank Link reaches from the
    /// east one only by swimming (Mac, 2026-11-18).
    #[test]
    fn a_route_across_zoras_river_swims() {
        let Some(level) = zora_river() else {
            return;
        };
        assert!(level.child);
        let (bank, stone) = ([124.6, 112.7, -44.7], [117.9, 112.1, -33.7]);
        let route = crate::nav::route::plan(&level.graph(), bank, stone).unwrap();
        assert!(
            route
                .waypoints
                .iter()
                .any(|w| matches!(w.via, Via::Swim(Some(_)))),
            "{route:?}"
        );
        let dry = Graph::build(&level.mesh, &level.placed, super::super::graph::step_up());
        assert!(crate::nav::route::plan(&dry, bank, stone).is_err());
    }

    /// From the pool below the falls, off the mesh, a route swims ashore
    /// first: Link reached the Gold Skulltula from there twice (Mac,
    /// 2026-11-18).
    #[test]
    fn a_route_from_the_water_swims_ashore_first() {
        let Some(level) = zora_river() else {
            return;
        };
        let graph = level.graph();
        let pool = [101.9, 109.7, -36.0];
        assert!(graph.in_water(pool));
        let spider = level.placement(8695975724114049706).unwrap().pose.at;
        let route = crate::nav::route::plan(&graph, pool, spider).unwrap();
        assert!(
            matches!(route.waypoints[1].via, Via::Swim(Some(_))),
            "{route:?}"
        );
    }

    /// The ivy from the Deku Tree's lobby ends in the basement's pool,
    /// where the maintainer swam (2026-11-22): a child climbs down onto
    /// the sheet he swims on, and swims from there to the shore.
    #[test]
    fn a_climb_down_into_water_reaches_its_shore() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new("../../dump/oot.nup");
        let deku = crate::known::map::INSIDE_THE_DEKU_TREE.get();
        let mut level = crate::nav::Level::of(&romfs, game, deku).unwrap();
        level.child = true;
        let graph = level.graph();
        let ivy = Via::Climb(Some(14670770652390206064));
        let downs: Vec<[f32; 3]> = (graph.arcs.iter().flatten())
            .filter_map(|a| match a.cross {
                Cross::Link { via, from, to } if via == ivy && to[1] < from[1] => Some(to),
                _ => None,
            })
            .collect();
        assert!(
            graph.deep(downs[0]),
            "its foot is in the pool, on the sheet a child swims: {downs:?}"
        );
        // From the sheet he swims to the pool's shore.
        let near = |s: &&Shore| crate::nav::graph::dist(s.at, downs[0]) < 15.0;
        assert!(
            (graph.shores.iter().filter(near))
                .any(|s| crate::nav::route::plan(&graph, downs[0], s.at).is_ok()),
            "{downs:?}"
        );
    }

    #[test]
    fn a_child_floats_in_shallower_water_than_an_adult() {
        assert_eq!((float(true), float(false)), (0.8, 1.3));
    }

    /// A plain water tile's box: 10 m square, [`DEEP`] deep.
    pub(crate) const TILE: Bounds = ([-5.0, -DEEP, -5.0], [5.0, 0.0, 5.0]);

    #[test]
    fn a_plane_covers_its_scaled_tile_at_its_height() {
        let w = Water::of(&placed([100.0, 20.0, 0.0], 0.0, [2.0, 0.5, 1.0]), TILE);
        assert_eq!(w.surface, 20.0);
        assert_eq!(w.depth, 5.0);
        assert!(w.covers(90.5, 4.5) && w.covers(109.0, -4.9));
        assert!(!w.covers(111.0, 0.0) && !w.covers(100.0, 5.5));
    }

    #[test]
    fn a_model_off_center_covers_its_own_box() {
        // Zora's River's first flowing water: its box isn't centered.
        let b = ([-10.2, -4.0, -12.1], [10.0, 0.0, 11.9]);
        let w = Water::of(&placed([0.0, 50.0, 0.0], 0.0, [1.0, 2.0, 1.0]), b);
        assert_eq!((w.surface, w.depth), (50.0, 8.0));
        assert!(w.covers(-10.0, -12.0) && !w.covers(10.1, 0.0));
    }

    #[test]
    fn a_turned_plane_covers_its_turned_tile() {
        // An eighth of a turn: the tile's corner now points along +x.
        let w = Water::of(&placed([0.0; 3], FRAC_PI_4, [1.0; 3]), TILE);
        assert!(w.covers(6.9, 0.0));
        assert!(!w.covers(4.5, 4.5));
    }

    #[test]
    fn a_spot_deeper_than_link_floats_is_sunk_to_from_the_surface_over_it() {
        let w = Water::of(&placed([0.0, 20.0, 0.0], 0.0, [1.0; 3]), TILE);
        let mesh = crate::nav::fixture::mesh(&[]);
        let graph = Graph::build(&mesh, &[], crate::nav::graph::step_up()).with_swims(&[w], false);
        assert_eq!(graph.above([1.0, 12.0, 2.0]), Some([1.0, 20.0, 2.0]));
        assert_eq!(graph.above([1.0, 19.0, 2.0]), None, "he floats there");
        assert_eq!(graph.above([1.0, 8.0, 2.0]), None, "under its depth");
        assert_eq!(graph.above([6.0, 12.0, 2.0]), None, "off its tile");
    }

    #[test]
    fn a_shaped_plane_spreads_over_its_triangles_not_its_whole_box() {
        // The tile's half over the diagonal from (-5, -5) to (5, 5), moved
        // to x 100: the box covers the other half too.
        let half = vec![[[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [5.0, 0.0, 5.0]]];
        let w = Water::shaped(&placed([100.0, 0.0, 0.0], 0.0, [1.0; 3]), TILE, &half);
        assert!(w.spreads(104.0, -4.0));
        assert!(w.spreads(100.0, 0.0), "its edge");
        assert!(!w.spreads(96.0, 4.0), "in its box, off its triangles");
        assert!(w.covers(96.0, 4.0), "its box");
        let boxed = Water::shaped(&placed([0.0; 3], 0.0, [1.0; 3]), TILE, &vec![]);
        assert!(boxed.spreads(-4.0, 4.0), "no triangles: its box");
    }

    #[test]
    fn only_floor_under_the_swim_sheet_is_a_bed() {
        let w = Water::of(&placed([0.0, 20.0, 0.0], 0.0, [1.0; 3]), TILE);
        let quad = |y| crate::nav::fixture::quad(-1.0, -1.0, 1.0, 1.0, y);
        // Dry floor, the sheet a child swims on (0.8 m under), the bed.
        let mesh = crate::nav::fixture::mesh(&[quad(21.0), quad(19.2), quad(15.0)]);
        let graph = Graph::build(&mesh, &[], crate::nav::graph::step_up()).with_swims(&[w], true);
        assert_eq!(graph.bottoms(), [false, false, true]);
    }

    #[test]
    fn a_plane_shows_by_its_flag() {
        let mut p = placed([0.0; 3], 0.0, [1.0; 3]);
        p.presence = Some(Presence {
            flag: "FakeLevel_Low".into(),
            negated: true,
        });
        let w = Water::of(&p, TILE);
        assert!(w.shown(|_| false));
        assert!(!w.shown(|f| f == "FakeLevel_Low"));
        assert!(Water::of(&placed([0.0; 3], 0.0, [1.0; 3]), TILE).shown(|_| false));
    }

    #[test]
    fn overlapping_planes_a_fall_apart_or_less_are_one_water() {
        let at = |x: f32, y: f32| Water::of(&placed([x, y, 0.0], 0.0, [1.0; 3]), TILE);
        let waters = [
            at(0.0, 0.0),
            at(8.0, 0.0),
            at(16.0, 2.0),
            at(0.0, 8.0),
            at(40.0, 0.0),
        ];
        assert_eq!(bodies(&waters), vec![vec![0, 1, 2], vec![3], vec![4]]);
    }
}

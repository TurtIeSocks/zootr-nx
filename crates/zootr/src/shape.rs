//! What a placed actor is solid as, read from its pack at run time like
//! the navmesh: its physics names its controller set, whose main rigid
//! body names the shape Link bumps into. A shape is primitives (a box,
//! a sphere, a capsule, a polytope), each with its bounds in the actor's
//! space, so no Havok mesh is read. Placed with its actor's pose, a shape
//! is a footprint on the floor that a route keeps clear of.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlMap};
use ounce_romfs::{ActorPack, Romfs, pack_file};

use crate::items::{component, follow};
use crate::known::{Name, actor, field};
use crate::warp::{Placement, Pose};

const PHYSICS: &Name = field::PHYSICS_REF;
const CONTROLLER_SET: &Name = field::CONTROLLER_SET_PATH;
const ALIASES: &Name = field::ALIAS_ENTITY_LIST;
const ALIAS: &Name = field::ALIAS_ENTITY;
const RIGID_BODY: &Name = field::RIGID_BODY_NAME;
pub const RIGID_BODIES: &Name = field::RIGID_BODY_ENTITY_NAME_PATH_ARY;
pub const BODY_SHAPE: &Name = field::SHAPE_NAME;
const LAYER: &Name = field::LAYER_ENTITY;
pub const SHAPES: &Name = field::SHAPE_NAME_PATH_ARY;
pub const FILE: &Name = field::FILE_PATH;
const BOUNDS: &Name = field::AUTO_CALC;
const CUTS_MESH: &Name = field::NAV_MESH_OBJECT_REF;
const EXTENSION: &Name = field::EXTENSION_PATH;
/// What an elastic body's controller extension file is named for.
const ELASTIC: &str = "ElasticBody";
/// An entry's own name in a controller set's lists.
pub const ENTRY_NAME: &str = "Name";
/// The alias of the rigid body the actor stands as.
const MAIN: &str = "Main";
const MIN: &str = "Min";
const MAX: &str = "Max";
const VERTICES: &str = "Vertices";
/// A box primitive's list: too short a word for the dump's name table.
const BOX: &str = "Box";
/// A convex hull primitive's list, its corners under [`VERTICES`].
const POLYTOPE: &str = "Polytope";

/// One primitive of a shape: its kind, like `Box`, and the lowest and
/// highest corner of its bounds in the actor's space.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub kind: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// A polytope's corners, moved by its offset into the actor's space;
    /// none for a box or a mesh.
    pub points: Vec<[f32; 3]>,
}

/// An actor's solid shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub parts: Vec<Part>,
    /// Its pack cuts the navmesh round it at run time, so the mesh in the
    /// dump doesn't know it's there.
    pub cuts_mesh: bool,
    /// Its body collides: it has a collision layer, or its body file isn't
    /// in the pack to say. A body without one, like an area's that only
    /// cuts the mesh for the actors that walk it, stops nothing.
    pub collides: bool,
}

pub fn text<'a>(map: &'a BymlMap, key: &str) -> Option<&'a str> {
    map.get(key)?.as_string().ok().map(|s| s.as_str())
}

/// The entries of the array under `key`, none when there is none.
pub fn array<'a>(map: &'a BymlMap, key: &str) -> impl Iterator<Item = &'a Byml> {
    (map.get(key).and_then(|v| v.as_array().ok()).into_iter()).flatten()
}

pub fn maps<'a>(map: &'a BymlMap, key: &str) -> impl Iterator<Item = &'a BymlMap> {
    array(map, key).filter_map(|v| v.as_map().ok())
}

/// `key`'s value in `map`, loaded by `load` the first time it's asked
/// for.
pub fn cached<'m, 'k, V>(
    map: &'m mut HashMap<&'k str, V>,
    key: &'k str,
    load: impl FnOnce() -> Result<V>,
) -> Result<&'m V> {
    Ok(match map.entry(key) {
        Entry::Occupied(e) => e.into_mut(),
        Entry::Vacant(e) => e.insert(load()?),
    })
}

fn point(map: &BymlMap, key: &str) -> Option<[f32; 3]> {
    xyz(map.get(key)?.as_map().ok()?)
}

fn xyz(p: &BymlMap) -> Option<[f32; 3]> {
    let f = |k: &str| match p.get(k)? {
        Byml::Float(f) => Some(*f),
        Byml::Double(f) => Some(*f as f32),
        Byml::I32(i) => Some(*i as f32),
        _ => None,
    };
    Some([f("X")?, f("Y")?, f("Z")?])
}

/// The bounds a map carries under `AutoCalc`, when they hold any space.
pub fn bounds(map: &BymlMap) -> Option<([f32; 3], [f32; 3])> {
    let bounds = map.get(BOUNDS.get())?.as_map().ok()?;
    let (min, max) = (point(bounds, MIN)?, point(bounds, MAX)?);
    (0..3).all(|i| max[i] >= min[i]).then_some((min, max))
}

/// The parts of a shape file: each primitive in its lists, by the list's
/// name, with its own bounds. A shape whose lists hold none with bounds,
/// like a `PhshMesh` (a Havok mesh), is one part: the bounds of the whole.
fn parts(shape: &BymlMap) -> Vec<Part> {
    let mut out = vec![];
    let mut whole = None;
    for (kind, list) in shape {
        let Ok(list) = list.as_array() else {
            continue;
        };
        whole = whole.or(Some(kind));
        for prim in list.iter().filter_map(|p| p.as_map().ok()) {
            if let Some((min, max)) = bounds(prim) {
                out.push(part(kind, prim, min, max));
            }
        }
    }
    if out.is_empty()
        && let (Some(kind), Some((min, max))) = (whole, bounds(shape))
    {
        out.push(Part {
            kind: kind.to_string(),
            min,
            max,
            points: vec![],
        });
    }
    out
}

/// A primitive of kind `kind` as a [`Part`] with bounds `min`, `max`.
fn part(kind: &str, prim: &BymlMap, min: [f32; 3], max: [f32; 3]) -> Part {
    Part {
        kind: kind.to_string(),
        min,
        max,
        points: (maps(prim, VERTICES).filter_map(xyz))
            .map(|q| moved(&offset(prim), q))
            .collect(),
    }
}

/// Each box, sphere, capsule or cylinder in a shape file's lists, as a
/// [`Part`] of its list's kind, with the material presets it names. Its
/// bounds are its own, or else its form's, turned and moved by its
/// offset: an invisible wall's box carries none of its own.
pub fn primitives(shape: &BymlMap) -> Vec<(Part, Vec<String>)> {
    let mut out = vec![];
    for (kind, list) in shape {
        let Ok(list) = list.as_array() else {
            continue;
        };
        for prim in list.iter().filter_map(|p| p.as_map().ok()) {
            let formed = || shaped(kind, prim).map(|f| f.bounds());
            if let Some((min, max)) = bounds(prim).or_else(formed) {
                let presets = array(prim, field::MATERIAL_PRESETS.get())
                    .filter_map(|m| m.as_string().ok().map(|s| s.to_string()))
                    .collect();
                out.push((part(kind, prim, min, max), presets));
            }
        }
    }
    out
}

/// One of Link's numbers at his age, from his game params, like his
/// height or his body's radius.
pub fn link_param(romfs: &Romfs, child: bool, key: &Name) -> Result<f32> {
    // The child's params are named for his actor, the adult's plain.
    let (who, param) = if child {
        (actor::PLAYER_CHILD, actor::PLAYER_CHILD.get())
    } else {
        (actor::PLAYER_ADULT, "Player")
    };
    let pack = ActorPack::load(romfs, who.get())?;
    let path = format!("Player/PlayerGameParam/{param}.game__player__PlayerGameParam.gyml");
    let params = pack.resolve(&path)?.with_context(|| format!("no {path}"))?;
    let key = key.get();
    let found = params.iter().find_map(|(_, v)| match v {
        Byml::Map(m) => m.get(key).cloned(),
        _ => None,
    });
    match params.get(key).cloned().or(found) {
        Some(Byml::Float(h)) => Ok(h),
        other => anyhow::bail!("{path}: {key} is {other:?}"),
    }
}

/// An actor's pack, its actor param and its physics' controller set.
pub struct Physics {
    pub pack: ActorPack,
    pub param: BymlMap,
    pub set: BymlMap,
}

/// `actor`'s [`Physics`], or `None` when it has no pack, no physics or no
/// controller set in its pack.
pub fn physics_of(romfs: &Romfs, actor: &str) -> Result<Option<Physics>> {
    if !romfs.root().join(pack_file(actor)).exists() {
        return Ok(None);
    }
    let pack = ActorPack::load(romfs, actor)?;
    let Some(param) = pack.actor_param()? else {
        return Ok(None);
    };
    let Some(physics) = follow(&pack, &param, PHYSICS.get())? else {
        return Ok(None);
    };
    let Some(set) = text(&physics, CONTROLLER_SET.get()) else {
        return Ok(None);
    };
    let set = pack.resolve(set)?;
    Ok(set.map(|set| Physics { pack, param, set }))
}

/// The file of the entry named `name` in the controller set's `list`.
pub fn entry<'a>(set: &'a BymlMap, list: &Name, name: &str) -> Option<&'a str> {
    maps(set, list.get())
        .find(|e| text(e, ENTRY_NAME) == Some(name))
        .and_then(|e| text(e, FILE.get()))
}

/// The shape of `actor`'s main rigid body, or `None` when it has no pack,
/// no physics, no main body, or a shape file from outside its pack.
pub fn shape_of(romfs: &Romfs, actor: &str) -> Result<Option<Shape>> {
    let Some(Physics { pack, param, set }) = physics_of(romfs, actor)? else {
        return Ok(None);
    };
    let cuts_mesh = component(&param, CUTS_MESH.get()).is_some();
    // The main alias names a rigid body, whose file names its shape.
    // Without aliases, as a pot's set has none, its first rigid body.
    // Without rigid bodies, as a static prop's set has none, its one shape.
    let main = maps(&set, ALIASES.get())
        .find(|a| text(a, ALIAS.get()) == Some(MAIN))
        .and_then(|m| text(m, RIGID_BODY.get()));
    let first = || maps(&set, RIGID_BODIES.get()).find_map(|b| text(b, ENTRY_NAME));
    let only = || match maps(&set, SHAPES.get()).collect::<Vec<_>>()[..] {
        [one] => text(one, ENTRY_NAME),
        _ => None,
    };
    let Some(name) = main.or_else(first).or_else(only) else {
        return Ok(None);
    };
    // A rigid body file shared from outside the pack isn't in the dump's
    // pack: its shape then goes by the body's own name.
    let body = match entry(&set, RIGID_BODIES, name) {
        Some(file) => pack.resolve(file)?,
        None => None,
    };
    let shape = body.as_ref().and_then(|b| text(b, BODY_SHAPE.get()));
    let Some(file) = entry(&set, SHAPES, shape.unwrap_or(name)) else {
        return Ok(None);
    };
    let Some(shape) = pack.resolve(file)? else {
        return Ok(None);
    };
    Ok(Some(Shape {
        parts: parts(&shape),
        cuts_mesh,
        collides: body.is_none_or(|b| text(&b, LAYER.get()).is_some()),
    }))
}

/// A part placed in the world: its footprint on the floor, a convex ring
/// of (x, z) counterclockwise seen from above, and the heights it spans.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Solid {
    pub name: String,
    pub hash: Option<u64>,
    pub ring: Vec<[f32; 2]>,
    pub low: f32,
    pub high: f32,
}

impl Solid {
    /// Whether (x, z) lies inside its footprint, its edge included.
    pub fn holds(&self, p: [f32; 2]) -> bool {
        inside(&self.ring, p)
    }

    /// Whether a circle `radius` round `p` overlaps its footprint: `p`
    /// inside it, or within `radius` of an edge.
    pub fn touches(&self, p: [f32; 2], radius: f32) -> bool {
        let ring = &self.ring;
        let near = |a: [f32; 2], b: [f32; 2]| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let len = d[0] * d[0] + d[1] * d[1];
            let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len.max(f32::EPSILON);
            let t = t.clamp(0.0, 1.0);
            (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t) <= radius
        };
        self.holds(p) || (0..ring.len()).any(|i| near(ring[i], ring[(i + 1) % ring.len()]))
    }

    /// The share of the way from `a` to `b` (each x, z) over its
    /// footprint, as the part from `t0` to `t1`: the line clipped by each
    /// edge of its convex ring in turn. `None` when it misses.
    pub fn over(&self, a: [f32; 2], b: [f32; 2]) -> Option<(f32, f32)> {
        let ring = &self.ring;
        if ring.len() < 3 {
            return None;
        }
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for i in 0..ring.len() {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            let (fa, fb) = (turn(p, q, a), turn(p, q, b));
            match (fa < 0.0, fb < 0.0) {
                (true, true) => return None,
                (true, false) => t0 = t0.max(fa / (fa - fb)),
                (false, true) => t1 = t1.min(fa / (fa - fb)),
                (false, false) => {}
            }
        }
        (t0 <= t1).then_some((t0, t1))
    }
}

/// Whether `p` lies inside the convex counterclockwise `ring`, its edge
/// included.
pub fn inside(ring: &[[f32; 2]], p: [f32; 2]) -> bool {
    ring.len() >= 3 && (0..ring.len()).all(|i| turn(ring[i], ring[(i + 1) % ring.len()], p) >= 0.0)
}

/// Whether `p` lies inside `ring`, any simple ring, convex or not: a ray
/// from `p` crosses its edges an odd number of times.
pub fn encloses(ring: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut odd = false;
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            odd = !odd;
        }
    }
    odd
}

/// A point inside `ring`: its corners' middle when that is, else the
/// middle of the first corner's triangle with its neighbours that is.
pub fn a_point_in(ring: &[[f32; 2]]) -> Option<[f32; 2]> {
    let n = ring.len();
    let middle = |ps: &[[f32; 2]]| {
        let k = ps.len() as f32;
        [0, 1].map(|i| ps.iter().map(|p| p[i]).sum::<f32>() / k)
    };
    let corners = (0..n).map(|i| middle(&[ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]]));
    (n >= 3)
        .then(|| std::iter::once(middle(ring)).chain(corners))
        .into_iter()
        .flatten()
        .find(|&p| encloses(ring, p))
}

/// The rotation by `Rotate` angles X, Y, Z, in radians: about X first,
/// then Y, then Z, each counterclockwise looking down its axis.
pub fn rotation([x, y, z]: [f32; 3]) -> [[f32; 3]; 3] {
    let (sx, cx) = x.sin_cos();
    let (sy, cy) = y.sin_cos();
    let (sz, cz) = z.sin_cos();
    [
        [cy * cz, sx * sy * cz - cx * sz, cx * sy * cz + sx * sz],
        [cy * sz, sx * sy * sz + cx * cz, cx * sy * sz - sx * cz],
        [-sy, sx * cy, cx * cy],
    ]
}

/// `p` in the actor's space moved to the world by `pose`: scaled, turned,
/// then moved.
pub fn place(p: [f32; 3], pose: &Pose) -> [f32; 3] {
    let r = rotation(pose.rotate);
    let s: [f32; 3] = std::array::from_fn(|i| p[i] * pose.scale[i]);
    std::array::from_fn(|i| pose.at[i] + r[i][0] * s[0] + r[i][1] * s[1] + r[i][2] * s[2])
}

/// One primitive of an actor's shapes a hookshot's tip sticks in, in
/// the actor's space: its form, turned and moved by its offset.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    turn: [[f32; 3]; 3],
    at: [f32; 3],
    form: Form,
}

#[derive(Clone, Debug, PartialEq)]
enum Form {
    Box {
        center: [f32; 3],
        half: [f32; 3],
    },
    Sphere {
        center: [f32; 3],
        radius: f32,
    },
    /// A capsule round the segment from `a` to `b`, or with `flat` a
    /// cylinder along it.
    Round {
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
        flat: bool,
    },
}

impl Form {
    /// Its nearest point to `q`, in its own space.
    fn nearest(&self, q: [f32; 3]) -> [f32; 3] {
        match *self {
            Form::Box { center, half } => {
                std::array::from_fn(|i| q[i].clamp(center[i] - half[i], center[i] + half[i]))
            }
            Form::Sphere { center, radius } => toward(center, q, radius),
            Form::Round { a, b, radius, flat } => {
                let d: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
                let along = dot(sub(q, a), d) / dot(d, d).max(f32::EPSILON);
                let t = along.clamp(0.0, 1.0);
                let axis = std::array::from_fn(|i| a[i] + d[i] * t);
                match flat {
                    // Out from the axis at its own height, then capped.
                    true => {
                        let level = std::array::from_fn(|i| a[i] + d[i] * along);
                        let out = toward(level, q, radius);
                        std::array::from_fn(|i| out[i] - level[i] + axis[i])
                    }
                    false => toward(axis, q, radius),
                }
            }
        }
    }

    /// Points it spans from, each with how far it stands out past them.
    fn hull(&self) -> Vec<([f32; 3], f32)> {
        match *self {
            Form::Box { center, half } => (0..8)
                .map(|c| {
                    let sign = |i: usize| if c >> i & 1 == 0 { -1.0 } else { 1.0 };
                    (std::array::from_fn(|i| center[i] + sign(i) * half[i]), 0.0)
                })
                .collect(),
            Form::Sphere { center, radius } => vec![(center, radius)],
            Form::Round { a, b, radius, .. } => vec![(a, radius), (b, radius)],
        }
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

/// `q` when it's within `radius` of `from`, else the point that far from
/// `from` toward it.
fn toward(from: [f32; 3], q: [f32; 3], radius: f32) -> [f32; 3] {
    let v = sub(q, from);
    let k = (radius / length(v).max(f32::EPSILON)).min(1.0);
    std::array::from_fn(|i| from[i] + v[i] * k)
}

impl Face {
    /// The lowest and highest corner it spans, in the actor's space.
    fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (q, pad) in self.form.hull() {
            for c in 0..8 {
                let sign = |i: usize| if c >> i & 1 == 0 { -pad } else { pad };
                let p = self.actor(std::array::from_fn(|i| q[i] + sign(i)));
                for i in 0..3 {
                    min[i] = min[i].min(p[i]);
                    max[i] = max[i].max(p[i]);
                }
            }
        }
        (min, max)
    }

    /// `q`, in the actor's space, in the face's own.
    fn own(&self, q: [f32; 3]) -> [f32; 3] {
        let v = sub(q, self.at);
        std::array::from_fn(|i| (0..3).map(|j| self.turn[j][i] * v[j]).sum())
    }

    /// `q`, in the face's space, in the actor's.
    fn actor(&self, q: [f32; 3]) -> [f32; 3] {
        moved(&(self.turn, self.at), q)
    }
}

/// Every primitive in `actor`'s shape files a hookshot's tip sticks in
/// (a convex hull as the box round it):
/// all its pack's shapes, not just its main body's, since Pierre's own
/// body stands beside the physics he shares with other scarecrows. Empty
/// with no pack, or none that sticks.
pub fn hook_faces(romfs: &Romfs, actor: &str) -> Result<Vec<Face>> {
    if !romfs.root().join(pack_file(actor)).exists() {
        return Ok(vec![]);
    }
    let pack = ActorPack::load(romfs, actor)?;
    let mut out = vec![];
    for file in pack.files().iter().filter(|f| f.starts_with(SHAPE_PARAMS)) {
        let Some(shape) = pack.resolve(&file.replace(".bgyml", ".gyml"))? else {
            continue;
        };
        for kind in [
            BOX,
            POLYTOPE,
            field::SPHERE.get(),
            field::CAPSULE.get(),
            field::CYLINDER.get(),
        ] {
            out.extend(maps(&shape, kind).filter_map(|prim| face(kind, prim)));
        }
    }
    Ok(out)
}

/// Every material preset `actor`'s shape files name, on any primitive
/// (a box, a height field): poison water's, a bog's. Empty with no pack.
pub fn materials(romfs: &Romfs, actor: &str) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    if !romfs.root().join(pack_file(actor)).exists() {
        return Ok(out);
    }
    let pack = ActorPack::load(romfs, actor)?;
    for file in pack.files().iter().filter(|f| f.starts_with(SHAPE_PARAMS)) {
        if let Some(shape) = pack.resolve(&file.replace(".bgyml", ".gyml"))? {
            presets(&Byml::Map(shape), &mut out);
        }
    }
    Ok(out)
}

/// The material presets anywhere in `doc`, into `out`.
fn presets(doc: &Byml, out: &mut BTreeSet<String>) {
    match doc {
        Byml::Map(map) => {
            for (key, value) in map.iter() {
                if key.as_str() == field::MATERIAL_PRESETS.get() {
                    out.extend(
                        (value.as_array().into_iter().flatten()).filter_map(|m| match m {
                            Byml::String(s) => Some(s.to_string()),
                            _ => None,
                        }),
                    );
                } else {
                    presets(value, out);
                }
            }
        }
        Byml::Array(items) => items.iter().for_each(|v| presets(v, out)),
        _ => {}
    }
}

/// The shape files in a pack.
const SHAPE_PARAMS: &str = "Phive/ShapeParam/";

/// A primitive of kind `kind` as a [`Face`], when it sticks.
fn face(kind: &str, prim: &BymlMap) -> Option<Face> {
    let sticks = array(prim, field::MATERIAL_PRESETS.get())
        .any(|m| matches!(m, Byml::String(s) if s.as_str() == field::WALL_STICK_HOOKSHOT.get()));
    if !sticks {
        return None;
    }
    shaped(kind, prim)
}

/// A box, sphere, capsule or cylinder primitive as a [`Face`]: its form,
/// turned and moved by its offset.
fn shaped(kind: &str, prim: &BymlMap) -> Option<Face> {
    let (turn, at) = offset(prim);
    let center = || point(prim, field::CENTER.get());
    let radius = || number(prim, field::RADIUS.get());
    let round = |flat| {
        Some(Form::Round {
            a: point(prim, field::CENTER_A.get())?,
            b: point(prim, field::CENTER_B.get())?,
            radius: radius()?,
            flat,
        })
    };
    let form = match kind {
        BOX => Form::Box {
            center: center()?,
            half: point(prim, field::HALF_EXTENTS.get())?,
        },
        k if k == field::SPHERE.get() => Form::Sphere {
            center: center()?,
            radius: radius()?,
        },
        k if k == field::CAPSULE.get() => round(false)?,
        k if k == field::CYLINDER.get() => round(true)?,
        // A convex hull as the box round its corners: a chest's lid and
        // sides are hulls.
        POLYTOPE => {
            let (min, max) = (maps(prim, VERTICES).filter_map(xyz)).fold(
                ([f32::MAX; 3], [f32::MIN; 3]),
                |(lo, hi), q| {
                    let at = |f: fn(f32, f32) -> f32, a: [f32; 3]| {
                        std::array::from_fn(|i| f(a[i], q[i]))
                    };
                    (at(f32::min, lo), at(f32::max, hi))
                },
            );
            (min[0] <= max[0]).then_some(())?;
            Form::Box {
                center: std::array::from_fn(|i| (min[i] + max[i]) / 2.0),
                half: std::array::from_fn(|i| (max[i] - min[i]) / 2.0),
            }
        }
        // A Havok mesh has no form here.
        _ => return None,
    };
    Some(Face { turn, at, form })
}

/// A primitive's offset within its actor: its turn, then where it moves.
fn offset(prim: &BymlMap) -> ([[f32; 3]; 3], [f32; 3]) {
    let zero = [0.0; 3];
    let degrees = point(prim, field::OFFSET_ROTATION.get()).unwrap_or(zero);
    let at = point(prim, field::OFFSET_TRANSLATION.get()).unwrap_or(zero);
    (rotation(degrees.map(f32::to_radians)), at)
}

/// `q`, in a primitive's space, in its actor's, by the primitive's offset.
fn moved((turn, at): &([[f32; 3]; 3], [f32; 3]), q: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| at[i] + dot(turn[i], q))
}

fn number(map: &BymlMap, key: &str) -> Option<f32> {
    match map.get(key)? {
        Byml::Float(f) => Some(*f),
        Byml::Double(f) => Some(*f as f32),
        Byml::I32(i) => Some(*i as f32),
        _ => None,
    }
}

/// How far `p` stands from the nearest point of `faces` placed by `pose`.
/// None with no faces.
pub fn distance(faces: &[Face], pose: &Pose, p: [f32; 3]) -> Option<f32> {
    let r = rotation(pose.rotate);
    let off = sub(p, pose.at);
    // Into the actor's space: turned back (the transpose), then unscaled.
    let local: [f32; 3] =
        std::array::from_fn(|i| (0..3).map(|j| r[j][i] * off[j]).sum::<f32>() / pose.scale[i]);
    (faces.iter())
        .map(|f| length(sub(place(f.actor(f.form.nearest(f.own(local))), pose), p)))
        .min_by(f32::total_cmp)
}

/// The center of the box round `faces` placed by `pose`, none with no
/// faces.
pub fn center(faces: &[Face], pose: &Pose) -> Option<[f32; 3]> {
    let (lo, hi) = (faces.iter().map(Face::bounds)).reduce(|(lo, hi), (l, h)| {
        (
            std::array::from_fn(|i| lo[i].min(l[i])),
            std::array::from_fn(|i| hi[i].max(h[i])),
        )
    })?;
    Some(place(std::array::from_fn(|i| (lo[i] + hi[i]) / 2.0), pose))
}

/// How far the furthest point of `faces` placed by `pose` stands from
/// `at`, in m: 0 with no faces.
pub fn spread(faces: &[Face], pose: &Pose, at: [f32; 3]) -> f32 {
    let scale = pose.scale.into_iter().fold(0.0, f32::max);
    (faces.iter())
        .flat_map(|f| {
            f.form
                .hull()
                .into_iter()
                .map(move |(q, pad)| (f.actor(q), pad))
        })
        .map(|(q, pad)| length(sub(place(q, pose), at)) + pad * scale)
        .fold(0.0, f32::max)
}

/// How near two corners of a footprint are to be one, in m.
const SAME: f32 = 0.01;
/// How little a footprint's corner may turn and still be one: twice the
/// area it adds, in square m.
const STRAIGHT: f32 = 1e-4;

/// Twice the signed area of a, b, c: positive when they turn
/// counterclockwise.
pub fn turn(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// The convex hull of `points`, counterclockwise, with no two corners
/// `SAME` and none `STRAIGHT`.
pub fn hull(points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    let mut points = points
        .into_iter()
        .fold(vec![], |mut kept: Vec<[f32; 2]>, p| {
            if kept
                .iter()
                .all(|q| (p[0] - q[0]).hypot(p[1] - q[1]) >= SAME)
            {
                kept.push(p);
            }
            kept
        });
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    if points.len() < 3 {
        return points;
    }
    // Andrew's monotone chain: the lower side left to right, then the
    // upper side back.
    let mut ring: Vec<[f32; 2]> = vec![];
    let backward: Vec<[f32; 2]> = points.iter().rev().copied().collect();
    for side in [&points, &backward] {
        let start = ring.len();
        for &p in side {
            while ring.len() >= start + 2
                && turn(ring[ring.len() - 2], ring[ring.len() - 1], p) <= STRAIGHT
            {
                ring.pop();
            }
            ring.push(p);
        }
        ring.pop();
    }
    ring
}

/// `part` of the placement `placed`, in the world.
pub fn solid(part: &Part, placed: &Placement) -> Solid {
    let corners = (0..8).map(|i| {
        let pick = |axis: usize| match i >> axis & 1 {
            0 => part.min[axis],
            _ => part.max[axis],
        };
        place([pick(0), pick(1), pick(2)], &placed.pose)
    });
    let corners: Vec<[f32; 3]> = corners.collect();
    let heights = corners.iter().map(|c| c[1]);
    Solid {
        name: placed.name.clone(),
        hash: placed.hash,
        ring: hull(corners.iter().map(|c| [c[0], c[2]]).collect()),
        low: heights.clone().fold(f32::MAX, f32::min),
        high: heights.fold(f32::MIN, f32::max),
    }
}

/// `part` placed in the world as tight as its shape file says: a
/// polytope's corners' footprint, else its bounds' ([`solid`]).
pub fn tight(part: &Part, placed: &Placement) -> Solid {
    if part.points.is_empty() {
        return solid(part, placed);
    }
    let corners: Vec<[f32; 3]> = part
        .points
        .iter()
        .map(|&p| place(p, &placed.pose))
        .collect();
    let heights = corners.iter().map(|c| c[1]);
    Solid {
        name: placed.name.clone(),
        hash: placed.hash,
        ring: hull(corners.iter().map(|c| [c[0], c[2]]).collect()),
        low: heights.clone().fold(f32::MAX, f32::min),
        high: heights.fold(f32::MIN, f32::max),
    }
}

/// The placements of `placed` Link pushes through: an actor whose physics
/// is an elastic body, like Jabu-Jabu's flesh gates. The navmesh is cut
/// under them, so the graph links them as doors.
pub fn soft(romfs: &Romfs, placed: &[Placement]) -> Result<Vec<Placement>> {
    let mut elastic: HashMap<&str, bool> = HashMap::new();
    let mut out = vec![];
    for p in placed {
        let soft = cached(&mut elastic, &p.name, || {
            Ok(physics_of(romfs, &p.name)?.is_some_and(|ph| {
                text(&ph.set, EXTENSION.get()).is_some_and(|path| path.contains(ELASTIC))
            }))
        })?;
        if *soft {
            out.push(p.clone());
        }
    }
    Ok(out)
}

/// Every collision part of `placed`, mesh-cutting or not: what a path
/// through it meets.
pub fn parts_of(romfs: &Romfs, placed: &Placement) -> Result<Vec<Solid>> {
    Ok((shape_of(romfs, &placed.name)?.into_iter())
        .flat_map(|shape| {
            shape
                .parts
                .into_iter()
                .map(|part| solid(&part, placed))
                .collect::<Vec<_>>()
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::known::actor;

    /// An L-shaped ring holds its arm and its corner, not the notch
    /// between them, and offers a point inside it.
    #[test]
    fn a_ring_that_isnt_convex_holds_its_arms_alone() {
        let l = [
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 1.0],
            [1.0, 1.0],
            [1.0, 4.0],
            [0.0, 4.0],
        ];
        assert!(encloses(&l, [3.0, 0.5]) && encloses(&l, [0.5, 3.0]));
        assert!(!encloses(&l, [3.0, 3.0]) && !encloses(&l, [5.0, 0.5]));
        assert!(a_point_in(&l).is_some_and(|p| encloses(&l, p)));
        assert_eq!(a_point_in(&l[..2]), None);
    }

    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3
    }

    fn placed(at: [f32; 3], rotate: [f32; 3], scale: [f32; 3]) -> Placement {
        Placement {
            name: "FakeCrate".into(),
            hash: Some(1),
            label: None,
            pose: Pose { at, rotate, scale },
            presence: None,
        }
    }

    #[test]
    fn a_hull_keeps_the_outer_corners_counterclockwise() {
        let ring = hull(vec![
            [0.0, 0.0],
            [2.0, 0.0],
            [1.0, 0.5],
            [2.0, 1.0],
            [0.0, 1.0],
            [2.004, 1.0],
            [1.0, 0.0],
        ]);
        assert_eq!(ring.len(), 4, "{ring:?}");
        for i in 0..4 {
            assert!(turn(ring[i], ring[(i + 1) % 4], ring[(i + 2) % 4]) > 0.0);
        }
        assert!(inside(&ring, [1.0, 0.5]) && !inside(&ring, [2.5, 0.5]));
    }

    #[test]
    fn a_part_is_scaled_turned_and_moved_into_the_world() {
        // A box 2 m along its x and 1 m along its z, 1 m tall, doubled
        // across its x, turned a quarter about y: its x lies along -z.
        let part = Part {
            kind: "Box".into(),
            min: [-1.0, 0.0, -0.5],
            max: [1.0, 1.0, 0.5],
            points: vec![],
        };
        let s = solid(
            &part,
            &placed([10.0, 5.0, 20.0], [0.0, FRAC_PI_2, 0.0], [2.0, 1.0, 1.0]),
        );
        assert_eq!(s.ring.len(), 4, "{:?}", s.ring);
        for corner in [[9.5, 18.0], [10.5, 18.0], [10.5, 22.0], [9.5, 22.0]] {
            assert!(
                s.ring.iter().any(|&c| near(c, corner)),
                "{corner:?} {:?}",
                s.ring
            );
        }
        assert!((s.low - 5.0).abs() < 1e-4 && (s.high - 6.0).abs() < 1e-4);
        assert!(s.holds([10.0, 21.5]) && !s.holds([11.0, 20.0]));
    }

    /// A small chest's body: one polytope, 0.73 by 0.57 m and 0.38 m tall,
    /// standing on its origin, and its pack cuts the mesh round it.
    #[test]
    fn a_chest_reads_to_the_bounds_of_its_body() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let shape = shape_of(&romfs, actor::OBJ_T_BOX_A_01).unwrap().unwrap();
        assert!(shape.cuts_mesh);
        let [part] = &shape.parts[..] else {
            panic!("{shape:?}");
        };
        assert_eq!(part.kind, "Polytope");
        let want = ([-0.364, 0.0, -0.283], [0.364, 0.378, 0.283]);
        for i in 0..3 {
            assert!((part.min[i] - want.0[i]).abs() < 1e-3, "{part:?}");
            assert!((part.max[i] - want.1[i]).abs() < 1e-3, "{part:?}");
        }
    }
}

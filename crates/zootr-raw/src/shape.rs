//! What a placed actor is solid as: its controller set's main rigid body
//! names a shape of primitives (a box, a sphere, a capsule, a polytope),
//! each with its bounds in the actor's space.

use std::collections::BTreeSet;

use anyhow::Result;
use ounce_formats::{Byml, BymlMap};
use ounce_romfs::{ActorPack, Romfs, pack_file};

use crate::form::{VERTICES, moved, offset, point, shaped, xyz};
use crate::key::{Field, Key};
use crate::params::component;
use crate::physics::{
    BODY_SHAPE, ENTRY_NAME, Physics, RIGID_BODIES, SHAPES, array, entry, maps, physics_of,
};

/// The part of an actor's params that cuts the navmesh round it.
const CUTS_MESH: Key = Key(0xa91e_ded9_9d17_65ad);
/// A set's aliases, each with the rigid body it names.
const ALIASES: Key = Key(0x8da1_1d9e_ec32_6918);
const ALIAS: Key = Key(0x131b_58ca_b190_f8d0);
const RIGID_BODY: Key = Key(0xff69_27ec_3b3d_cf4b);
/// The collision layer a body is on.
const LAYER: Key = Key(0xb4bb_2417_d7f5_3d65);
/// The bounds a primitive carries.
const BOUNDS: Key = Key(0x0834_6f5f_ea09_9c03);
/// The material presets a primitive names.
const PRESETS: Key = Key(0x1b24_6582_4756_6eb4);

/// The alias of the rigid body the actor stands as.
const MAIN: &str = "Main";
const MIN: &str = "Min";
const MAX: &str = "Max";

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

/// The bounds a map carries under `AutoCalc`, when they hold any space.
pub fn bounds(map: &BymlMap) -> Option<([f32; 3], [f32; 3])> {
    let bounds = BOUNDS.find(map)?.as_map().ok()?;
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
                let presets = array(prim, PRESETS)
                    .filter_map(|m| m.as_string().ok().map(|s| s.to_string()))
                    .collect();
                out.push((part(kind, prim, min, max), presets));
            }
        }
    }
    out
}

/// The shape of `actor`'s main rigid body, or `None` when it has no pack,
/// no physics, no main body, or a shape file from outside its pack.
pub fn shape_of(romfs: &Romfs, actor: &str) -> Result<Option<Shape>> {
    let Some(Physics { pack, param, set }) = physics_of(romfs, actor)? else {
        return Ok(None);
    };
    let cuts_mesh = component(&param, CUTS_MESH).is_some();
    // The main alias names a rigid body, whose file names its shape.
    // Without aliases, its first rigid body. Without rigid bodies, its one
    // shape.
    let main = maps(&set, ALIASES)
        .find(|a| ALIAS.text(a) == Some(MAIN))
        .and_then(|m| RIGID_BODY.text(m));
    let first = || maps(&set, RIGID_BODIES).find_map(|b| ENTRY_NAME.text(b));
    let only = || match maps(&set, SHAPES).collect::<Vec<_>>()[..] {
        [one] => ENTRY_NAME.text(one),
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
    let shape = body.as_ref().and_then(|b| BODY_SHAPE.text(b));
    let Some(file) = entry(&set, SHAPES, shape.unwrap_or(name)) else {
        return Ok(None);
    };
    let Some(shape) = pack.resolve(file)? else {
        return Ok(None);
    };
    Ok(Some(Shape {
        parts: parts(&shape),
        cuts_mesh,
        collides: body.is_none_or(|b| LAYER.text(&b).is_some()),
    }))
}

/// The shape files in a pack.
const SHAPE_PARAMS: &str = "Phive/ShapeParam/";

/// Each of `actor`'s shape files, none with no pack.
pub fn shape_files(romfs: &Romfs, actor: &str) -> Result<Vec<BymlMap>> {
    let mut out = vec![];
    if !romfs.root().join(pack_file(actor)).exists() {
        return Ok(out);
    }
    let pack = ActorPack::load(romfs, actor)?;
    for file in pack.files().iter().filter(|f| f.starts_with(SHAPE_PARAMS)) {
        out.extend(pack.resolve(&file.replace(".bgyml", ".gyml"))?);
    }
    Ok(out)
}

/// Every material preset `actor`'s shape files name, on any primitive
/// (a box, a height field). Empty with no pack.
pub fn materials(romfs: &Romfs, actor: &str) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    for shape in shape_files(romfs, actor)? {
        presets(&Byml::Map(shape), &mut out);
    }
    Ok(out)
}

/// The material presets anywhere in `doc`, into `out`.
fn presets(doc: &Byml, out: &mut BTreeSet<String>) {
    match doc {
        Byml::Map(map) => {
            for (key, value) in map.iter() {
                if PRESETS.is(key) {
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

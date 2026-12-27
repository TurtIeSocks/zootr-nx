//! A boss or a person made as small as a pickup, for the soul that shows
//! them. The pose its actor plays and the bones it hides are baked into a
//! copy of the model, shrunk and stood on its origin. The animations a
//! soul's copy plays (the small key's and the items' own) set the two root
//! bones by name: the root spins, and the skeleton root under it takes the
//! key's tilt and size. So the copy's root rests unmoved and unturned, its
//! place moved into the bones under it, and it spins what it shows about its
//! middle as a key spins. Its skeleton root is renamed, so the key's tilt
//! moves nothing.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::{bounds, corners};
use ounce_formats::{
    Base, Parts, Shape, Skeleton, apply, attribute, attributes, bases, bound_shape, cut,
    hide_shape, invert, materials, posed_vertices, rename_keeping, rename_whole, repose,
    scale_points, shapes_of, skeleton, triangles,
};
use ounce_romfs::{ModBuilder, Romfs};

use crate::known::{Name, field};
use crate::paths::model_path;
use crate::shown::{Anim, Shown};

/// How long a small one's longest side is, in metres: a little taller than
/// a small key.
pub(crate) const SIZE: f32 = 0.6;

/// What the skeleton root's name says in place of the root's: a word of the
/// same length.
pub(crate) const SOUL: &str = "Soul";

/// The most vertices a head draws. At a pickup's size, more don't show.
const MOST: usize = 10_000;

/// A small model: its name and bytes, and the dump's file it was made from.
pub(crate) struct Small {
    pub name: String,
    pub data: Vec<u8>,
    pub like: String,
}

impl Small {
    /// Writes it, and gives its name.
    pub fn write(self, builder: &mut ModBuilder) -> Result<String> {
        builder.add(&model_path(&self.name), &self.data, &self.like)?;
        Ok(self.name)
    }
}

/// The part of a model a face is: what hangs on the bone `on`, less what
/// hangs on the bones `loose`.
pub(crate) struct Face<'a> {
    pub on: &'a Name,
    pub loose: &'a [&'a Name],
}

/// What `shown` shows, small, as `name`, which is as long as its model's:
/// all of it, or its `face` alone. Its root is turned by `turn`, in radians.
pub(crate) fn small(
    romfs: &Romfs,
    shown: &Shown,
    name: String,
    face: Option<Face>,
    turn: Option<[f32; 4]>,
) -> Result<Small> {
    // A name of its own goes over the project's, which the model has too.
    ensure!(
        name == shown.project || shown.project == shown.fmdb,
        "{}: a model in another project",
        shown.fmdb
    );
    let like = shown.model();
    let mut data = romfs.read(&like)?;
    let cut_down = face.is_some();
    if let Some(face) = face {
        data = only(&data, &face).with_context(|| format!("{}'s face", shown.fmdb))?;
    }
    let read = |path: &str| romfs.read(path);
    let skel = skeleton(&data)?;
    let mut moved: BTreeMap<String, Base> = BTreeMap::new();
    for v in shown.variations.iter().filter(|v| v.kind == Anim::Pose) {
        let posed = bases(&read(&v.archive())?, &v.anim)?;
        moved.extend(posed.with_context(|| format!("no {} in {}", v.anim, v.archive()))?);
    }
    if let Some(turn) = turn {
        let root = moved.entry(field::SKL_ROOT.get().to_owned()).or_default();
        root.rotate = Some(turn);
    }
    let parts = skel.posed_parts(|bone| moved.get(bone).copied());
    let hidden = shown.hidden(&read)?;
    let shapes = shapes_of(&data)?;
    let mut drawn: BTreeSet<&str> = BTreeSet::new();
    for s in &shapes {
        let hides = skel.names.get(s.bone).is_some_and(|b| hidden.contains(b));
        if !hides && !triangles(&data, &s.name)?.is_empty() {
            drawn.insert(&s.name);
        }
    }
    let world = skel.placed(&parts);
    let mut points = Vec::new();
    for shape in &drawn {
        // Not the coarser levels' own vertices, which stand a little off.
        let at = posed_vertices(&data, &skel, shape, &world)?;
        points.extend(triangles(&data, shape)?.into_iter().map(|i| at[i]));
    }
    let (lo, hi) = bounds(points);
    let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
    ensure!(longest > 0.0, "{}: nothing drawn", shown.fmdb);
    let by = SIZE / longest;
    // Centred over the origin, standing on it.
    let offset = [
        -(lo[0] + hi[0]) / 2.0 * by,
        -lo[1] * by,
        -(lo[2] + hi[2]) / 2.0 * by,
    ];
    let rest: Vec<_> = (parts.iter().zip(&skel.parents))
        .map(|(part, parent)| {
            let mut part = *part;
            let moved = if parent.is_none() { offset } else { [0.0; 3] };
            for (t, m) in part.translate.iter_mut().zip(moved) {
                *t = *t * by + m;
            }
            part
        })
        .collect();
    let rest = rooted(&skel, &shapes, rest)?;
    let mut out = repose(&data, &rest, by)?;
    let every: BTreeSet<&str> = shapes.iter().map(|s| s.name.as_str()).collect();
    for shape in every {
        for points in ["_p0".to_owned()]
            .into_iter()
            .chain(pivots(&data, shape, longest)?)
        {
            scale_points(&mut out, shape, &points, by)?;
        }
        if !drawn.contains(shape) {
            hide_shape(&mut out, shape)?;
        }
    }
    if cut_down {
        // A head comes down from a neck's height, out of its body's bounds.
        let stands = corners(
            std::array::from_fn(|k| lo[k] * by + offset[k]),
            std::array::from_fn(|k| hi[k] * by + offset[k]),
        );
        let world = skel.placed(&rest);
        for s in shapes.iter().filter(|s| drawn.contains(s.name.as_str())) {
            // From the shape's bone, and from the model.
            let bone = invert(world.get(s.bone).context("a bone past the skeleton")?)?;
            let mut held = stands.to_vec();
            held.extend(stands.iter().map(|&p| apply(&bone, p, 1.0)));
            bound_shape(&mut out, &s.name, &held)?;
        }
    }
    let skl = field::SKL_ROOT.get();
    out = rename_whole(&out, skl, &skl.replace(field::ROOT.get(), SOUL))?;
    // The model's own textures stay its own: the copy draws with them.
    let textures: BTreeSet<String> = (materials(&data)?.into_iter())
        .flat_map(|m| m.textures)
        .filter(|t| t.contains(&shown.project))
        .collect();
    let kept: Vec<&str> = textures.iter().map(String::as_str).collect();
    let data = rename_keeping(&out, &shown.project, &name, &kept)?;
    Ok(Small { name, data, like })
}

/// `data` cut down to its `face`.
fn only(data: &[u8], face: &Face) -> Result<Vec<u8>> {
    let skel = skeleton(data)?;
    let find = |bone: &Name| {
        let at = skel.bone(bone.get());
        at.with_context(|| format!("no bone {bone}"))
    };
    let top = find(face.on)?;
    let loose = face
        .loose
        .iter()
        .map(|b| find(b))
        .collect::<Result<Vec<_>>>()?;
    let on: BTreeSet<&str> = (0..skel.names.len())
        .filter(|&b| {
            let up = || std::iter::successors(Some(b), |&b| skel.parents[b]);
            up().any(|b| b == top) && !up().any(|b| loose.contains(&b))
        })
        .map(|b| skel.names[b].as_str())
        .collect();
    cut(data, MOST, |skin| {
        let on: f32 = (skin.iter())
            .filter(|(bone, _)| on.contains(bone.as_str()))
            .map(|(_, weight)| weight)
            .sum();
        on > 0.5
    })
}

/// `rest` with `Root`'s place moved into the bones under it, so `Root`
/// rests unmoved, unturned and at its size: where a spin's first frame
/// sets it. Each bone keeps its place in the model. `Root` carries no
/// shape, so nothing drawn moves.
fn rooted(skel: &Skeleton, shapes: &[Shape], mut rest: Vec<Parts>) -> Result<Vec<Parts>> {
    let root = skel.bone(field::ROOT.get()).context("no Root")?;
    ensure!(skel.parents[root].is_none(), "Root has a parent");
    ensure!(
        !skel.matrices.contains(&root) && !shapes.iter().any(|s| s.skin == 0 && s.bone == root),
        "Root carries a shape"
    );
    let top = rest[root];
    ensure!(top.scale == [1.0; 3], "Root is sized {:?}", top.scale);
    let turned = |v: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|row| (0..3).map(|k| top.turn[row][k] * v[k]).sum())
    };
    for b in (0..rest.len()).filter(|&b| skel.parents[b] == Some(root)) {
        let part = &mut rest[b];
        let moved = turned(part.translate);
        part.translate = std::array::from_fn(|k| moved[k] + top.translate[k]);
        part.turn = std::array::from_fn(|row| {
            std::array::from_fn(|col| (0..3).map(|k| top.turn[row][k] * part.turn[k][col]).sum())
        });
    }
    rest[root] = Parts {
        scale: [1.0; 3],
        turn: std::array::from_fn(|row| std::array::from_fn(|col| f32::from(row == col))),
        translate: [0.0; 3],
    };
    Ok(rest)
}

/// How near its vertex, on average, a pivot lies: a share of the model's
/// size.
const PIVOT: f32 = 0.05;

/// The float color attributes of shape `shape` that hold points in the
/// model's space, as `_p0` does: a pivot its shader turns each vertex
/// about. Volvagia's flames have one, and drew at her full size about a
/// mini whose vertices shrank. Each lies on average within [`PIVOT`] of
/// `size` from its vertex (about 1% for hers); a length or a scale kept
/// the same way lies far off (80% and more).
pub(crate) fn pivots(data: &[u8], shape: &str, size: f32) -> Result<Vec<String>> {
    let positions = attribute(data, shape, "_p0")?;
    let mut out = Vec::new();
    for a in attributes(data, shape)? {
        if !a.name.starts_with("_c") || a.format & 0xff != FLOAT {
            continue;
        }
        let points = attribute(data, shape, &a.name)?;
        let gap: f32 = (positions.iter().zip(&points))
            .map(|(p, c)| (0..3).map(|k| (p[k] - c[k]).powi(2)).sum::<f32>().sqrt())
            .sum();
        if gap / (positions.len() as f32) < PIVOT * size {
            out.push(a.name);
        }
    }
    Ok(out)
}

/// The low byte of a vertex attribute's format that says its values are
/// floats.
const FLOAT: u32 = 5;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Each drawn vertex of `data` where the game draws it with `Root`
    /// turned `spin` radians about up and the other bones at rest, a skin
    /// through the file's binds.
    fn drawn(data: &[u8], spin: f32) -> Vec<(String, Vec<[f32; 3]>, Vec<usize>)> {
        let skel = skeleton(data).unwrap();
        let root = skel.bone(field::ROOT.get()).unwrap();
        let (sin, cos) = spin.sin_cos();
        let mut parts = skel.parts.clone();
        parts[root].turn = [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]];
        let world = skel.placed(&parts);
        (shapes_of(data).unwrap().into_iter())
            .map(|s| {
                let at = posed_vertices(data, &skel, &s.name, &world).unwrap();
                let tris = ounce_formats::triangles(data, &s.name).unwrap();
                (s.name, at, tris)
            })
            .filter(|(_, _, tris)| !tris.is_empty())
            .collect()
    }

    /// The corners of what `data` draws with `Root` turned `spin`.
    fn corners(data: &[u8], spin: f32) -> ([f32; 3], [f32; 3]) {
        let drawn = drawn(data, spin);
        bounds((drawn.iter()).flat_map(|(_, at, tris)| tris.iter().map(|&i| at[i])))
    }

    /// The spin a pickup plays turns the root about up, and the skeleton
    /// root takes the key's tilt. A small one keeps its root, resting unmoved
    /// and unturned, and turns about its middle with it, standing where it
    /// stood. The skeleton root is renamed, so the tilt moves nothing.
    pub(crate) fn assert_stands(data: &[u8]) {
        let skel = skeleton(data).unwrap();
        assert!(!skel.names.iter().any(|b| b == field::SKL_ROOT.get()));
        let root = skel.bone(field::ROOT.get()).unwrap();
        let rest = skel.parts[root];
        assert_eq!(skel.parents[root], None);
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let unmoved = ([1.0; 3], identity, [0.0; 3]);
        assert_eq!((rest.scale, rest.turn, rest.translate), unmoved);

        let (lo, hi) = corners(data, 0.0);
        let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(longest, SIZE) && near(lo[1], 0.0), "{lo:?}..{hi:?}");
        assert!(near(lo[0], -hi[0]) && near(lo[2], -hi[2]), "{lo:?}..{hi:?}");

        // Turned about the middle, it stays as tall and within the circle
        // the rest's corners reach.
        let reach = lo[0].hypot(lo[2]) + 0.01;
        let (l, h) = corners(data, 0.7);
        for (a, b) in [(l[0], h[0]), (l[2], h[2])] {
            assert!(a >= -reach && b <= reach, "{l:?}..{h:?}");
        }
        assert!((l[1] - lo[1]).abs() < 0.001 && (h[1] - hi[1]).abs() < 0.001);
    }
}

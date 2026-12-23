//! One primitive of a shape file as a form in space, and how far a point
//! stands from some.

use ounce_formats::vec3::{dot, length, sub};
use ounce_formats::{Byml, BymlMap};

use crate::key::{Field, Key};
use crate::physics::maps;
use crate::pose::{Pose, place, rotation};

/// The other kinds' lists.
const SPHERE: Key = Key(0x6e9e_c2fc_72e7_f158);
const CAPSULE: Key = Key(0xe61a_fc6b_b8a5_71cc);
const CYLINDER: Key = Key(0x5081_51e6_0612_c66f);

/// Where a primitive is and how big, by its kind.
const CENTER: Key = Key(0xb38d_497d_992a_b4a4);
const RADIUS: Key = Key(0x8afc_8c5a_afb3_92d3);
const HALF_EXTENTS: Key = Key(0x384f_8813_952c_6a9d);
const CENTER_A: Key = Key(0x43c8_c56b_4391_611f);
const CENTER_B: Key = Key(0x43c8_c66b_4391_62d2);

/// How it's turned, in degrees, then moved within its actor.
const TURN: Key = Key(0x8099_4a52_3182_1478);
const MOVE: Key = Key(0x6c21_e08f_2274_66b5);

/// A box primitive's list: too short a word for the dump's name table.
pub const BOX: &str = "Box";
/// A convex hull primitive's list, its corners under [`VERTICES`].
pub const POLYTOPE: &str = "Polytope";
/// A hull's corners.
pub(crate) const VERTICES: &str = "Vertices";

pub(crate) fn point(map: &BymlMap, key: impl Field) -> Option<[f32; 3]> {
    xyz(key.find(map)?.as_map().ok()?)
}

pub(crate) fn xyz(p: &BymlMap) -> Option<[f32; 3]> {
    let f = |k: &str| match p.get(k)? {
        Byml::Float(f) => Some(*f),
        Byml::Double(f) => Some(*f as f32),
        Byml::I32(i) => Some(*i as f32),
        _ => None,
    };
    Some([f("X")?, f("Y")?, f("Z")?])
}

fn number(map: &BymlMap, key: Key) -> Option<f32> {
    match key.find(map)? {
        Byml::Float(f) => Some(*f),
        Byml::Double(f) => Some(*f as f32),
        Byml::I32(i) => Some(*i as f32),
        _ => None,
    }
}

/// One primitive of an actor's shapes, in the actor's space: its form,
/// turned and moved by its offset.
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

/// `q` when it's within `radius` of `from`, else the point that far from
/// `from` toward it.
fn toward(from: [f32; 3], q: [f32; 3], radius: f32) -> [f32; 3] {
    let v = sub(q, from);
    let k = (radius / length(v).max(f32::EPSILON)).min(1.0);
    std::array::from_fn(|i| from[i] + v[i] * k)
}

impl Face {
    /// The lowest and highest corner it spans, in the actor's space.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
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

/// A box, sphere, capsule or cylinder primitive as a [`Face`]: its form,
/// turned and moved by its offset.
pub fn shaped(kind: &str, prim: &BymlMap) -> Option<Face> {
    let (turn, at) = offset(prim);
    let center = || point(prim, CENTER);
    let radius = || number(prim, RADIUS);
    let round = |flat| {
        Some(Form::Round {
            a: point(prim, CENTER_A)?,
            b: point(prim, CENTER_B)?,
            radius: radius()?,
            flat,
        })
    };
    let form = match kind {
        BOX => Form::Box {
            center: center()?,
            half: point(prim, HALF_EXTENTS)?,
        },
        k if SPHERE.is(k) => Form::Sphere {
            center: center()?,
            radius: radius()?,
        },
        k if CAPSULE.is(k) => round(false)?,
        k if CYLINDER.is(k) => round(true)?,
        // A convex hull as the box round its corners.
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
pub(crate) fn offset(prim: &BymlMap) -> ([[f32; 3]; 3], [f32; 3]) {
    let zero = [0.0; 3];
    let degrees = point(prim, TURN).unwrap_or(zero);
    let at = point(prim, MOVE).unwrap_or(zero);
    (rotation(degrees.map(f32::to_radians)), at)
}

/// `q`, in a primitive's space, in its actor's, by the primitive's offset.
pub(crate) fn moved((turn, at): &([[f32; 3]; 3], [f32; 3]), q: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| at[i] + dot(turn[i], q))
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

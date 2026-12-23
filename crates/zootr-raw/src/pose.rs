//! Where a placement stands.

use ounce_formats::Byml;

use crate::placement::{SCALE, TRANSLATE, vec3};

/// Where a placed actor stands, its `Rotate` angles in radians, and its
/// `Scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: [f32; 3],
    pub rotate: [f32; 3],
    pub scale: [f32; 3],
}

/// Where the placement `actor` stands. A turn it leaves out is none, and
/// a scale it leaves out is its own size.
pub fn pose_of(actor: &Byml) -> Pose {
    Pose {
        at: vec3(actor, TRANSLATE).unwrap_or_default(),
        rotate: vec3(actor, "Rotate").unwrap_or_default(),
        scale: vec3(actor, SCALE).unwrap_or([1.0; 3]),
    }
}

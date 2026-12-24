//! Where a placement stands, and where that puts a point of its actor.

use ounce_formats::Byml;

use crate::placement::{ROTATE, SCALE, TRANSLATE, vec3};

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
        rotate: vec3(actor, ROTATE).unwrap_or_default(),
        scale: vec3(actor, SCALE).unwrap_or([1.0; 3]),
    }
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

//! A hookshot target as a pull reads it: the point it's aimed at, the body
//! its tip sticks in, and how far a hand stands from that body. Derive's
//! pulls and the map's hookshot reach both read it.

use crate::known::actor;
use crate::nav::graph::dist;
use crate::shape::{Face, distance};
use crate::warp::{Placement, Pose};

/// The word a Scarecrow Marker's kind uses: Pierre stands on the marker
/// once the Scarecrow's Song calls him. The hook that reaches him is the
/// target's own word, by distance.
pub const PIERRE: &str = "scarecrows-song";
/// How far over his marker the hookshot strikes Pierre, in m: the middle
/// of his body, among the capsules his pack's shape marks to stick the
/// hookshot (body 1.15 m up, crossbar 1.32, head 1.75). Aimed
/// at the marker, a pull from below clips the ledge he stands on.
pub const PIERRE_BODY: f32 = 1.15;

/// Where a pull to `p` is aimed, and the actor whose body its tip sticks
/// in. Pierre (`pierre`: the marker's kind needs [`PIERRE`]) is struck in
/// his own body, standing on the marker.
pub fn aim(p: &Placement, pierre: bool) -> ([f32; 3], &str) {
    let [x, y, z] = p.pose.at;
    match pierre {
        true => ([x, y + PIERRE_BODY, z], actor::NPC_PIERRE.get()),
        false => (p.pose.at, p.name.as_str()),
    }
}

/// How far `hand` stands from the nearest of `faces` placed by `pose`, or
/// from `at` for a target with none.
pub fn far(faces: &[Face], pose: &Pose, at: [f32; 3], hand: [f32; 3]) -> f32 {
    distance(faces, pose, hand).unwrap_or_else(|| dist(hand, at))
}

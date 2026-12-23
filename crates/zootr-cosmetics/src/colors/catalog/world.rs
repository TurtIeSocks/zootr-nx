//! What's around Link.

use super::*;

pub const PALETTES: &[Palette] = &[Palette {
    id: "sky",
    label: "Sky",
    group: Group::World,
    vanilla: &[[90, 160, 232], [240, 160, 96], [28, 58, 120]],
    names: &["Day", "Sunrise and Sunset", "Night"],
    writes: &[sky(DAY), sky(TWILIGHT), sky(NIGHT)],
}];

/// The palette's slots.
pub const DAY: usize = 0;
pub const TWILIGHT: usize = 1;
pub const NIGHT: usize = 2;

const fn sky(slot: usize) -> Write {
    Write {
        slot,
        like: None,
        kind: Kind::Sky,
    }
}

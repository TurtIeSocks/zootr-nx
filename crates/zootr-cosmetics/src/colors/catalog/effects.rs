//! Lights and glows.

use super::*;

pub const PALETTES: &[Palette] = &[Palette {
    id: "navi-idle",
    label: "Navi, idle",
    group: Group::Effects,
    vanilla: &[[222, 215, 203], [225, 249, 255]],
    names: &["Inner", "Outer"],
    writes: &[
        param(&[NAVI], NAVI_BODY, C1, [0.7312, 0.6775, 0.5954]),
        param(&[NAVI], NAVI_BODY_MASK, C1, [0.7312, 0.6775, 0.5954]),
        vfx(STATIC_FX, &["Npc_Navi_Wait_"], 0xf96a_bf84).at(1),
        vfx(NAVI_FX, &["Npc_Navi_Wait_"], 0xf96a_bf84).at(1),
    ],
}];

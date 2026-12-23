//! Lights and glows.

use super::*;
use crate::known::item;

pub const PALETTES: &[Palette] = &[
    Palette {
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
    },
    // Each weapon's swing, and its stab, a call of its own. The Deku Stick
    // has no stab. The Master Sword's golden one in the last fight stays.
    Palette {
        id: "slashes",
        label: "Sword Slashes",
        group: Group::Effects,
        vanilla: &[WHITE; 5],
        names: &[
            "Kokiri Sword",
            "Master Sword",
            "Giant's Knife",
            "Biggoron's Sword",
            "Deku Stick",
        ],
        writes: &[
            trail(item::WEAPON_SWORD_KOKIRI, field::BLUR_DEFAULT),
            trail(item::WEAPON_SWORD_KOKIRI, field::SPEAR_ATTACK),
            trail(item::WEAPON_SWORD_MASTER, field::BLUR_DEFAULT_00).at(1),
            trail(item::WEAPON_SWORD_MASTER, field::SPEAR_ATTACK).at(1),
            trail(item::WEAPON_SWORD_GIANT, field::BLUR_DEFAULT).at(2),
            trail(item::WEAPON_SWORD_GIANT, field::SPEAR_ATTACK).at(2),
            trail(item::WEAPON_SWORD_BROKEN_GIANT, field::BLUR_DEFAULT).at(2),
            trail(item::WEAPON_SWORD_BROKEN_GIANT, field::SPEAR_ATTACK).at(2),
            trail(item::WEAPON_SWORD_BIGGORON, field::BLUR_DEFAULT).at(3),
            trail(item::WEAPON_SWORD_BIGGORON, field::SPEAR_ATTACK).at(3),
            trail(item::DEKU_STICK, field::BLUR_DEFAULT).at(4),
        ],
    },
];

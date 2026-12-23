//! The screen: its icons, menus and text.

use super::*;

/// The HUD heart's red and the orange swirl on it.
const HEART: Hues = (0.95, 0.12);

/// The UI's text color, cream.
const CREAM: Color = [255, 252, 198];

/// Navi's blue in the UI.
const NAVI_BLUE: Color = [83, 112, 255];

pub const PALETTES: &[Palette] = &[
    Palette {
        id: "hearts",
        label: "Hearts",
        group: Group::Hud,
        vanilla: &[[230, 103, 61], [255, 54, 23]],
        names: &["Fill", "Low health"],
        writes: &[
            band(&HEART_FILL, HEART, [230, 103, 61]),
            layout(COMMON_UI, HEARTS, [255, 54, 23], 2).at(1),
        ],
    },
    Palette {
        id: "magic-meter",
        label: "Magic meter",
        group: Group::Hud,
        vanilla: &[[13, 144, 74], [74, 241, 135]],
        names: &["Fill", "In use"],
        // The bar's red entry (not enough magic, most likely) stays red:
        // it never showed while the Lens drained the bar. The glow did.
        writes: &[
            band(&MAGIC_FILL, GREEN, [43, 153, 84]),
            layout(COMMON_UI, MAGIC, [13, 144, 74], 1),
            band(&MAGIC_GLOW[0], GREEN, [74, 241, 135]).at(1),
            band(&MAGIC_GLOW[1], GREEN, [77, 242, 144]).at(1),
            band(&MAGIC_GLOW[2], GREEN, [58, 215, 100]).at(1),
            band(&MAGIC_GLOW[3], GREEN, [72, 223, 92]).at(1),
        ],
    },
    Palette {
        id: "rupee-icon",
        label: "Rupee icon",
        group: Group::Hud,
        vanilla: &[[73, 160, 48]],
        names: &[],
        writes: &[band(&RUPEE_ICON, GREEN, [73, 160, 48])],
    },
    Palette {
        id: "pause-backdrop",
        label: "Pause menu header",
        group: Group::Hud,
        vanilla: &[[157, 141, 116]],
        names: &[],
        writes: &[tint(&MENU_HEADER, [157, 141, 116])],
    },
    Palette {
        id: "ui-text",
        label: "Menu text",
        group: Group::Hud,
        vanilla: &[CREAM],
        names: &[],
        writes: &[
            layout(COMMON_UI, "", CREAM, 102),
            layout(TITLE_UI, "", CREAM, 1),
            layout(NOTES_UI, "", CREAM, 1),
        ],
    },
    Palette {
        id: "navi-prompt",
        label: "Navi's prompts",
        group: Group::Hud,
        vanilla: &[NAVI_BLUE],
        names: &[],
        // Her blue and its pink-white highlight, wherever they're paired:
        // her C prompt, her balloon, a message she speaks.
        writes: &[
            layout(COMMON_UI, "", NAVI_BLUE, 7),
            layout(COMMON_UI, "", [255, 240, 250], 3),
        ],
    },
];

//! Every palette a seed can recolor, and what each one paints. See
//! `superpowers/specs/2026-11-24-colors-design.md`, The catalog.

use serde::Serialize;

use super::files::*;
use super::paint::{Color, Hues, Part};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Link,
    Gear,
    Epona,
    Effects,
    Hud,
}

/// One thing a player recolors: its color in the vanilla game for each
/// slot, and the writes that paint it.
pub struct Palette {
    pub id: &'static str,
    pub label: &'static str,
    pub group: Group,
    pub vanilla: &'static [Color],
    /// Each slot's name, when there's more than one: what Split shows.
    pub names: &'static [&'static str],
    pub writes: &'static [Write],
}

impl Palette {
    /// `other` moved as `from` moved to `to`, the way this palette's parts
    /// follow its slots. An effect's parts follow by hue alone: their
    /// brightness is their own, and a lighter pick would wash them white.
    pub fn follow(&self, to: Color, from: Color, other: Color) -> Color {
        match self.group {
            Group::Effects => super::oklch::follow_hue(to, from, other),
            Group::Link | Group::Gear | Group::Epona | Group::Hud => {
                super::oklch::follow(to, from, other)
            }
        }
    }
}

/// One change a palette makes, following one of its slots.
pub struct Write {
    pub slot: usize,
    pub kind: Kind,
    /// The model's color for the part, where an icon's art draws it in
    /// another: what the part follows its slot by, in place of its own.
    pub like: Option<Color>,
}

/// What a write changes. Each holds what the dump has there, so a newer
/// dump fails the build instead of being painted wrong.
pub enum Kind {
    /// The texels in a part (a band of hues) moved to the color, keeping
    /// their grain. `vanilla` is the part's average color.
    Band {
        texture: &'static Tex,
        part: Part,
        vanilla: Color,
    },
    /// Every texel in a part (most often all of them) the color, by its
    /// brightness. `vanilla` is the part's average color.
    Tint {
        texture: &'static Tex,
        part: Part,
        vanilla: Color,
    },
    /// A four-float color in every material named `material` in each of
    /// `models`, in linear light: its brightest channel kept, so a gem
    /// keeps its depth. `vanilla` is its color, linear.
    Param {
        models: &'static [&'static str],
        material: &'static str,
        hash: u64,
        vanilla: [f32; 3],
    },
    /// An effect's light. The game reads an effect's constants at run
    /// time only for its light: a particle's color is compiled into its
    /// shader, and these constants change nothing there. Every colored
    /// constant in `bundle`'s esets whose names start with one of
    /// `esets`: each turned as the slot turned from vanilla, by its own
    /// hue, its brightest channel kept as a param's is. Greys stay grey. `sum` is the crc32 of those esets' constants in the dump
    /// (`probe vfx BUNDLE --sum PREFIX`), so a newer dump fails the build.
    Vfx {
        bundle: &'static str,
        esets: &'static [&'static str],
        sum: u32,
    },
    /// Every palette entry holding `vanilla` in the layouts of `archive`
    /// whose names start with `prefix`, in every copy the archive stores.
    /// A UI material tints its one-channel texture with an entry, so the
    /// entry is the part's whole color. Stored as it shows, not in linear
    /// light, and its alpha kept. `count` is how many there are in one
    /// copy of each layout (`probe layout PREFIX`), so a newer dump fails
    /// the build.
    Layout {
        archive: &'static str,
        prefix: &'static str,
        vanilla: Color,
        count: usize,
    },
}

impl Write {
    /// The albedo it paints, or none for a param, an effect or a layout.
    pub fn texture(&self) -> Option<&'static Tex> {
        match self.kind {
            Kind::Band { texture, .. } | Kind::Tint { texture, .. } => Some(texture),
            Kind::Param { .. } | Kind::Vfx { .. } | Kind::Layout { .. } => None,
        }
    }

    /// Its part's color in the vanilla game, as sRGB. None for an
    /// effect: each of its constants has its own.
    pub fn vanilla(&self) -> Option<Color> {
        match self.kind {
            Kind::Band { vanilla, .. }
            | Kind::Tint { vanilla, .. }
            | Kind::Layout { vanilla, .. } => Some(vanilla),
            Kind::Param { vanilla, .. } => Some(crate::paint::from_linear(vanilla)),
            Kind::Vfx { .. } => None,
        }
    }

    /// The color its part follows its slot by.
    pub fn follows(&self) -> Option<Color> {
        self.like.or(self.vanilla())
    }

    /// The same write, landing where the model's part of color `like` does.
    const fn like(self, like: Color) -> Write {
        Write {
            like: Some(like),
            ..self
        }
    }

    /// The same write, following slot `slot`.
    const fn at(self, slot: usize) -> Write {
        Write { slot, ..self }
    }
}

// The four color params Link's and the gear's materials share, by name
// hash. What each means is the shader's: base, shade, rim or shine, tip.
const C0: u64 = ounce_formats::BASE_COLOR;
const C1: u64 = 0xe647_277d_46e8_c1d8;
const C2: u64 = 0x0187_464e_c654_1f6e;
const C3: u64 = 0x9613_83b7_9667_f911;

const fn tint(texture: &'static Tex, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Tint {
            texture,
            part: Part::ALL,
            vanilla,
        },
    }
}

const fn param(
    models: &'static [&'static str],
    material: &'static str,
    hash: u64,
    vanilla: [f32; 3],
) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Param {
            models,
            material,
            hash,
            vanilla,
        },
    }
}

const fn vfx(bundle: &'static str, esets: &'static [&'static str], sum: u32) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Vfx { bundle, esets, sum },
    }
}

const fn layout(
    archive: &'static str,
    prefix: &'static str,
    vanilla: Color,
    count: usize,
) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Layout {
            archive,
            prefix,
            vanilla,
            count,
        },
    }
}

const fn band(texture: &'static Tex, hues: Hues, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Band {
            texture,
            part: Part::hues(hues),
            vanilla,
        },
    }
}

pub use crate::ageless::files::GREEN;

/// A [`band`] over `part` of what a texture draws, an item's icon most
/// often: its clear texels stay.
const fn band_in(texture: &'static Tex, part: Part, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Band {
            texture,
            part: part.drawn(),
            vanilla,
        },
    }
}

/// A [`tint`] over `part` of what a texture draws, as [`band_in`].
const fn tint_in(texture: &'static Tex, part: Part, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Tint {
            texture,
            part: part.drawn(),
            vanilla,
        },
    }
}

/// A tunic icon's belt, by its hues: the vest has them too, higher up.
const fn belt(hues: Hues, floor: f32) -> Part {
    Part::hues(hues).over(floor).rows(0.73, 0.94)
}

/// The Goron Tunic's red, either side of 0. Its tan trim stays.
const RED: Hues = (0.9, 0.06);
const BLUE: Hues = (0.5, 0.75);
/// Leather and wood, short of red and of green.
const BROWN: Hues = (0.02, 0.14);
/// The HUD heart's red and the orange swirl on it.
const HEART: Hues = (0.95, 0.12);
/// A part wholly wood or clay, its reds and yellows with it.
const WOOD: Hues = (0.95, 0.2);

/// A feather, clear of the black between its barbs.
const PLUME: Part = Part::hues(WOOD).over(0.1);

/// The Kokiri Tunic's green on its icons, whose vest shines nearly grey.
const VEST: Part = Part::hues((0.15, 0.55)).over(0.08);
/// The bow's red on its icons, clear of its orange wood.
const BOW_RED: Part = Part::hues((0.93, 0.035)).over(0.5);
/// A gauntlet's gem on its icon, clear of the leather.
const ICON_GEM: Part = Part::hues((0.93, 0.02)).over(0.6);

/// The UI's text color, cream.
const CREAM: Color = [255, 252, 198];
/// Navi's blue in the UI.
const NAVI_BLUE: Color = [83, 112, 255];

/// Palettes that move with another while not picked themselves:
/// (follower, leader).
pub const FOLLOWS: &[(&str, &str)] = &[("brows", "hair")];

pub const PALETTES: &[Palette] = &[
    Palette {
        id: "kokiri-tunic",
        label: "Kokiri Tunic",
        group: Group::Link,
        vanilla: &[[64, 82, 43]],
        names: &[],
        writes: &[
            band(&CLOTH_TILE, GREEN, [64, 82, 43]),
            band(&ADULT_VEST, GREEN, [57, 68, 47]),
            band(&ADULT_CAP, GREEN, [74, 81, 43]),
            band(&CHILD_VEST, GREEN, [58, 69, 48]),
            band(&CHILD_PANTS, GREEN, [51, 66, 34]),
            band(&CHILD_PARTS, GREEN, [74, 87, 44]),
            band(&CHILD_LEATHER, GREEN, [52, 52, 26]),
            band_in(&icon::KOKIRI_TUNIC, VEST, [63, 78, 45]),
            band_in(&icon::CHILD_TUNIC, VEST, [68, 86, 50]),
        ],
    },
    Palette {
        id: "goron-tunic",
        label: "Goron Tunic",
        group: Group::Link,
        vanilla: &[[91, 25, 26]],
        names: &[],
        writes: &[
            band(&GORON_CLOTH, RED, [91, 25, 26]),
            band(&GORON_VEST, RED, [53, 30, 32]),
            band(&GORON_INNER, RED, [65, 47, 53]),
            band_in(
                &icon::GORON_TUNIC,
                Part::hues((0.94, 0.03)).over(0.45).rows(0.0, 0.72),
                [108, 23, 25],
            ),
        ],
    },
    Palette {
        id: "zora-tunic",
        label: "Zora Tunic",
        group: Group::Link,
        vanilla: &[[62, 88, 143]],
        names: &[],
        writes: &[
            band(&ZORA_CLOTH, BLUE, [62, 88, 143]),
            band(&ZORA_VEST, BLUE, [46, 56, 84]),
            band(&ZORA_CAP, BLUE, [48, 60, 94]),
            band(&ZORA_PARTS, BLUE, [90, 124, 151]),
            band(&ZORA_FEATHER, BLUE, [99, 128, 149]),
            band_in(
                &icon::ZORA_TUNIC,
                Part::hues(BLUE).over(0.12),
                [50, 70, 106],
            ),
        ],
    },
    Palette {
        id: "leather",
        // His belt, straps, gloves and boots.
        label: "Tunic Accents",
        group: Group::Link,
        vanilla: &[[111, 86, 65]],
        names: &[],
        writes: &[
            band(&ADULT_LEATHER, BROWN, [111, 86, 65]),
            band(&ADULT_GLOVE, BROWN, [86, 66, 51]),
            band(&ADULT_BOOTS, BROWN, [99, 76, 56]),
            band(&CHILD_LEATHER, BROWN, [81, 61, 42]),
            band(&GORON_LEATHER, BROWN, [115, 86, 62]),
            band(&ZORA_LEATHER, BROWN, [117, 94, 77]),
            band_in(&icon::KOKIRI_TUNIC, belt((0.95, 0.06), 0.35), [87, 29, 21])
                .like([111, 86, 65]),
            band_in(&icon::CHILD_TUNIC, belt((0.95, 0.12), 0.2), [81, 52, 43]).like([81, 61, 42]),
            band_in(&icon::GORON_TUNIC, belt((0.03, 0.14), 0.3), [89, 61, 37]),
            band_in(&icon::ZORA_TUNIC, belt((0.76, 0.1), 0.1), [80, 43, 56]).like([117, 94, 77]),
        ],
    },
    Palette {
        id: "hair",
        label: "Hair",
        group: Group::Link,
        vanilla: &[[163, 126, 59]],
        names: &[],
        writes: &[
            band(&HAIR, (0.02, 0.2), [163, 126, 59]),
            band(&ADULT_HAIR, (0.02, 0.2), [252, 203, 75]),
            band(&CHILD_HAIR, (0.02, 0.2), [251, 207, 82]),
        ],
    },
    Palette {
        id: "brows",
        label: "Eyebrows and lashes",
        group: Group::Link,
        vanilla: &[
            [151, 108, 65],
            [172, 121, 27],
            [115, 88, 60],
            [181, 139, 94],
        ],
        names: &["Brows", "Shade", "Dark", "Light"],
        writes: &[
            param(
                &[ADULT, CHILD, CHILD_OP],
                EYEBROW,
                C0,
                [0.3093, 0.1511, 0.0521],
            ),
            param(&[ADULT, CHILD, CHILD_OP], EYEBROW, C1, [0.41, 0.19, 0.011]).at(1),
            param(
                &[ADULT, CHILD, CHILD_OP],
                EYEBROW,
                C2,
                [0.1706, 0.0982, 0.0454],
            )
            .at(2),
            param(
                &[ADULT, CHILD, CHILD_OP],
                EYEBROW,
                C3,
                [0.4624, 0.2567, 0.1114],
            )
            .at(3),
            param(&[ADULT], EYELASHES, C0, [0.2234, 0.1308, 0.0455]),
            param(&[ADULT], EYELASHES, C1, [0.2234, 0.1308, 0.0455]).at(1),
            param(&[ADULT], EYELASHES, C2, [0.0283, 0.0201, 0.0125]).at(2),
            param(&[ADULT], EYELASHES, C3, [0.48, 0.3244, 0.1619]).at(3),
            param(&[CHILD], EYELASHES_1, C0, [0.2085, 0.1385, 0.0541]),
            param(&[CHILD], EYELASHES_1, C1, [0.1047, 0.0651, 0.0363]).at(1),
            param(&[CHILD], EYELASHES_1, C2, [0.0331, 0.0253, 0.0189]).at(2),
            param(&[CHILD_OP], EYELASHES_1, C2, [0.0269, 0.023, 0.0344]).at(2),
            param(&[CHILD], EYELASHES_1, C3, [0.214, 0.1552, 0.0713]).at(3),
            param(&[CHILD_OP], EYELASHES_1, C3, [0.0436, 0.0374, 0.055]).at(3),
            param(&[CHILD], EYELASHES_2, C0, [0.2085, 0.1385, 0.0541]),
            param(&[CHILD], EYELASHES_2, C1, [0.1047, 0.0651, 0.0363]).at(1),
            param(&[CHILD], EYELASHES_2, C2, [0.0331, 0.0253, 0.0189]).at(2),
            param(&[CHILD_OP], EYELASHES_2, C2, [0.0269, 0.023, 0.0344]).at(2),
            param(&[CHILD], EYELASHES_2, C3, [0.214, 0.1088, 0.01]).at(3),
            param(&[CHILD_OP], EYELASHES_2, C3, [0.0436, 0.0374, 0.055]).at(3),
            param(&[CHILD], EYELASHES_3, C0, [0.2085, 0.1385, 0.0541]),
            param(&[CHILD], EYELASHES_3, C1, [0.1047, 0.0651, 0.0363]).at(1),
            param(&[CHILD], EYELASHES_3, C2, [0.0331, 0.0253, 0.0189]).at(2),
            param(&[CHILD_OP], EYELASHES_3, C2, [0.0269, 0.023, 0.0344]).at(2),
            param(&[CHILD], EYELASHES_3, C3, [0.214, 0.1552, 0.0713]).at(3),
            param(&[CHILD_OP], EYELASHES_3, C3, [0.0436, 0.0374, 0.055]).at(3),
        ],
    },
    Palette {
        id: "eyes",
        label: "Eyes",
        group: Group::Link,
        vanilla: &[[26, 50, 95]],
        names: &[],
        writes: &[band(&EYES, BLUE, [26, 50, 95])],
    },
    Palette {
        id: "undershirt",
        // Grown Link's sleeves, collar and tights: young Link has none.
        label: "Undershirt and tights",
        group: Group::Link,
        vanilla: &[[149, 137, 117]],
        names: &[],
        writes: &[tint(&ADULT_INNER, [149, 137, 117])],
    },
    Palette {
        id: "feather",
        label: "Cap Feather",
        group: Group::Link,
        vanilla: &[[140, 113, 87]],
        names: &[],
        writes: &[
            band_in(&ADULT_FEATHER, PLUME, [140, 113, 87]),
            band_in(&CHILD_FEATHER, PLUME, [139, 115, 92]),
        ],
    },
    Palette {
        id: "sheaths",
        label: "Sheaths",
        group: Group::Gear,
        vanilla: &[[89, 63, 43], [53, 61, 106], [114, 88, 69]],
        names: &["Kokiri", "Master", "Biggoron"],
        writes: &[
            band_in(&KOKIRI_SHEATH, Part::hues(BROWN).over(0.35), [89, 63, 43]),
            band(&MASTER_SHEATH, BLUE, [53, 61, 106]).at(1),
            band_in(&BIGGORON_SHEATH, Part::hues(WOOD).over(0.15), [114, 88, 69]).at(2),
        ],
    },
    Palette {
        id: "epona-coat",
        // Her blaze and socks are too grey for the band, so they stay white.
        label: "Coat",
        group: Group::Epona,
        vanilla: &[[98, 65, 48]],
        names: &[],
        writes: &[
            band(&EPONA_COAT, WOOD, [98, 65, 48]),
            band(&EPONA_YOUNG_COAT, WOOD, [96, 60, 43]),
        ],
    },
    Palette {
        id: "epona-mane",
        // Her tail and the hair at her hooves too.
        label: "Mane",
        group: Group::Epona,
        vanilla: &[[152, 141, 126]],
        names: &[],
        writes: &[
            tint_in(&EPONA_MANE, Part::ALL, [152, 141, 126]),
            tint_in(&EPONA_YOUNG_MANE, Part::ALL, [149, 135, 117]),
            tint_in(&EPONA_LEGS, Part::ALL, [162, 151, 135]),
        ],
    },
    Palette {
        id: "epona-tack",
        // Her saddle's straps, tan cloth and gold trim move together. She
        // wears no reins.
        label: "Tack",
        group: Group::Epona,
        vanilla: &[[112, 86, 58], [48, 51, 83]],
        names: &["Saddle", "Blanket"],
        writes: &[
            band(&EPONA_TACK, WOOD, [112, 86, 58]),
            band(&EPONA_TACK, BLUE, [48, 51, 83]).at(1),
        ],
    },
    Palette {
        id: "kokiri-sword",
        label: "Kokiri Sword hilt",
        group: Group::Gear,
        vanilla: &[[87, 67, 48]],
        names: &[],
        writes: &[
            band(&KOKIRI_SWORD, BROWN, [87, 67, 48]),
            band(&KOKIRI_SWORD, (0.92, 0.02), [128, 57, 55]),
            band_in(
                &icon::KOKIRI_SWORD,
                Part::hues((0.92, 0.14)).rows(0.56, 1.0),
                [95, 67, 44],
            )
            .like([87, 67, 48]),
        ],
    },
    Palette {
        id: "biggoron-sword",
        label: "Giant's Knife and Biggoron's Sword hilt",
        group: Group::Gear,
        vanilla: &[[53, 80, 148]],
        names: &[],
        writes: &[
            band(&BIGGORON_SWORD, BLUE, [53, 80, 148]),
            band_in(
                &icon::BIGGORON_SWORD,
                Part::hues(BLUE).over(0.3),
                [73, 104, 177],
            ),
            band_in(
                &icon::BROKEN_SWORD,
                Part::hues(BLUE).over(0.3),
                [63, 99, 178],
            ),
        ],
    },
    Palette {
        id: "deku-shield",
        label: "Deku Shield",
        group: Group::Gear,
        vanilla: &[[110, 86, 59]],
        names: &[],
        writes: &[
            band(&DEKU_SHIELD, WOOD, [110, 86, 59]),
            band_in(
                &icon::DEKU_SHIELD,
                Part::hues(WOOD).over(0.15),
                [124, 92, 56],
            ),
        ],
    },
    Palette {
        id: "hylian-shield",
        label: "Hylian Shield face",
        group: Group::Gear,
        vanilla: &[[41, 45, 90]],
        names: &[],
        writes: &[
            band(&HYLIAN_SHIELD, BLUE, [41, 45, 90]),
            band_in(
                &icon::HYLIAN_SHIELD,
                Part::hues((0.58, 0.75)),
                [46, 49, 113],
            ),
        ],
    },
    Palette {
        id: "mirror-shield",
        label: "Mirror Shield frame",
        group: Group::Gear,
        vanilla: &[[109, 43, 31]],
        names: &[],
        writes: &[
            band(&MIRROR_SHIELD, (0.92, 0.04), [109, 43, 31]),
            band_in(
                &icon::MIRROR_SHIELD,
                Part::hues((0.92, 0.04)),
                [130, 35, 25],
            ),
        ],
    },
    Palette {
        id: "iron-boots",
        label: "Iron Boots",
        group: Group::Gear,
        vanilla: &[[115, 104, 97]],
        names: &[],
        writes: &[
            tint(&IRON_BOOTS, [115, 104, 97]),
            tint_in(&icon::IRON_BOOTS, Part::ALL, [122, 110, 98]),
        ],
    },
    Palette {
        id: "hammer",
        label: "Megaton Hammer",
        group: Group::Gear,
        vanilla: &[[130, 120, 107]],
        names: &[],
        writes: &[
            tint(&HAMMER, [130, 120, 107]),
            tint_in(&icon::HAMMER, Part::ALL, [99, 88, 73]).like([130, 120, 107]),
            tint_in(&icon::HAMMER_POUCH, Part::ALL, [100, 89, 74]).like([130, 120, 107]),
        ],
    },
    Palette {
        id: "bow",
        label: "Fairy Bow",
        group: Group::Gear,
        vanilla: &[[140, 38, 21]],
        names: &[],
        writes: &[
            band(&BOW, (0.93, 0.035), [140, 38, 21]),
            band(&BOW, (0.6, 0.72), [47, 49, 92]),
            band_in(&icon::BOW, BOW_RED, [147, 35, 21]),
            band_in(&icon::BOW, Part::hues((0.6, 0.72)), [51, 53, 119]),
            band_in(&icon::FIRE_BOW, BOW_RED.rows(0.3, 1.0), [209, 36, 16]),
            band_in(&icon::FIRE_BOW, Part::hues((0.6, 0.72)), [71, 59, 125]),
            band_in(&icon::ICE_BOW, BOW_RED, [150, 35, 21]),
            band_in(&icon::ICE_BOW, Part::hues((0.6, 0.72)), [65, 87, 138]).like([47, 49, 92]),
            band_in(&icon::LIGHT_BOW, BOW_RED, [148, 35, 21]),
            band_in(&icon::LIGHT_BOW, Part::hues((0.6, 0.72)), [73, 66, 123]),
        ],
    },
    Palette {
        id: "slingshot",
        label: "Slingshot",
        group: Group::Gear,
        vanilla: &[[152, 108, 71]],
        names: &[],
        writes: &[
            band(&SLINGSHOT, WOOD, [152, 108, 71]),
            band_in(
                &icon::SLINGSHOT,
                Part::hues((0.95, 0.115)).over(0.3),
                [158, 103, 59],
            ),
        ],
    },
    Palette {
        id: "hookshot",
        label: "Hookshot and Longshot",
        group: Group::Gear,
        vanilla: &[[110, 57, 128]],
        names: &[],
        writes: &[
            band(&HOOKSHOT, (0.72, 0.84), [110, 57, 128]),
            // Its magenta trim apart, so it follows the purple by eye, not
            // by HSV hue (which lands a gold pick's trim on lime).
            band(&HOOKSHOT, (0.84, 0.95), [110, 46, 91]),
            band(&HOOKSHOT, (0.5, 0.66), [75, 95, 130]),
            band_in(&icon::HOOKSHOT, Part::hues((0.5, 0.75)), [59, 67, 113]),
            band_in(&icon::LONGSHOT, Part::hues((0.5, 0.72)), [59, 69, 113]),
            band_in(
                &icon::LONGSHOT,
                Part::hues((0.72, 0.95)).over(0.2),
                [133, 59, 116],
            )
            .like([110, 57, 128]),
        ],
    },
    Palette {
        id: "fairy-ocarina",
        label: "Fairy Ocarina",
        group: Group::Gear,
        vanilla: &[[139, 111, 69]],
        names: &[],
        writes: &[
            band(&FAIRY_OCARINA[0], (0.03, 0.2), [139, 111, 69]),
            band(&FAIRY_OCARINA[1], (0.03, 0.2), [139, 111, 69]),
            band_in(
                &icon::FAIRY_OCARINA,
                Part::hues((0.03, 0.2)).over(0.2),
                [163, 128, 69],
            ),
        ],
    },
    Palette {
        id: "ocarina-of-time",
        label: "Ocarina of Time",
        group: Group::Gear,
        vanilla: &[[33, 66, 95]],
        names: &[],
        writes: &[
            band(&OCARINA_OF_TIME, (0.5, 0.7), [33, 66, 95]),
            band_in(
                &icon::OCARINA_OF_TIME,
                Part::hues((0.5, 0.7)).over(0.12),
                [40, 76, 114],
            ),
            band_in(
                &icon::OCARINA_OF_TIME_POUCH,
                Part::hues((0.5, 0.7)).over(0.12),
                [37, 72, 107],
            ),
        ],
    },
    Palette {
        id: "master-sword",
        label: "Master Sword",
        group: Group::Gear,
        vanilla: &[
            [78, 79, 137],
            [41, 153, 170],
            [235, 175, 255],
            [255, 255, 0],
        ],
        names: &["Hilt", "Sheen", "Sheen 2", "Sheen 3"],
        writes: &[
            band(&MASTER_SWORD, (0.55, 0.75), [78, 79, 137]),
            param(
                &[MASTER, MASTER_PEDESTAL],
                SWORD_SHEEN,
                C0,
                [0.0225, 0.3182, 0.4024],
            )
            .at(1),
            param(
                &[MASTER, MASTER_PEDESTAL],
                SWORD_SHEEN,
                C1,
                [0.8317, 0.4283, 1.0],
            )
            .at(2),
            param(&[MASTER, MASTER_PEDESTAL], SWORD_SHEEN, C2, [1.0, 1.0, 0.0]).at(3),
            band_in(
                &icon::MASTER_SWORD,
                Part::hues((0.55, 0.8)).rows(0.55, 1.0),
                [61, 58, 95],
            ),
        ],
    },
    Palette {
        id: "silver-gauntlets",
        label: "Silver Gauntlets",
        group: Group::Gear,
        vanilla: &[[148, 141, 134], [179, 89, 89]],
        names: &["Metal", "Gem"],
        writes: &[
            tint(&SILVER_GAUNTLETS, [148, 141, 134]),
            param(&[SILVER], JEWELRY, C0, [0.448, 0.1005, 0.1005]).at(1),
            param(&[SILVER], JEWELRY, C1, [0.0597, 0.0, 0.0245]).at(1),
            param(&[SILVER], JEWELRY, C2, [1.0, 0.0546, 0.0]).at(1),
            tint_in(
                &icon::SILVER_GAUNTLETS,
                Part::ALL.under(0.2),
                [175, 171, 161],
            )
            .like([148, 141, 134]),
            band_in(&icon::SILVER_GAUNTLETS, ICON_GEM, [74, 18, 19]).at(1),
        ],
    },
    Palette {
        id: "gold-gauntlets",
        label: "Golden Gauntlets",
        group: Group::Gear,
        vanilla: &[[214, 181, 114], [179, 89, 89]],
        names: &["Gold", "Gem"],
        writes: &[
            band(&GOLD_GAUNTLETS, (0.07, 0.18), [214, 181, 114]),
            param(&[GOLD], JEWELRY, C0, [0.448, 0.1005, 0.1005]).at(1),
            param(&[GOLD], JEWELRY, C1, [0.0597, 0.0, 0.0245]).at(1),
            param(&[GOLD], JEWELRY, C2, [1.0, 0.0546, 0.0]).at(1),
            band_in(
                &icon::GOLD_GAUNTLETS,
                Part::hues((0.09, 0.18)),
                [149, 123, 71],
            ),
            band_in(
                &icon::GOLD_GAUNTLETS,
                ICON_GEM.rows(0.0, 0.5),
                [103, 21, 25],
            )
            .at(1),
        ],
    },
    Palette {
        id: "goron-bracelet",
        label: "Goron's Bracelet",
        group: Group::Gear,
        vanilla: &[[212, 164, 90], [255, 13, 0]],
        names: &["Gold", "Gem"],
        writes: &[
            band(&GORON_BRACELET, (0.07, 0.18), [212, 164, 90]),
            param(&[BRACELET], BRACELET_GLASS, C0, [1.0, 0.0039, 0.0]).at(1),
            param(&[BRACELET], BRACELET_GLASS, C1, [0.1329, 0.0, 0.0331]).at(1),
            param(&[BRACELET], BRACELET_GLASS, C2, [0.6921, 0.0946, 0.1511]).at(1),
            band_in(
                &icon::GORON_BRACELET,
                Part::hues((0.07, 0.18)),
                [176, 139, 61],
            ),
            band_in(
                &icon::GORON_BRACELET,
                Part::hues((0.9, 0.05)).over(0.3),
                [219, 100, 116],
            )
            .at(1),
        ],
    },
    Palette {
        id: "hover-boots",
        label: "Hover Boots",
        group: Group::Gear,
        vanilla: &[[172, 151, 85], [250, 255, 191]],
        names: &["Gold", "Glow"],
        writes: &[
            band(&HOVER_BOOTS, (0.09, 0.18), [172, 151, 85]),
            param(&[HOVER], BOOTS_GLASS, C0, [0.1329, 0.1233, 0.0637]).at(1),
            param(&[HOVER], BOOTS_GLASS, C1, [0.9533, 1.0, 0.5225]).at(1),
            band_in(&icon::HOVER_BOOTS, Part::hues((0.11, 0.18)), [182, 157, 64]),
        ],
    },
    Palette {
        id: "boomerang",
        label: "Boomerang",
        group: Group::Gear,
        vanilla: &[[98, 67, 50], [221, 22, 29], [44, 76, 51], [61, 125, 139]],
        names: &["Wood", "Gem", "Tiles", "Inlay"],
        writes: &[
            band(&BOOMERANG, (0.025, 0.08), [98, 67, 50]),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_GEM,
                C0,
                [0.2499, 0.0019, 0.0019],
            )
            .at(1),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_GEM,
                C1,
                [0.7237, 0.0079, 0.0125],
            )
            .at(1),
            param(&[BOOMERANG_MODEL], BOOMERANG_GEM, C2, [1.0, 0.0, 0.0281]).at(1),
            band(&BOOMERANG, (0.3, 0.45), [44, 76, 51]).at(2),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_1,
                C0,
                [0.0056, 0.0331, 0.0045],
            )
            .at(2),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_1,
                C1,
                [0.1511, 0.0489, 0.0958],
            )
            .at(2),
            param(&[BOOMERANG_MODEL], BOOMERANG_TILE_1, C2, [0.0, 0.32, 0.17]).at(2),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_1,
                C3,
                [0.62, 0.3672, 0.2685],
            )
            .at(2),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_2,
                C0,
                [0.0367, 0.0835, 0.0001],
            )
            .at(2),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_2,
                C1,
                [0.25, 0.1706, 0.0055],
            )
            .at(2),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_2,
                C2,
                [0.24, 0.41, 0.0809],
            )
            .at(2),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_2,
                C3,
                [0.68, 0.4995, 0.2094],
            )
            .at(2),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_3,
                C0,
                [0.007, 0.0509, 0.0349],
            )
            .at(3),
            param(
                &[BOOMERANG_MODEL],
                BOOMERANG_TILE_3,
                C1,
                [0.0466, 0.2049, 0.2581],
            )
            .at(3),
            param(&[BOOMERANG_MODEL], BOOMERANG_TILE_3, C2, [0.22, 0.19, 0.2]).at(3),
            param(&[BOOMERANG_MODEL], BOOMERANG_TILE_3, C3, [0.06, 0.54, 0.28]).at(3),
            band_in(&icon::BOOMERANG, Part::hues((0.01, 0.08)), [128, 78, 51]),
            band_in(
                &icon::BOOMERANG,
                Part::hues((0.95, 0.01)).over(0.6),
                [163, 10, 10],
            )
            .at(1),
            band_in(&icon::BOOMERANG, Part::hues((0.3, 0.45)), [56, 134, 80]).at(2),
        ],
    },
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

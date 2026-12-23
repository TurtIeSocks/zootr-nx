//! Link himself: his tunics, his body and what he always wears.

use super::*;

/// A tunic icon's belt, by its hues: the vest has them too, higher up.
const fn belt(hues: Hues, floor: f32) -> Part {
    Part::hues(hues).over(floor).rows(0.73, 0.94)
}

/// The Goron Tunic's red, either side of 0. Its tan trim stays.
const RED: Hues = (0.9, 0.06);

/// A feather, clear of the black between its barbs.
const PLUME: Part = Part::hues(WOOD).over(0.1);

/// The Kokiri Tunic's green on its icons, whose vest shines nearly grey.
const VEST: Part = Part::hues((0.15, 0.55)).over(0.08);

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
];

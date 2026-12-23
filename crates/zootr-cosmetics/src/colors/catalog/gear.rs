//! What Link wields, wears by choice or carries.

use super::*;

/// The bow's red on its icons, clear of its orange wood.
const BOW_RED: Part = Part::hues((0.93, 0.035)).over(0.5);

/// A gauntlet's gem on its icon, clear of the leather.
const ICON_GEM: Part = Part::hues((0.93, 0.02)).over(0.6);

pub const PALETTES: &[Palette] = &[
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
        id: "bombs",
        // A Small Bomb Bag shows one too.
        label: "Bombs",
        group: Group::Gear,
        vanilla: &[[31, 32, 62]],
        names: &[],
        writes: &[
            band_in(&BOMB, Part::hues((0.58, 0.75)), [31, 32, 62]),
            band_in(
                &icon::BOMB,
                Part::hues((0.55, 0.9)).over(0.08),
                [42, 40, 70],
            )
            .like([31, 32, 62]),
        ],
    },
    Palette {
        id: "bombchus",
        label: "Bombchus",
        group: Group::Gear,
        vanilla: &[[39, 38, 88], [163, 135, 32]],
        names: &["Body", "Trim"],
        writes: &[
            band_in(&BOMBCHU, Part::hues((0.6, 0.75)), [39, 38, 88]),
            band_in(&BOMBCHU, Part::hues((0.08, 0.2)).over(0.35), [163, 135, 32]).at(1),
            band_in(&icon::BOMBCHU, Part::hues((0.6, 0.78)), [49, 45, 111]).like([39, 38, 88]),
            band_in(
                &icon::BOMBCHU,
                Part::hues((0.08, 0.2)).over(0.35),
                [185, 163, 41],
            )
            .like([163, 135, 32])
            .at(1),
        ],
    },
];

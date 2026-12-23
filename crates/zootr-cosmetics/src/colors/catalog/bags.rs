//! The bags that hold more as they grow, and the scales.

use super::*;

/// A bag's slots.
const SIZES: &[&str] = &["Small", "Medium", "Large"];

pub const PALETTES: &[Palette] = &[
    Palette {
        id: "bomb-bags",
        label: "Bomb Bags",
        group: Group::Bags,
        vanilla: &[[143, 88, 41], [142, 86, 39], [81, 78, 124]],
        names: SIZES,
        writes: &[
            band_in(
                &BOMB_BAG_SMALL,
                Part::hues((0.02, 0.13)).over(0.5),
                [143, 88, 41],
            ),
            band_in(
                &icon::BOMB_BAG_SMALL,
                Part::hues((0.02, 0.12)).over(0.2),
                [164, 101, 46],
            )
            .like([143, 88, 41]),
            band_in(
                &BOMB_BAG_MEDIUM,
                Part::hues((0.03, 0.13)).over(0.5),
                [142, 86, 39],
            )
            .at(1),
            band_in(
                &icon::BOMB_BAG_MEDIUM,
                Part::hues((0.03, 0.12)).over(0.3),
                [160, 98, 42],
            )
            .like([142, 86, 39])
            .at(1),
            band_in(
                &BOMB_BAG_LARGE,
                Part::hues((0.6, 0.75)).over(0.2),
                [81, 78, 124],
            )
            .at(2),
            band_in(
                &icon::BOMB_BAG_LARGE,
                Part::hues((0.6, 0.78)).over(0.12),
                [96, 90, 135],
            )
            .like([81, 78, 124])
            .at(2),
        ],
    },
    Palette {
        id: "quivers",
        // The arrows stay.
        label: "Quivers",
        group: Group::Bags,
        vanilla: &[[95, 77, 67], [117, 73, 47], [76, 80, 132]],
        names: SIZES,
        writes: &[
            band_in(
                &QUIVER_SMALL,
                Part::hues((0.95, 0.15)).over(0.1),
                [95, 77, 67],
            ),
            band_in(
                &icon::QUIVER_SMALL,
                Part::hues((0.95, 0.15))
                    .over(0.1)
                    .under(0.56)
                    .rows(0.3, 1.0),
                [117, 91, 76],
            )
            .like([95, 77, 67]),
            band_in(
                &QUIVER_MEDIUM,
                Part::hues((0.95, 0.12)).over(0.35),
                [117, 73, 47],
            )
            .at(1),
            band_in(
                &icon::QUIVER_MEDIUM,
                Part::hues((0.95, 0.12)).over(0.35).rows(0.42, 1.0),
                [131, 82, 50],
            )
            .like([117, 73, 47])
            .at(1),
            band_in(
                &QUIVER_LARGE,
                Part::hues((0.58, 0.75)).over(0.2),
                [76, 80, 132],
            )
            .at(2),
            band_in(
                &icon::QUIVER_LARGE,
                Part::hues((0.58, 0.78)).over(0.15),
                [56, 55, 113],
            )
            .like([76, 80, 132])
            .at(2),
        ],
    },
    Palette {
        id: "bullet-bags",
        label: "Bullet Bags",
        group: Group::Bags,
        vanilla: &[[147, 109, 65], [126, 67, 43], [124, 42, 30]],
        names: SIZES,
        writes: &[
            band_in(
                &BULLET_BAG_SMALL,
                Part::hues((0.02, 0.14)).over(0.3),
                [147, 109, 65],
            ),
            band_in(
                &icon::BULLET_BAG_SMALL,
                Part::hues((0.02, 0.135)).over(0.3),
                [156, 108, 52],
            )
            .like([147, 109, 65]),
            band_in(
                &BULLET_BAG_MEDIUM,
                Part::hues((0.99, 0.08)).over(0.4).under(0.8),
                [126, 67, 43],
            )
            .at(1),
            band_in(
                &icon::BULLET_BAG_MEDIUM,
                Part::hues((0.0, 0.1)).over(0.2),
                [141, 65, 38],
            )
            .like([126, 67, 43])
            .at(1),
            band_in(
                &BULLET_BAG_LARGE,
                Part::hues((0.98, 0.05)).over(0.6),
                [124, 42, 30],
            )
            .at(2),
            band_in(
                &icon::BULLET_BAG_LARGE,
                Part::hues((0.96, 0.07)).over(0.3),
                [146, 55, 39],
            )
            .like([124, 42, 30])
            .at(2),
        ],
    },
    Palette {
        id: "nut-bags",
        label: "Deku Nut Bags",
        group: Group::Bags,
        vanilla: &[[164, 122, 71], [142, 119, 44], [143, 139, 47]],
        names: SIZES,
        writes: &[
            band_in(
                &NUT_BAG_SMALL,
                Part::hues((0.05, 0.16)).over(0.3),
                [164, 122, 71],
            ),
            band_in(
                &icon::NUT_BAG_SMALL,
                Part::hues((0.05, 0.16)).over(0.3),
                [166, 128, 67],
            )
            .like([164, 122, 71]),
            band_in(
                &NUT_BAG_MEDIUM,
                Part::hues((0.11, 0.2)).over(0.4),
                [142, 119, 44],
            )
            .at(1),
            band_in(
                &icon::NUT_BAG_MEDIUM,
                Part::hues((0.1, 0.2)).over(0.4),
                [151, 126, 44],
            )
            .like([142, 119, 44])
            .at(1),
            band_in(
                &NUT_BAG_LARGE,
                Part::hues((0.14, 0.24)).over(0.4),
                [143, 139, 47],
            )
            .at(2),
            band_in(
                &icon::NUT_BAG_LARGE,
                Part::hues((0.135, 0.24)).over(0.35),
                [156, 150, 50],
            )
            .like([143, 139, 47])
            .at(2),
        ],
    },
    Palette {
        id: "stick-bags",
        // The sticks stay.
        label: "Deku Stick Bags",
        group: Group::Bags,
        vanilla: &[[152, 128, 89], [103, 50, 38], [115, 106, 42]],
        names: SIZES,
        writes: &[
            band_in(&STICK_BAG_SMALL, Part::hues((0.09, 0.16)), [152, 128, 89]),
            band_in(
                &icon::STICK_BAG_SMALL,
                Part::hues((0.08, 0.17))
                    .over(0.2)
                    .under(0.7)
                    .rows(0.27, 1.0),
                [186, 159, 106],
            )
            .like([152, 128, 89]),
            band_in(
                &STICK_BAG_MEDIUM,
                Part::hues((0.97, 0.04)).over(0.45),
                [103, 50, 38],
            )
            .at(1),
            band_in(
                &icon::STICK_BAG_MEDIUM,
                Part::hues((0.97, 0.045)).over(0.45),
                [147, 67, 47],
            )
            .like([103, 50, 38])
            .at(1),
            band_in(
                &STICK_BAG_LARGE,
                Part::hues((0.12, 0.4)).over(0.4),
                [115, 106, 42],
            )
            .at(2),
            band_in(
                &icon::STICK_BAG_LARGE,
                Part::hues((0.115, 0.4)).over(0.4),
                [162, 152, 55],
            )
            .like([115, 106, 42])
            .at(2),
        ],
    },
    Palette {
        id: "wallets",
        // The gems stay.
        label: "Wallets",
        group: Group::Bags,
        vanilla: &[[184, 129, 78], [154, 98, 43], [173, 100, 54]],
        names: SIZES,
        writes: &[
            band_in(
                &WALLET_SMALL,
                Part::hues((0.03, 0.105)).over(0.3),
                [184, 129, 78],
            ),
            band_in(
                &icon::WALLET_SMALL,
                Part::hues((0.02, 0.125)),
                [189, 142, 80],
            )
            .like([184, 129, 78]),
            band_in(
                &WALLET_MEDIUM,
                Part::hues((0.03, 0.11)).over(0.45),
                [154, 98, 43],
            )
            .at(1),
            band_in(
                &icon::WALLET_MEDIUM,
                Part::hues((0.03, 0.118)).over(0.35),
                [166, 107, 42],
            )
            .like([154, 98, 43])
            .at(1),
            band_in(
                &WALLET_LARGE,
                Part::hues((0.01, 0.09)).over(0.5),
                [173, 100, 54],
            )
            .at(2),
            band_in(
                &icon::WALLET_LARGE,
                Part::hues((0.98, 0.088)).over(0.3),
                [172, 95, 47],
            )
            .like([173, 100, 54])
            .at(2),
        ],
    },
    Palette {
        id: "scales",
        // The drop of water round a scale is its material's color.
        label: "Scales",
        group: Group::Bags,
        vanilla: &[[80, 143, 161], [150, 146, 81]],
        names: &["Silver", "Golden"],
        writes: &[
            tint_in(&SILVER_SCALE, Part::ALL, [80, 143, 161]),
            tint_in(&SILVER_SCALE_SHEEN, Part::ALL, [119, 140, 158]).like([80, 143, 161]),
            bubble(
                SILVER_BUBBLE,
                field::MT_WATER_DROP_INNER,
                [0.0, 0.6866, 1.0],
            ),
            tint_in(&icon::SILVER_SCALE, Part::ALL, [125, 166, 172]).like([80, 143, 161]),
            tint_in(&GOLD_SCALE, Part::ALL, [150, 146, 81]).at(1),
            tint_in(&GOLD_SCALE_SHEEN, Part::ALL, [189, 164, 98])
                .like([150, 146, 81])
                .at(1),
            bubble(
                GOLD_BUBBLE,
                field::MT_WATER_DROP_GOLD_INNER,
                [0.1764, 0.2379, 0.0],
            )
            .at(1),
            tint_in(&icon::GOLD_SCALE, Part::ALL, [162, 153, 117])
                .like([150, 146, 81])
                .at(1),
        ],
    },
];

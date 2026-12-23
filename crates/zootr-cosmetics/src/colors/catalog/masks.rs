//! The masks. The ones in the shop and on people wear the same textures, so
//! they follow.

use super::*;

pub const PALETTES: &[Palette] = &[
    Palette {
        id: "keaton-mask",
        label: "Keaton Mask",
        group: Group::Masks,
        vanilla: &[[168, 123, 30]],
        names: &[],
        writes: &[
            band_in(
                &KEATON_MASK,
                Part::hues((0.09, 0.18)).over(0.5),
                [168, 123, 30],
            ),
            band_in(
                &icon::KEATON_MASK,
                Part::hues((0.08, 0.2)).over(0.2),
                [178, 144, 32],
            )
            .like([168, 123, 30]),
        ],
    },
    Palette {
        id: "skull-mask",
        label: "Skull Mask",
        group: Group::Masks,
        vanilla: &[[159, 144, 124]],
        names: &[],
        writes: &[
            tint_in(&SKULL_MASK, Part::ALL, [159, 144, 124]),
            tint_in(&icon::SKULL_MASK, Part::ALL, [197, 186, 166]).like([159, 144, 124]),
        ],
    },
    Palette {
        id: "spooky-mask",
        label: "Spooky Mask",
        group: Group::Masks,
        vanilla: &[[84, 57, 41]],
        names: &[],
        writes: &[
            band_in(&SPOOKY_MASK, Part::hues((0.95, 0.2)), [84, 57, 41]),
            band_in(
                &icon::SPOOKY_MASK,
                Part::hues((0.95, 0.2)).over(0.08),
                [119, 72, 49],
            )
            .like([84, 57, 41]),
        ],
    },
    Palette {
        id: "bunny-hood",
        label: "Bunny Hood",
        group: Group::Masks,
        vanilla: &[[170, 157, 79]],
        names: &[],
        writes: &[
            band_in(
                &BUNNY_HOOD,
                Part::hues((0.1, 0.25)).over(0.3),
                [170, 157, 79],
            ),
            band_in(
                &icon::BUNNY_HOOD,
                Part::hues((0.1, 0.25)).over(0.3),
                [163, 149, 65],
            )
            .like([170, 157, 79]),
        ],
    },
    Palette {
        id: "goron-mask",
        label: "Goron Mask",
        group: Group::Masks,
        vanilla: &[[167, 114, 50]],
        names: &[],
        writes: &[
            band_in(
                &GORON_MASK,
                Part::hues((0.04, 0.15)).over(0.5),
                [167, 114, 50],
            ),
            band_in(
                &icon::GORON_MASK,
                Part::hues((0.04, 0.15)).over(0.55),
                [183, 134, 43],
            )
            .like([167, 114, 50]),
        ],
    },
    Palette {
        id: "zora-mask",
        // Its teal fins and eyes stay.
        label: "Zora Mask",
        group: Group::Masks,
        vanilla: &[[184, 169, 162]],
        names: &[],
        writes: &[
            tint_in(
                &ZORA_MASK,
                Part::hues((0.85, 0.2)).over(-1.0).under(0.22),
                [184, 169, 162],
            ),
            tint_in(
                &icon::ZORA_MASK,
                Part::hues((0.85, 0.2)).over(-1.0).under(0.62),
                [187, 173, 164],
            )
            .like([184, 169, 162]),
        ],
    },
    Palette {
        id: "gerudo-mask",
        label: "Gerudo Mask",
        group: Group::Masks,
        vanilla: &[[154, 70, 34]],
        names: &[],
        writes: &[
            band_in(
                &GERUDO_MASK,
                Part::hues((0.97, 0.09)).over(0.6),
                [154, 70, 34],
            ),
            band_in(
                &icon::GERUDO_MASK,
                Part::hues((0.97, 0.09)).over(0.45),
                [153, 63, 27],
            )
            .like([154, 70, 34]),
        ],
    },
    Palette {
        id: "mask-of-truth",
        // Its red marks.
        label: "Mask of Truth",
        group: Group::Masks,
        vanilla: &[[187, 51, 51]],
        names: &[],
        writes: &[
            band_in(
                &MASK_OF_TRUTH,
                Part::hues((0.93, 0.05)).over(0.4),
                [187, 51, 51],
            ),
            band_in(
                &icon::MASK_OF_TRUTH,
                Part::hues((0.93, 0.05)).over(0.5),
                [184, 36, 33],
            )
            .like([187, 51, 51]),
        ],
    },
];

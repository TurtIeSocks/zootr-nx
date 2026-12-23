//! Epona, grown and young.

use super::*;

pub const PALETTES: &[Palette] = &[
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
];

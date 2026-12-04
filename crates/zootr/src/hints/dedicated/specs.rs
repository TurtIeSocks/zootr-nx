//! The hint table: every dedicated hint, each beside its own setting, and
//! the line it takes over. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use super::{At, DIARY, Line, Names, Spec};
use crate::known::{actor, item, scene};

/// Every dedicated hint, each beside its own setting.
///
/// The gold skulltula family is cured from the bottom up: the level module
/// keeps each cursed son while the token count is under his own threshold,
/// so the fifth son is freed at 10, the fourth at 20, the third at 30, the
/// second at 40 and the first at 50. Each says his own `Talk_00` while
/// cursed, before he's freed, which is when a token hint is worth reading.
///
/// The Temple of Time legend names each sage by where they woke, which says
/// which medallion that line hints for. The Light Medallion is Rauru's and
/// stays out of the legend.
pub const SPECS: &[Spec] = &[
    Spec {
        id: crate::settings::DAMPES_DIARY,
        file: DIARY,
        lines: &[Line {
            at: At::Label("Talk_02"),
            names: Names::Where(item::HOOKSHOT),
            home: None,
            frame: "Whoever reads this: the {item} I keep waits in {area}.\n--Dampé",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_10,
        file: actor::NPC_SKULL_CHILD_005,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 10"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\nBring 10 tokens and my family will give you {item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_20,
        file: actor::NPC_SKULL_CHILD_004,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 20"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\nBring 20 tokens and my family will give you {item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_30,
        file: actor::NPC_SKULL_CHILD_003,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 30"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\nBring 30 tokens and my family will give you {item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_40,
        file: actor::NPC_SKULL_CHILD_002,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 40"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\nBring 40 tokens and my family will give you {item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_50,
        file: actor::NPC_SKULL_CHILD_001,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 50"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\nBring 50 tokens and my family will give you {item}.",
        }],
    },
    Spec {
        id: crate::settings::TOKEN_100,
        file: actor::NPC_SKULL_DAD,
        lines: &[Line {
            at: At::Label("Talk_405"),
            names: Names::What("House of Skulltula: 100"),
            home: None,
            frame: "And one last gift for 100 tokens: {item}.",
        }],
    },
    Spec {
        id: crate::settings::ALTAR,
        file: scene::TIME_TEMPLE_0055,
        lines: &[
            Line {
                at: At::Scene("0006"),
                names: Names::Where(item::MEDAL_FOREST),
                home: None,
                frame: "\"One in the deep forest.\nThe {item} waits in {area}.",
            },
            Line {
                at: At::Scene("0007"),
                names: Names::Where(item::MEDAL_FIRE),
                home: None,
                frame: "\"One on the high mountain.\nThe {item} waits in {area}.",
            },
            Line {
                at: At::Scene("0008"),
                names: Names::Where(item::MEDAL_WATER),
                home: None,
                frame: "\"One beneath the vast lake.\nThe {item} waits in {area}.",
            },
            Line {
                at: At::Scene("0009"),
                names: Names::Where(item::MEDAL_SHADOW),
                home: None,
                frame: "\"One within the dark tomb.\nThe {item} waits in {area}.",
            },
            Line {
                at: At::Scene("0010"),
                names: Names::Where(item::MEDAL_SPIRIT),
                home: None,
                frame: "\"One upon the harsh sands.\nThe {item} waits in {area}.",
            },
        ],
    },
    Spec {
        id: crate::settings::ZELDA_ARROWS,
        file: scene::TIME_TEMPLE_0125,
        lines: &[Line {
            at: At::Scene("Text_014_b"),
            names: Names::Where(item::ARROW_LIGHT),
            home: Some("Light Arrows"),
            frame: "The sacred light arrows were not mine to give.\nThey wait in {area}.",
        }],
    },
    Spec {
        id: crate::settings::GANONDORF,
        file: scene::TIME_TEMPLE_0135,
        lines: &[Line {
            at: At::Scene("Text_028_b"),
            names: Names::Where(item::ARROW_LIGHT),
            home: Some("Light Arrows"),
            frame: "Prepare yourself, child.\nThe light arrows you will need wait in {area}.",
        }],
    },
    Spec {
        id: crate::settings::OCARINA_TIME,
        file: scene::TIME_TEMPLE_0120,
        lines: &[Line {
            at: At::Scene("Text_001_b"),
            names: Names::Where(item::OCARINA_TIME),
            home: Some("Zelda"),
            frame: "I meant to entrust the Ocarina of Time to you then.\nIt waits in {area}.",
        }],
    },
    Spec {
        id: crate::settings::MIDO,
        file: actor::NPC_KOKIRI_MIDO_CHILD,
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::Where(item::SWORD_KOKIRI),
            // Mido blocks the way in; the sword's own check is a chest in
            // the forest, so his line never sits at it.
            home: None,
            frame: "Stop right there, Mr. No Fairy!\nThe {item} you need waits in {area}.",
        }],
    },
    Spec {
        id: crate::settings::BIGGORON,
        file: actor::NPC_GORON_BIGGORON_ADULT,
        lines: &[Line {
            at: At::Label("Talk_312"),
            names: Names::Where(item::SWORD_BIGGORON),
            home: Some("Biggoron"),
            frame: "The {item} you ordered is not mine to give.\nIt waits in {area}.",
        }],
    },
];

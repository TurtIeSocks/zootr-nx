//! The hint table: every dedicated hint, each beside its own setting, and
//! the line it takes over. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use super::{At, DIARY, Line, Names, Spec};
use crate::boss_doors;
use crate::check_point;
use crate::dungeon::Dungeon;
use crate::known::{actor, field, flow, item, scene};
use crate::mido;
use crate::settings::Setting;
use crate::trial_doors;

/// One of the stone bird's lines: the hour it tells at `label`, as the
/// game's English says it, then where this seed's Sun's Song is. The hour
/// is the game's first page word for word, so it keeps its colour.
macro_rules! hour {
    ($label:literal, $said:literal) => {
        Line {
            at: At::Label($label),
            names: Names::Where(item::MELODY_SUN_SONG),
            home: None,
            frame: concat!($said, "\n\nThe {item} waits {where}."),
        }
    };
}

/// What A at a trial's bars says: the medallion that opens them, then where
/// this seed's is.
macro_rules! barred {
    ($label:expr, $medallion:expr) => {
        Line {
            at: At::Label($label),
            names: Names::Where($medallion),
            home: None,
            frame: "Only the {item} opens this door.\n\nIt waits {where}.",
        }
    };
}

/// What A at a chained boss door says of a key: which opens it (`$says`, as
/// `boss_doors` has it), then where this seed's waits, or the ring it's on.
macro_rules! chained {
    ($label:expr, $dungeon:ident, $says:literal) => {
        [
            Line {
                at: At::Label($label),
                names: Names::BossKey(Dungeon::$dungeon),
                home: None,
                frame: concat!($says, "\n\nIt waits {where}."),
            },
            Line {
                at: At::Label($label),
                names: Names::BossKeyRing(Dungeon::$dungeon),
                home: None,
                frame: concat!($says, "\n\nIt's on the {item}, which waits {where}."),
            },
        ]
    };
}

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
///
/// The stone bird at Hyrule Castle tells the hour, one line for each of
/// its eight, and each keeps the hour as its first page.
pub const SPECS: &[Spec] = &[
    Spec {
        id: Setting::DampesDiary,
        file: DIARY.name(),
        lines: &[Line {
            at: At::Label("Talk_02"),
            names: Names::Where(item::HOOKSHOT),
            home: None,
            frame: "Whoever reads this: my {item}\nwaits {where}. --Dampé",
        }],
    },
    Spec {
        id: Setting::TenTokenHint,
        file: actor::NPC_SKULL_CHILD_005.name(),
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 10"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 10 tokens:\n{item}.",
        }],
    },
    Spec {
        id: Setting::TwentyTokenHint,
        file: actor::NPC_SKULL_CHILD_004.name(),
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 20"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 20 tokens:\n{item}.",
        }],
    },
    Spec {
        id: Setting::ThirtyTokenHint,
        file: actor::NPC_SKULL_CHILD_003.name(),
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 30"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 30 tokens:\n{item}.",
        }],
    },
    Spec {
        id: Setting::FortyTokenHint,
        file: actor::NPC_SKULL_CHILD_002.name(),
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 40"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 40 tokens:\n{item}.",
        }],
    },
    Spec {
        id: Setting::FiftyTokenHint,
        file: actor::NPC_SKULL_CHILD_001.name(),
        lines: &[Line {
            at: At::Label("Talk_00"),
            names: Names::What("House of Skulltula: 50"),
            home: None,
            frame: "Yeaaarrgh! I'm cursed!\n\nMy family's gift for 50 tokens:\n{item}.",
        }],
    },
    Spec {
        id: Setting::HundredTokenHint,
        file: actor::NPC_SKULL_DAD.name(),
        lines: &[Line {
            at: At::Label("Talk_405"),
            names: Names::What("House of Skulltula: 100"),
            home: None,
            frame: "And one last gift for 100 tokens: {item}.",
        }],
    },
    Spec {
        id: Setting::AltarHint,
        file: scene::TIME_TEMPLE_0055.name(),
        lines: &[
            Line {
                at: At::Scene("0006"),
                names: Names::Where(item::MEDAL_FOREST),
                home: None,
                frame: "\"One in the deep forest.\n\nThe {item} waits {where}.",
            },
            Line {
                at: At::Scene("0007"),
                names: Names::Where(item::MEDAL_FIRE),
                home: None,
                frame: "\"One on the high mountain.\n\nThe {item} waits {where}.",
            },
            Line {
                at: At::Scene("0008"),
                names: Names::Where(item::MEDAL_WATER),
                home: None,
                frame: "\"One beneath the vast lake.\n\nThe {item} waits {where}.",
            },
            Line {
                at: At::Scene("0009"),
                names: Names::Where(item::MEDAL_SHADOW),
                home: None,
                frame: "\"One within the dark tomb.\n\nThe {item} waits {where}.",
            },
            Line {
                at: At::Scene("0010"),
                names: Names::Where(item::MEDAL_SPIRIT),
                home: None,
                frame: "\"One upon the harsh sands.\n\nThe {item} waits {where}.",
            },
        ],
    },
    Spec {
        id: Setting::ZeldaLightArrowsHint,
        file: scene::TIME_TEMPLE_0125.name(),
        lines: &[Line {
            at: At::Subtitle("Text_014_b"),
            names: Names::Where(item::ARROW_LIGHT),
            home: Some("Light Arrows"),
            frame: "The sacred light arrows are not mine to give.\nThey wait {where}.",
        }],
    },
    Spec {
        id: Setting::GanondorfHint,
        file: scene::TIME_TEMPLE_0135.name(),
        lines: &[Line {
            at: At::Subtitle("Text_028_b"),
            names: Names::Where(item::ARROW_LIGHT),
            home: Some("Light Arrows"),
            frame: "Prepare yourself, child. The light arrows\n{where} will not save you.",
        }],
    },
    Spec {
        id: Setting::OcarinaOfTimeHint,
        file: field::TIME_TEMPLE_0120,
        lines: &[Line {
            at: At::Subtitle("Text_001_b"),
            names: Names::Where(item::OCARINA_TIME),
            home: Some("Zelda"),
            frame: "I meant to entrust the Ocarina of Time to you.\nIt waits {where}.",
        }],
    },
    Spec {
        id: Setting::MidoHint,
        file: actor::NPC_KOKIRI_MIDO_CHILD.name(),
        // The sword's own check is a chest in the forest, so his lines never
        // sit at it.
        lines: &[
            // His first talk, as he blocks the way in.
            Line {
                at: At::Label("Talk_00"),
                names: Names::Where(item::SWORD_KOKIRI),
                home: None,
                frame: "Stop right there, Mr. No Fairy!\n\nThe {item} you need waits {where}.",
            },
            // Every other one.
            Line {
                at: At::Label(mido::HINT),
                names: Names::Where(item::SWORD_KOKIRI),
                home: None,
                frame: "The {item} you need waits {where}.",
            },
        ],
    },
    Spec {
        id: Setting::BiggoronHint,
        file: actor::NPC_GORON_BIGGORON_ADULT.name(),
        lines: &[Line {
            at: At::Label("Talk_312"),
            names: Names::Where(item::SWORD_BIGGORON),
            home: Some("Biggoron"),
            frame: "The {item} you ordered isn't heeere...\nIt waits {where}.",
        }],
    },
    Spec {
        id: Setting::MaskShopHint,
        file: flow::SIGNBOARD_WOOD.name(),
        lines: &[
            Line {
                at: At::Label("HrlCity_001"),
                names: Names::What("Deku Theater: Skull Mask"),
                home: None,
                frame: "Deku Theater prize for the Skull Mask:\n{item}.",
            },
            Line {
                at: At::Label("HrlCity_001"),
                names: Names::What("Deku Theater: Mask of Truth"),
                home: None,
                frame: "Deku Theater prize for the Mask of Truth:\n{item}.",
            },
        ],
    },
    Spec {
        id: Setting::StoneBirdHint,
        file: flow::STONE_BIRD_STATUE.name(),
        lines: &[
            hour!("Talk_01", "Soon it will be morning."),
            hour!("Talk_02", "It is now morning."),
            hour!("Talk_03", "Soon it will be midday."),
            hour!("Talk_04", "It is now midday."),
            hour!("Talk_05", "Soon it will be evening."),
            hour!("Talk_06", "It is now evening."),
            hour!("Talk_07", "Soon it will be night."),
            hour!("Talk_08", "It is now night."),
        ],
    },
    Spec {
        id: Setting::TrialsNeedMedallions,
        file: check_point::FILE.name(),
        lines: &[
            barred!(trial_doors::FOREST, item::MEDAL_FOREST),
            barred!(trial_doors::FIRE, item::MEDAL_FIRE),
            barred!(trial_doors::WATER, item::MEDAL_WATER),
            barred!(trial_doors::SPIRIT, item::MEDAL_SPIRIT),
            barred!(trial_doors::SHADOW, item::MEDAL_SHADOW),
            barred!(trial_doors::LIGHT, item::MEDAL_LIGHT),
        ],
    },
    Spec {
        id: Setting::BossDoorHints,
        file: check_point::FILE.name(),
        lines: CHAINED.as_flattened(),
    },
];

/// The chained boss doors' lines, each door's two together.
const CHAINED: &[[Line; 2]] = &[
    chained!(
        boss_doors::FOREST,
        ForestTemple,
        "Only the Forest Temple's Boss Key opens this door."
    ),
    chained!(
        boss_doors::FIRE,
        FireTemple,
        "Only the Fire Temple's Boss Key opens this door."
    ),
    chained!(
        boss_doors::WATER,
        WaterTemple,
        "Only the Water Temple's Boss Key opens this door."
    ),
    chained!(
        boss_doors::SHADOW,
        ShadowTemple,
        "Only the Shadow Temple's Boss Key opens this door."
    ),
    chained!(
        boss_doors::SPIRIT,
        SpiritTemple,
        "Only the Spirit Temple's Boss Key opens this door."
    ),
    chained!(
        boss_doors::CASTLE,
        GanonsCastle,
        // One letter too long for a hint's line, so it breaks here.
        "Only Ganondorf's Castle's Boss Key\nopens this door."
    ),
];

//! The hint table: every dedicated hint, each beside its own setting, and
//! the line it takes over. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use super::{At, DIARY, Line, Names, Spec};
use crate::altar;
use crate::boss_doors;
use crate::castle_sheik;
use crate::check_point;
use crate::dungeon::Dungeon;
use crate::known::{actor, flow, item};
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

/// A page the Temple of Time's altar adds to its line at `label`: where this
/// seed's `item` is.
macro_rules! altar {
    ($label:expr, $item:expr) => {
        Line {
            at: At::After($label),
            names: Names::Where($item),
            home: None,
            frame: "The {item} waits {where}.",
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
        file: altar::FILE.name(),
        lines: &[
            altar!(altar::STONES, item::STONE_FOREST),
            altar!(altar::STONES, item::STONE_FIRE),
            altar!(altar::STONES, item::STONE_WATER),
            altar!(altar::MEDALLIONS, item::MEDAL_LIGHT),
            altar!(altar::MEDALLIONS, item::MEDAL_FOREST),
            altar!(altar::MEDALLIONS, item::MEDAL_FIRE),
            altar!(altar::MEDALLIONS, item::MEDAL_WATER),
            altar!(altar::MEDALLIONS, item::MEDAL_SHADOW),
            altar!(altar::MEDALLIONS, item::MEDAL_SPIRIT),
        ],
    },
    Spec {
        id: Setting::SheikLightArrowsHint,
        file: check_point::FILE.name(),
        lines: &[Line {
            at: At::Label(castle_sheik::HINT),
            names: Names::Where(item::ARROW_LIGHT),
            home: None,
            frame: "Only the Light Arrows can stop Ganondorf.\n\nThey wait {where}.",
        }],
    },
    Spec {
        id: Setting::OcarinaOfTimeHint,
        file: actor::NPC_HYLIA_ZELDA_CHILD.name(),
        // The ocarina among what she says Link needs, until she flees.
        lines: &[Line {
            at: At::Label("Talk_11"),
            names: Names::Where(item::OCARINA_TIME),
            home: Some("Zelda"),
            frame: "The ocarina was entrusted to the royal family of\nHyrule by the ancient sage.\n\nIt waits {where}.",
        }],
    },
    // The soldier hurt as she fled, who lies in the Market after it.
    Spec {
        id: Setting::OcarinaOfTimeHint,
        file: actor::NPC_HYLIA_SOLDIER_004_CHILD.name(),
        lines: &[
            // His first talk.
            Line {
                at: At::Label("Talk_01"),
                names: Names::Where(item::OCARINA_TIME),
                home: Some("Zelda"),
                frame: "That green tunic... You're the...boy from the\nforest, aren't you?\n\nPrincess Zelda wanted you to have the Ocarina of Time...\n\nIt waits {where}.",
            },
            // The end of every other one.
            Line {
                at: At::Label("Talk_05"),
                names: Names::Where(item::OCARINA_TIME),
                home: Some("Zelda"),
                frame: "Princess Zelda wanted you to have the Ocarina of Time...\n\nIt waits {where}.",
            },
        ],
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

//! The hint table: every dedicated hint, each beside its own setting, and
//! the line it takes over. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use super::tellers;
use super::{At, Line, Names, Said, Spec};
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
            by: tellers::STONE_BIRD,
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
    ($by:ident, $label:expr, $item:expr) => {
        Line {
            by: tellers::$by,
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
    ($by:ident, $label:expr, $medallion:expr) => {
        Line {
            by: tellers::$by,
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
    ($by:ident, $label:expr, $dungeon:ident, $says:literal) => {
        [
            Line {
                by: tellers::$by,
                at: At::Label($label),
                names: Names::BossKey(Dungeon::$dungeon),
                home: None,
                frame: concat!($says, "\n\nIt waits {where}."),
            },
            Line {
                by: tellers::$by,
                at: At::Label($label),
                names: Names::BossKeyRing(Dungeon::$dungeon),
                home: None,
                frame: concat!($says, "\n\nIt's on the {item}, which waits {where}."),
            },
        ]
    };
}

/// The gravekeeper's diary as one age reads it: its second entry, which tells
/// adult Link of the keepsake and child Link of the tour's new spots.
macro_rules! diary {
    ($diary:expr) => {
        Spec {
            id: Setting::DampesDiary,
            file: $diary.name(),
            said: Said::In($diary.flow()),
            lines: &[Line {
                by: tellers::DIARY,
                at: At::Label("Talk_02"),
                names: Names::Where(item::HOOKSHOT),
                home: None,
                frame: "Whoever reads this: my {item}\nwaits {where}. --Dampé",
            }],
        }
    };
}

/// What a cursed son says while cursed: what his family gives for `$count`
/// tokens.
macro_rules! cursed {
    ($id:ident, $by:ident, $son:expr, $count:literal) => {
        Spec {
            id: Setting::$id,
            file: $son.name(),
            said: Said::In($son.flow()),
            lines: &[Line {
                by: tellers::$by,
                at: At::Label("Talk_00"),
                names: Names::What(concat!("House of Skulltula: ", $count)),
                home: None,
                frame: concat!(
                    "Yeaaarrgh! I'm cursed!\n\nMy family's gift for ",
                    $count,
                    " tokens:\n{item}."
                ),
            }],
        }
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
    diary!(actor::DIARY_HYLIA_DAMPE_ADULT),
    diary!(actor::DIARY_HYLIA_DAMPE_CHILD),
    cursed!(TenTokenHint, TEN_TOKENS, actor::NPC_SKULL_CHILD_005, "10"),
    cursed!(
        TwentyTokenHint,
        TWENTY_TOKENS,
        actor::NPC_SKULL_CHILD_004,
        "20"
    ),
    cursed!(
        ThirtyTokenHint,
        THIRTY_TOKENS,
        actor::NPC_SKULL_CHILD_003,
        "30"
    ),
    cursed!(
        FortyTokenHint,
        FORTY_TOKENS,
        actor::NPC_SKULL_CHILD_002,
        "40"
    ),
    cursed!(
        FiftyTokenHint,
        FIFTY_TOKENS,
        actor::NPC_SKULL_CHILD_001,
        "50"
    ),
    Spec {
        id: Setting::HundredTokenHint,
        file: actor::NPC_SKULL_DAD.name(),
        said: Said::In(flow::GATHERING_TOKEN_GOLD),
        lines: &[Line {
            by: tellers::HUNDRED_TOKENS,
            at: At::Label("Talk_405"),
            names: Names::What("House of Skulltula: 100"),
            home: None,
            frame: "And one last gift for 100 tokens: {item}.",
        }],
    },
    Spec {
        id: Setting::AltarHint,
        file: altar::FILE.name(),
        said: Said::In(altar::FLOW),
        lines: &[
            altar!(ALTAR_CHILD, altar::STONES, item::STONE_FOREST),
            altar!(ALTAR_CHILD, altar::STONES, item::STONE_FIRE),
            altar!(ALTAR_CHILD, altar::STONES, item::STONE_WATER),
            altar!(ALTAR_CHILD, altar::STONES, item::MELODY_TIME_SONG),
            altar!(ALTAR_ADULT, altar::MEDALLIONS, item::MEDAL_LIGHT),
            altar!(ALTAR_ADULT, altar::MEDALLIONS, item::MEDAL_FOREST),
            altar!(ALTAR_ADULT, altar::MEDALLIONS, item::MEDAL_FIRE),
            altar!(ALTAR_ADULT, altar::MEDALLIONS, item::MEDAL_WATER),
            altar!(ALTAR_ADULT, altar::MEDALLIONS, item::MEDAL_SHADOW),
            altar!(ALTAR_ADULT, altar::MEDALLIONS, item::MEDAL_SPIRIT),
        ],
    },
    Spec {
        id: Setting::SheikLightArrowsHint,
        file: check_point::FILE.name(),
        said: Said::In(castle_sheik::FLOW),
        lines: &[Line {
            by: tellers::SHEIK,
            at: At::Label(castle_sheik::HINT),
            names: Names::Where(item::ARROW_LIGHT),
            home: None,
            frame: "Only the Light Arrows can stop Ganondorf.\n\nThey wait {where}.",
        }],
    },
    Spec {
        id: Setting::OcarinaOfTimeHint,
        file: actor::NPC_HYLIA_ZELDA_CHILD.name(),
        said: Said::In(actor::NPC_HYLIA_ZELDA_CHILD.flow()),
        // The ocarina among what she says Link needs, until she flees.
        lines: &[Line {
            by: tellers::OCARINA,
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
        said: Said::In(actor::NPC_HYLIA_SOLDIER_004_CHILD.flow()),
        lines: &[
            // His first talk.
            Line {
                by: tellers::OCARINA,
                at: At::Label("Talk_01"),
                names: Names::Where(item::OCARINA_TIME),
                home: Some("Zelda"),
                frame: "That green tunic... You're the...boy from the\nforest, aren't you?\n\nPrincess Zelda wanted you to have the Ocarina of Time...\n\nIt waits {where}.",
            },
            // The end of every other one.
            Line {
                by: tellers::OCARINA,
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
        said: Said::In(actor::NPC_KOKIRI_MIDO_CHILD.flow()),
        // The sword's own check is a chest in the forest, so his lines never
        // sit at it.
        lines: &[
            // His first talk, as he blocks the way in.
            Line {
                by: tellers::MIDO,
                at: At::Label("Talk_00"),
                names: Names::Where(item::SWORD_KOKIRI),
                home: None,
                frame: "Stop right there, Mr. No Fairy!\n\nThe {item} you need waits {where}.",
            },
            // Every other one.
            Line {
                by: tellers::MIDO,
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
        said: Said::In(actor::NPC_GORON_BIGGORON_ADULT.flow()),
        lines: &[Line {
            by: tellers::BIGGORON,
            at: At::Label("Talk_312"),
            names: Names::Where(item::SWORD_BIGGORON),
            home: Some("Biggoron"),
            frame: "The {item} you ordered isn't heeere...\nIt waits {where}.",
        }],
    },
    Spec {
        id: Setting::MaskShopHint,
        file: flow::SIGNBOARD_WOOD.name(),
        said: Said::At(
            flow::SUB_EVENT_MASK_SALESMAN,
            flow::SIGNBOARD_CHECK_MASK_SALESMAN_HRL_CITY_001.entry(),
        ),
        lines: &[
            Line {
                by: tellers::MASK_SHOP,
                at: At::Label("HrlCity_001"),
                names: Names::What("Deku Theater: Skull Mask"),
                home: None,
                frame: "Deku Theater prize for the Skull Mask:\n{item}.",
            },
            Line {
                by: tellers::MASK_SHOP,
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
        said: Said::In(flow::STONE_BIRD_STATUE),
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
        said: Said::In(check_point::FLOW),
        lines: &[
            barred!(FOREST_TRIAL, trial_doors::FOREST, item::MEDAL_FOREST),
            barred!(FIRE_TRIAL, trial_doors::FIRE, item::MEDAL_FIRE),
            barred!(WATER_TRIAL, trial_doors::WATER, item::MEDAL_WATER),
            barred!(SPIRIT_TRIAL, trial_doors::SPIRIT, item::MEDAL_SPIRIT),
            barred!(SHADOW_TRIAL, trial_doors::SHADOW, item::MEDAL_SHADOW),
            barred!(LIGHT_TRIAL, trial_doors::LIGHT, item::MEDAL_LIGHT),
        ],
    },
    Spec {
        id: Setting::BossDoorHints,
        file: check_point::FILE.name(),
        said: Said::In(check_point::FLOW),
        lines: CHAINED.as_flattened(),
    },
];

/// The chained boss doors' lines, each door's two together.
const CHAINED: &[[Line; 2]] = &[
    chained!(
        FOREST_DOOR,
        boss_doors::FOREST,
        ForestTemple,
        "Only the Forest Temple's Boss Key opens this door."
    ),
    chained!(
        FIRE_DOOR,
        boss_doors::FIRE,
        FireTemple,
        "Only the Fire Temple's Boss Key opens this door."
    ),
    chained!(
        WATER_DOOR,
        boss_doors::WATER,
        WaterTemple,
        "Only the Water Temple's Boss Key opens this door."
    ),
    chained!(
        SHADOW_DOOR,
        boss_doors::SHADOW,
        ShadowTemple,
        "Only the Shadow Temple's Boss Key opens this door."
    ),
    chained!(
        SPIRIT_DOOR,
        boss_doors::SPIRIT,
        SpiritTemple,
        "Only the Spirit Temple's Boss Key opens this door."
    ),
    chained!(
        CASTLE_DOOR,
        boss_doors::CASTLE,
        GanonsCastle,
        // One letter too long for a hint's line, so it breaks here.
        "Only Ganondorf's Castle's Boss Key\nopens this door."
    ),
];

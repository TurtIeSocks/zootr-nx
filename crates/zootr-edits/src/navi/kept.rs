use crate::known::{EntryName, FlowName, entry, flow, scene};

/// Entries that do make Navi talk, and are left alone: she answers what Link
/// asked or checked, speaks inside a conversation he started, or the talk is
/// the get, the menu or the scene he chose. Each row says which.
pub const ASKED: [(&FlowName, &[&EntryName]); 15] = [
    // The Melody of Shine scene's own lines, reached from the sages' flow.
    (flow::ALL_SAGE, &[entry::MELODY_OF_SHINE]),
    // Navi's lines inside the Darunia Jr. conversation.
    (
        flow::SAGE_OF_FIRE,
        &[
            entry::READY_NPC_GORON_DARUNIA_JR_ADULT_TALK,
            entry::STEP01_NPC_GORON_DARUNIA_JR_ADULT_TALK,
            entry::STEP02_NPC_GORON_DARUNIA_JR_ADULT_TALK,
            entry::STEP01_NPC_GORON_DARUNIA_JR_ADULT_BOMB_HIT,
            entry::STEP02_DARUNIA_JR_FIRST_TALK,
        ],
    ),
    // Navi's lines inside the King Zora and Impa conversations.
    (flow::SAGE_OF_WATER, &[entry::KING_ZORA_FROZEN_TALK]),
    (
        flow::GET_STONE_OF_WATER,
        &[
            entry::STEP01_NPC_ZORA_KING_ZORA_CHILD_TALK,
            entry::STONE_OF_WATER_TALK_WITH_IMPA,
        ],
    ),
    // What Ingo's race ends with, and the big goron's own line.
    (
        flow::GET_EPONA,
        &[
            entry::AFTER_WON_GAMBLE_RACE_NPC_HYLIA_INGO_002_ADULT_TALK,
            entry::SUB_EVENT_AFTER_WON_GAMBLE_RACE_OCARINA_WARP,
        ],
    ),
    // Link checking something himself: the door, the stone, the soil, the
    // gauntlet.
    (flow::GET_STONE_OF_FIRE, &[flow::CHECK_DARUNIA_DOOR.entry()]),
    (flow::DOOR_OF_TIME, &[flow::CHECK_SPIRIT_STONE_BASE.entry()]),
    (
        flow::FIELD_PLANT_MAGIC_BEAN,
        &[
            entry::CHECK_SOIL,
            flow::CHECK_SOIL_01.entry(),
            flow::CHECK_SOIL_ZORA_RIVER.entry(),
        ],
    ),
    (
        flow::NAVI_TIPS,
        &[
            entry::GAUNTLET_00,
            entry::GAUNTLET_01,
            entry::GAUNTLET_02,
            entry::GAUNTLET_03,
        ],
    ),
    // The warp-out menu Link opens at a boss room's light.
    (
        flow::COMMON_DUNGEON_WARP_FROM_BOSS_AREA,
        &[
            entry::DUNGEON_WARP_CHOICES,
            entry::DUNGEON_WARP_CHOICES_BASIC,
            entry::DUNGEON_WARP_CHOICES_SEQUENCE,
            entry::DUNGEON_WARP_CHOICES_SPIRIT_TEMPLE,
        ],
    ),
    // The Kokiri egg's own get, the owl's own line, the amiibo guide the
    // tutorial setting already covers, and Saria's Song's own scene.
    (
        flow::GET_IN_EVENT_EGG_HATCHE,
        &[flow::GET_IN_EVENT_EGG_HATCHE.entry()],
    ),
    (
        flow::GOTO_HYRULE_CASTLE,
        &[entry::GOTO_HYRULE_CASTLE_KAEPORA_00],
    ),
    (
        flow::OPEN_ACTION_GUIDE_FOR_ASSIGN_AMIIBO,
        &[entry::ENTRY_POINT0],
    ),
    (scene::SY_OCARINA_SARIA_SONG, &[entry::SARIA_SONG]),
    // The guide Skulltula Dad opens at each token count sits inside his own
    // conversation, whose Yes/No prompts Quiet can't settle.
    (
        flow::GATHERING_TOKEN_GOLD,
        &[
            entry::READY_TALK_SKULL_DAD,
            entry::FINISH_TALK_SKULL_DAD,
            entry::REWARD10,
            entry::REWARD20,
            entry::REWARD100,
        ],
    ),
];

/// Flows where every Navi talk is Link's doing: an NPC's own conversation, a
/// shop's, a minigame's, the trade chain's, the hints he asks about an enemy,
/// and the shared talk sub-flows `FORCED` reaches through another entry.
pub const ASKED_FLOW: [&FlowName; 31] = [
    flow::ANIMAL_COW_LINK_HOUSE,
    flow::DIARY_HYLIA_DAMPE_ADULT,
    flow::DIARY_HYLIA_DAMPE_CHILD,
    flow::DISPLAY_SHOP,
    flow::GOSSIP_STONE,
    flow::MINI_GAME_FISHING,
    flow::MINI_GAME_HIT_TARGET,
    flow::MINI_GAME_SEQUENTIAL_CHOICE_TREASURE,
    flow::NAVI_ENEMY_HINT_BOSS,
    flow::NAVI_ENEMY_HINT_NORMAL_1,
    flow::NAVI_ENEMY_HINT_NORMAL_2,
    flow::NAVI_EVENT_COMMON,
    flow::NPC_BONOORU,
    flow::NPC_HYLIA_009_ADULT,
    flow::NPC_HYLIA_017_ADULT,
    flow::NPC_HYLIA_018_SHOP_ADULT,
    flow::NPC_HYLIA_018_SHOP_CHILD,
    flow::NPC_HYLIA_020_SHOP_ADULT,
    flow::NPC_HYLIA_020_SHOP_CHILD,
    flow::NPC_HYLIA_021_SHOP_CHILD,
    flow::NPC_HYLIA_030_CHILD,
    flow::NPC_HYLIA_RUNNING_MAN_ADULT,
    flow::NPC_KOKIRI_003_CHILD,
    flow::NPC_KOKIRI_006_CHILD,
    flow::NPC_KOKIRI_010_CHILD,
    flow::NPC_KOKIRI_011_CHILD,
    flow::NPC_KOKIRI_MIDO_ADULT,
    flow::NPC_KOKIRI_MIDO_CHILD,
    flow::NPC_ZORA_010_ADULT,
    flow::SUB_EVENT_GET_SWORD_BIG_GORON,
    flow::SUB_EVENT_MASK_SALESMAN,
];

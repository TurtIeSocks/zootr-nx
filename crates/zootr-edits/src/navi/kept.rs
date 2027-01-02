use crate::known::{EntryName, FlowName, entry, flow, scene};

/// Entries that do make Navi talk, and are left alone: she answers what Link
/// asked or checked, speaks inside a conversation he started, or the talk is
/// the get, the menu or the scene he chose. Each row says which.
pub const ASKED: [(&FlowName, &[&EntryName]); 17] = [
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
    // The bed's menu, which she asks: stepped over, a bed does nothing.
    (
        flow::LINK_SLEEP_IN_BED,
        &[entry::ENTRY_POINT0, entry::COMMON_BED],
    ),
    // Farore's Wind inside Ingo's race: whether to leave it. Her only line
    // in the spell, and the rest of its menu isn't hers.
    (flow::WARP_EVENT, &[flow::FARORE_WIND.entry()]),
    // The Dream World's menu, which Link opens by asking about the enemy:
    // rematch, leave or carry on.
    (
        flow::DREAM_BOSS_STAGE,
        &[
            flow::NAVI_HINT_REMATCH.entry(),
            entry::NAVI_HINT_REMATCH_SUB,
            entry::DREAM_NAVI_01,
            entry::DREAM_NAVI_02,
            entry::DREAM_NAVI_03,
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

/// Flows where every Navi talk is Link's doing: a shop's, a minigame's, the
/// trade chain's, the hints he asks about an enemy, Saria's Song's own scene,
/// and the shared talk sub-flows `FORCED` reaches through another entry.
pub const ASKED_FLOW: [&FlowName; 13] = [
    flow::ANIMAL_COW_LINK_HOUSE,
    scene::SY_OCARINA_SARIA_SONG,
    flow::DISPLAY_SHOP,
    flow::GOSSIP_STONE,
    flow::MINI_GAME_FISHING,
    flow::MINI_GAME_HIT_TARGET,
    flow::MINI_GAME_SEQUENTIAL_CHOICE_TREASURE,
    flow::NAVI_ENEMY_HINT_BOSS,
    flow::NAVI_ENEMY_HINT_NORMAL_1,
    flow::NAVI_ENEMY_HINT_NORMAL_2,
    flow::NAVI_EVENT_COMMON,
    flow::SUB_EVENT_GET_SWORD_BIG_GORON,
    flow::SUB_EVENT_MASK_SALESMAN,
];

/// Flows the game names for whoever runs them, so a constant for the flow is
/// that actor's name too: an NPC's own conversation, and Dampe's diary. Left
/// by what they're called, since naming one would name the actor as well.
pub const ASKED_PREFIX: [&str; 2] = ["Npc_", "Diary_"];

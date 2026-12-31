use crate::known::{EntryName, FlowName, actor, entry, flag, flow, map, scene};

/// Entry points that make Navi talk without Link asking, by flow. Every one
/// the sweep finds is here or in [`ASKED`]/[`ASKED_FLOW`]; the test
/// `every_navi_talk_is_quieted_or_kept` reads the whole dump and says which
/// one a new nag belongs in.
pub const FORCED: [(&FlowName, &[&EntryName]); 28] = [
    (
        scene::SY_BANC_CHANGE_ARRIVE,
        &[
            flow::GET_STONE_OF_FIRE_ARRIVE_FROM_KOKIRI.entry(),
            // The ocarina guide on the first walk into Hyrule Field.
            scene::SY_BANC_CHANGE_ARRIVE_HYRULE_FIELD.entry(),
            // Navi's line on the first ride into Lake Hylia.
            scene::SY_BANC_CHANGE_ARRIVE_LAKE_HYLIA_02.entry(),
        ],
    ),
    // Leaving a dungeon the sages' way: Navi repeats what to do next.
    (
        scene::SY_BANC_CHANGE_ESCAPE_DUNGEON,
        &[
            entry::GET_STONE_OF_FIRE_NAVI_REPEAT,
            flow::GET_STONE_OF_FIRE_COMPLETE.entry(),
            flow::FOREST_TEMPLE_SAGE_OF_FOREST_ESCAPE_FROM_TEMPLE_OUT_SIDE.entry(),
        ],
    ),
    (
        flow::NAVI_HINT,
        &[
            entry::HINT_DUNGEON_TUTORIAL_EVENT,
            entry::HINT_TRIAL,
            flow::NAVI_HINT_SHIELD_HYLIAN.entry(),
            flow::NAVI_HINT_SHIELD_HYLIAN_BUY_SHOP.entry(),
            entry::NAVI_HINT_SHIELD_HYLIAN_PLAY_CHECK,
            entry::NAVI_HINT_SHIELD_HYLIAN_PLAY_CHECK_BUY_SHOP,
        ],
    ),
    (
        flow::ALL_SAGE,
        &[
            flow::NAVI_GUIDE_SHEIK_SPIRIT_TEMPLE.entry(),
            flow::NAVI_GUIDE_SHEIK_UNDER_WELL.entry(),
            // Her own line after the Light Arrow, setting up the run to the
            // castle.
            entry::NAVI_TALK,
            flow::MARKET_ADULT_FIELD_GET_ARROW_LIGHT.entry(),
            flow::GET_ARROW_LIGHT_OCARINA_BACK_TIME_TEMPLE.entry(),
        ],
    ),
    (
        flow::DOOR_OF_TIME,
        &[
            flow::DOOR_OF_TIME_GET_OCARINA_OF_TIME_AREA_OUT.entry(),
            entry::DOOR_OF_TIME_NAVI_REPEAT,
            entry::DOOR_OF_TIME_ESCAPE,
        ],
    ),
    (
        flow::GATHERING_TOKEN_GOLD,
        &[
            flow::NAVI_GUIDE_GATHERING_TOKEN_GOLD.entry(),
            flow::NAVI_GUIDE_TOKEN_GOLD_OVER10.entry(),
        ],
    ),
    (
        flow::GET_STONE_OF_WATER,
        &[flow::STONE_OF_WATER_ELEVATED_FLOOR_NAVI_TALK.entry()],
    ),
    (
        flow::SAGE_OF_SPIRIT,
        &[
            flow::SAGE_OF_SPIRIT_NAVI_CRAWL_TUNNEL.entry(),
            entry::NAVI_LEAVE_DUNGEON,
            // Navi's lines as Link works through the fortress's prison.
            flow::GERUDO_FORTRESS_GOTO_PRISON.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_004.entry(),
            entry::GERUDO_FORTRESS_GOTO_PRISON_ALERT,
            entry::GERUDO_FORTRESS_GOTO_PRISON_PAIR,
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_0.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_014.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_015.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_017.entry(),
            flow::GERUDO_FORTRESS_GOTO_PRISON_PAIR_018.entry(),
            entry::GERUDO_FORTRESS_GOTO_PRISON_SUB,
            entry::GERUDO_FORTRESS_GOTO_PRISON_SUPRISE,
        ],
    ),
    (
        flow::SAGE_OF_FIRE,
        &[
            entry::SAGE_OF_FIRE_NAVI_SCORCHING,
            flag::SAGE_OF_FIRE_NAVI_CRATER_TALK.entry(),
            // She calls out to Link running into Goron City.
            flow::SAGE_OF_FIRE_CITY_IN.entry(),
            entry::SAGE_OF_FIRE_CITY_IN_03,
            flow::SAGE_OF_FIRE_CITY_IN_CRACK_WALL.entry(),
        ],
    ),
    (
        flow::HOUNTED_WASTELAND_FIELD_RESTART,
        &[
            entry::HOUNTED_WASTE_LAND_RESTART_NAVI,
            flow::HOUNTED_WASTELAND_FIELD_RESTART_TO_ENTRANCE.entry(),
            flow::HOUNTED_WASTELAND_FIELD_RESTART_TO_CHECKPOINT.entry(),
        ],
    ),
    (
        flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER,
        &[
            entry::WINDOWHINT,
            entry::WINDOWHINT_1,
            entry::WINDOWHINT_4,
            entry::STEP_CHECK_CLEAR,
            entry::NAVI_EVENT_CARPENTER_NUMBER,
        ],
    ),
    (
        flow::SAGE_OF_WATER,
        &[
            entry::WATER_TEMPLE_WATER_LEVEL_CHANGE_NAVI,
            entry::DEMO_MELODY_GET_WATER_AFTER,
            // Walking out of Zora's Domain into Zora's River, she reminds
            // Link about the Serenade of Water.
            entry::HOW_TO_GO_TO_WATER_TEMPLE,
        ],
    ),
    (
        map::BOTTOM_OF_THE_WELL.flow(),
        &[
            entry::SUB_EVENT_GET_GLASS_TRUTH_NAVI_REPEAT,
            flow::BOTTOM_OF_THE_WELL_GET_GLASS_TRUTH.entry(),
        ],
    ),
    (
        flow::MINI_GAME_DAMPE_RACE,
        &[
            entry::MINI_GAME_DAMPE_RACE_NAVI_REPEAT,
            flow::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX.entry(),
        ],
    ),
    (
        flow::FOREST_TEMPLE_GIMMICK,
        &[
            entry::FIRST_TIME_BLOCK,
            entry::FOREST_TEMPLE_ROOM25_FIRST_TIME_BLOCK,
            entry::SACRED_FOREST_FIRST_TIME_BLOCK,
        ],
    ),
    // Reading a sign: Navi's line on the back of one, where there's nothing
    // to read. The read itself, the sign's own text, stays.
    (
        flow::SIGNBOARD_WOOD,
        &[
            entry::TALK_READABLE_ONLY_FRONT,
            entry::TALK_NO_LOOK_READABLE_ONLY_FRONT,
            entry::READ_BACK_SIDE,
            entry::TALK_KOKIRI_MESSAGE_BOARD_A_01,
            entry::READ_BACK_SIDE_KOKIRI_MESSAGE_BOARD_A_01,
            entry::TALK_MESSAGE_BOARD_A_01_RON_RON,
            entry::TALK_GORON_CITY_SECRET_HOLE,
        ],
    ),
    // The Kokiri Forest sign about rolling into a tree: she repeats what the
    // sign just said, pushes Link to try it on the tree beside him, and the
    // sign opens its guide whatever the tutorial setting says.
    (
        actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_02.flow(),
        &[entry::ROLL_ATTACK],
    ),
    // The Kokiri Forest message board, which opens the same guide.
    (actor::OBJ_KOKIRI_MESSAGE_BOARD_A_01.flow(), &[entry::TALK]),
    // The notes lying about the field, read the same way.
    (
        flow::HRL_FIELD_NOTE_00,
        &[
            entry::TALK,
            entry::COMMON,
            entry::DATTE,
            entry::NOT_READ_THIS_FAIRY_NOTE,
            entry::HAVE_READ_THIS_FAIRY_NOTE,
            entry::IS_READ_FAIRY_NOTE_FIRST_TIME,
            entry::LOOP_HAVE_READ_THIS_FAIRY_NOTE0,
            entry::FAIRY_SPIRIT_APPEAR_HRL_FIELD_NOTE,
        ],
    ),
    (flow::HRL_FIELD_NOTE_11, &[entry::TALK]),
    (flow::HRL_FIELD_NOTE_12, &[entry::TALK]),
    (flow::HRL_FIELD_NOTE_11_TREAUREBOX, &[entry::TALK]),
    // The drainpipe into the castle: she says it's too small for child Link.
    (flow::FIELD_TUNNEL_TOO_SMALL, &[entry::ENTRY_POINT0]),
    // Caught in the castle: Navi's line with the guards.
    (
        flow::HYRULE_CASTLE_FOUND_BY_SECURITY,
        &[
            entry::FOUND_BY_SECURITY_COURTYARD,
            entry::FOUND_BY_SECURITY_COMMON_COURTYARD,
        ],
    ),
    // Sleeping: her chatter over each bed Link takes.
    (
        flow::LINK_SLEEP_IN_BED,
        &[
            entry::ENTRY_POINT0,
            entry::COMMON_BED,
            entry::CANCEL,
            entry::SLEEP_UNTIL_MORNING,
            entry::SLEEP_UNTIL_NIGHT,
            entry::SLEEP_BEFORE_MEET_ZELDA,
        ],
    ),
    // Each Great Fairy fountain: her comment on the new spell.
    (
        flow::TRI_FORCE_POINT,
        &[
            entry::DEMO_FAIRY_FOUNTAIN_POWER,
            entry::DEMO_FAIRY_FOUNTAIN_DIN,
            entry::DEMO_FAIRY_FOUNTAIN_FRORE,
            entry::DEMO_FAIRY_FOUNTAIN_WISDOM,
            entry::DEMO_FAIRY_FOUNTAIN_NAYRU,
            entry::DEMO_FAIRY_FOUNTAIN_COURAGE,
            entry::SUB_PLAY_OCARINA_SEQUENCE_FAIRY_FOUNTAIN,
        ],
    ),
    // Farore's Wind: she says something on every warp.
    (flow::WARP_EVENT, &[entry::FARORE_WIND]),
    // The Dream World: her lines pushing a rematch.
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
];

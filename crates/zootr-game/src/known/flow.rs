//! What the game starts by name: event flows, and the events in its event
//! table. The cutscenes are in [`scene`](super::scene).

use super::FlowName;

pub const ACTION_GUIDE: &FlowName = &FlowName(n!(0x392b72507298e81d));
pub const ALL_SAGE: &FlowName = &FlowName(n!(0x1129ba42a64e65ac));
pub const ANIMAL_COW_GIVE_MILK: &FlowName = &FlowName(n!(0x5ffda599998b4658));
pub const BOTTOM_OF_THE_WELL_GET_GLASS_TRUTH: &FlowName = &FlowName(n!(0x412b031ed9746fa0));
pub const BOTTOM_OF_THE_WELL_LEVEL_ROOM01_WATER_LEVEL_DOWN: &FlowName =
    &FlowName(n!(0x5e8bcb26b8dfc437));
pub const CHECK_SPIRIT_STONE_BASE: &FlowName = &FlowName(n!(0x724c0eb616e0c0db));
pub const COMMON_CAMERA_PLN: &FlowName = &FlowName(n!(0x63d700ead435a997));
pub const COMMON_DUNGEON_OPEN_SHUTTER_MOVE: &FlowName = &FlowName(n!(0x83fd8b79a7b5ecd2));
pub const DEFEAT_GANON: &FlowName = &FlowName(n!(0x0054206f58465766));
pub const DISPLAY_SHOP: &FlowName = &FlowName(n!(0xfacca5f85f93f239));
pub const DOOR_OF_TIME: &FlowName = &FlowName(n!(0x59bb50ac7cbe341d));
pub const DOOR_OF_TIME_GET_OCARINA_OF_TIME_AREA_OUT: &FlowName = &FlowName(n!(0xbf18b24ebf698a6f));
pub const ENEMY_SCRUB_BUSINESS_BOMB_01: &FlowName = &FlowName(n!(0x134e864ada40d18b));
pub const ENEMY_SCRUB_BUSINESS_COMMON: &FlowName = &FlowName(n!(0x2a530c845c9c2e46));
pub const ENEMY_SCRUB_BUSINESS_DEKU_NUTS_POUCH_01: &FlowName = &FlowName(n!(0x761256193ec17bd7));
pub const ENEMY_SCRUB_BUSINESS_DEKU_STICK_POUCH_01: &FlowName = &FlowName(n!(0x988485a40186284f));
pub const ENEMY_SCRUB_BUSINESS_DREAM: &FlowName = &FlowName(n!(0x22892deda9333376));
pub const ENEMY_SCRUB_BUSINESS_HEART_01: &FlowName = &FlowName(n!(0x61084fa2211e2421));
pub const ENEMY_SCRUB_BUSINESS_HEART_02: &FlowName = &FlowName(n!(0x61084ca2211e1f08));
pub const ENTRY_LON_LON_RANCH: &FlowName = &FlowName(n!(0x8e28ada2c31dd56c));
pub const ESCAPE_FROM_CRUMBLING_GANON_CASTLE: &FlowName = &FlowName(n!(0x45ffb4a1fb4a54c8));
pub const FIELD_PLANT_MAGIC_BEAN: &FlowName = &FlowName(n!(0x9f60899b332cebc6));
pub const FOREST_TEMPLE_GIMMICK: &FlowName = &FlowName(n!(0xa548d4c3dcf16721));
pub const FOREST_TEMPLE_SAGE_OF_FOREST_MELODY_GET: &FlowName = &FlowName(n!(0xed47e1e3e461367d));
pub const GANON_CASTLE_ADULT_FIELD_RAINBOW: &FlowName = &FlowName(n!(0xa14070bad38708ed));
pub const GATHERING_TOKEN_GOLD: &FlowName = &FlowName(n!(0xdac30ff825139791));
pub const GET_EPONA: &FlowName = &FlowName(n!(0x4755b500af900bd3));
pub const GET_POUCH_CONTENT: &FlowName = &FlowName(n!(0xa0f0a852c6e98593));
pub const GET_STONE_OF_FIRE: &FlowName = &FlowName(n!(0x9fec5f1e8a3e9e64));
pub const GET_STONE_OF_FIRE_ARRIVE_FROM_KOKIRI: &FlowName = &FlowName(n!(0x4ca60f9fb34057f5));
pub const GET_STONE_OF_FOREST: &FlowName = &FlowName(n!(0x6ecebaec2da6d6f9));
pub const GET_STONE_OF_FOREST_GET_SWORD: &FlowName = &FlowName(n!(0xbab54d90f86b519b));
pub const GET_STONE_OF_WATER: &FlowName = &FlowName(n!(0xd363d41ece07362f));
pub const GET_STONE_OF_WATER_ARRIVE_JABU_JABU_BELLY: &FlowName = &FlowName(n!(0x0ab8408689c85fc5));
pub const GIMMICK_FLOW_COMMON: &FlowName = &FlowName(n!(0x6d343d772e0f91e4));
pub const GIMMICK_FLOW_GRAVE_YARD: &FlowName = &FlowName(n!(0x4921da8809c362d6));
pub const GORON_CITY_LARGE_POT: &FlowName = &FlowName(n!(0x0dd2a6788c6e980c));
pub const GOSSIP_STONE: &FlowName = &FlowName(n!(0x0fb50bb156e177ed));
pub const GOTO_HYRULE_CASTLE: &FlowName = &FlowName(n!(0x73360f174db8871a));
pub const GOTO_HYRULE_CASTLE_EGGHATCH_AREABOOT: &FlowName = &FlowName(n!(0x69d233ee3cde395f));
pub const GOTO_HYRULE_CASTLE_ENTRY_MARKET: &FlowName = &FlowName(n!(0x0353e94253e3209d));
pub const GOTO_ICE_CAVE: &FlowName = &FlowName(n!(0x7ba9d0e5d06b558b));
pub const GOTO_WATER_TEMPLE: &FlowName = &FlowName(n!(0xa5f28a90862ba5a3));
pub const HOUNTED_WASTELAND_FIELD_RESTART: &FlowName = &FlowName(n!(0xfb12c57f0f9e4ca0));
pub const HOUNTED_WASTELAND_FIELD_RESTART_TO_CHECKPOINT: &FlowName =
    &FlowName(n!(0x898a527c8e44e823));
pub const HOUNTED_WASTELAND_FIELD_RESTART_TO_ENTRANCE: &FlowName =
    &FlowName(n!(0x595883f4d787997f));
pub const HYRULE_FIELD_DOOR_OF_TIME_GET_OCARINA_OF_TIME: &FlowName =
    &FlowName(n!(0x9273213e56735e8b));
pub const HYRULE_FIELD_DOOR_OF_TIME_SEND_OFF: &FlowName = &FlowName(n!(0x5ceff88d157b6509));
pub const INIT_TALK: &FlowName = &FlowName(n!(0x8badd6092a027f11));
pub const INSIDE_GANON_CASTLE_DUNGEON_STAFF_ROLL_HYRULE_CASTLE: &FlowName =
    &FlowName(n!(0xd7db363bca9f6a99));
pub const INSIDE_JABU_JABU_BELLY_GET_COMPASS: &FlowName = &FlowName(n!(0xa2865b4f7cc72ab8));
pub const INSIDE_JABU_JABU_BELLY_TREASURE_BOX_WITH_RUTO12: &FlowName =
    &FlowName(n!(0x22a20880922e9c4d));
pub const KOKIRI_FOREST_ARRIVE_LOST_WOOD: &FlowName = &FlowName(n!(0x5487cd1d867e24fc));
pub const LOST_WOOD_HIT_TARGET_OF_DEKU_SCRUB_CLEAR_DEMO: &FlowName =
    &FlowName(n!(0x54814aeb2f1ade07));
pub const LOST_WOOD_SCRUB_FOREST_STAGE_ELDER_SKULL_MASK_FIRST: &FlowName =
    &FlowName(n!(0x63b9548854fe9e73));
pub const LOST_WOOD_SCRUB_FOREST_STAGE_ELDER_TRUE_MASK_FIRST: &FlowName =
    &FlowName(n!(0x9eb110477e8c0c70));
pub const MARKET_ADULT_ALL_SAGE_START: &FlowName = &FlowName(n!(0x2627ace92db26e21));
pub const MARKET_ADULT_FIELD_GET_ARROW_LIGHT: &FlowName = &FlowName(n!(0xa3d920887d2f9e11));
pub const MARKET_ADULT_FIELD_GET_LIGHT_PRELUDE: &FlowName = &FlowName(n!(0x780dc7c1389b8547));
pub const MARKET_CHILD_FIELD_CHILD_TO_ADULT: &FlowName = &FlowName(n!(0xddd54dceaa1ef2e9));
pub const MEET_DEKU_TREE: &FlowName = &FlowName(n!(0x100fd53bd0c0c074));
pub const MEET_FOUR_CARPENTER_CLEAR_EVENT: &FlowName = &FlowName(n!(0x3301bd9aa565aa85));
pub const MEET_GREAT_FAIRY: &FlowName = &FlowName(n!(0xee860c13db1f6f95));
pub const MINIGAME_CATCH_CUCCO: &FlowName = &FlowName(n!(0xc5e2bdf0c118a9ab));
pub const MINIGAME_CHOICE_TREASURE_OPEN_HIT_TREASURE_BOX: &FlowName =
    &FlowName(n!(0x2c9560350f61a3e9));
pub const MINIGAME_CHOICE_TREASURE_OPEN_LAST_HIT_TREASURE_BOX: &FlowName =
    &FlowName(n!(0x68c453f572897279));
pub const MINIGAME_CHOICE_TREASURE_OPEN_MISS_TREASURE_BOX: &FlowName =
    &FlowName(n!(0x0e3b15008f969152));
pub const MINIGAME_FIND_OUT_CUCCO: &FlowName = &FlowName(n!(0x00c8e367a927a0a1));
pub const MINIGAME_FIND_OUT_CUCCO_HIT: &FlowName = &FlowName(n!(0xa84b1d2aa4c0bc1b));
pub const MINIGAME_HORSEBACK_ARCHERY: &FlowName = &FlowName(n!(0x8720672088009431));
pub const MINI_GAME_BOMBCHU_BOWLING: &FlowName = &FlowName(n!(0xfa462a82c71dabe3));
pub const MINI_GAME_DAMPE_RACE: &FlowName = &FlowName(n!(0x3477cf2679ec1b8f));
pub const MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX: &FlowName = &FlowName(n!(0xea9d84ac50b4100a));
pub const MINI_GAME_DIVING: &FlowName = &FlowName(n!(0x355097c23ce79880));
pub const MINI_GAME_FISHING: &FlowName = &FlowName(n!(0x368e7f5b2fcd2ad5));
pub const MINI_GAME_FISHING_SUB: &FlowName = &FlowName(n!(0x64c10cd35a4a63cc));
pub const MINI_GAME_FROG_TENORS: &FlowName = &FlowName(n!(0x774d9330cd6580b0));
pub const MINI_GAME_HIT_TARGET: &FlowName = &FlowName(n!(0xf74e90341763a36b));
pub const MINI_GAME_HORSE_RACE: &FlowName = &FlowName(n!(0x2f5da0cf421e284b));
pub const MINI_GAME_SEQUENTIAL_CHOICE_TREASURE: &FlowName = &FlowName(n!(0xe96df1e127b6052c));
pub const NAVI_EVENT_COMMON: &FlowName = &FlowName(n!(0xf929cb9b15e021ea));
pub const NAVI_GUIDE_GATHERING_TOKEN_GOLD: &FlowName = &FlowName(n!(0x81c4cda7eee36b34));
pub const NAVI_GUIDE_SHEIK_SPIRIT_TEMPLE: &FlowName = &FlowName(n!(0x27a134c3971f2325));
pub const NAVI_GUIDE_SHEIK_UNDER_WELL: &FlowName = &FlowName(n!(0x066f988099a38a35));
pub const NAVI_GUIDE_TOKEN_GOLD_OVER10: &FlowName = &FlowName(n!(0x5c8b31f156bc289f));
pub const NAVI_HINT: &FlowName = &FlowName(n!(0x4627034da10ff964));
pub const NAVI_HINT_SHIELD_HYLIAN: &FlowName = &FlowName(n!(0x285c5f5083980d36));
pub const NAVI_HINT_SHIELD_HYLIAN_BUY_SHOP: &FlowName = &FlowName(n!(0xe295eefca6106805));
pub const NPC_COMMON: &FlowName = &FlowName(n!(0x60276af876bc50c9));
pub const NPC_HYLIA_045_CHILD_DIVING_CHALLENGE: &FlowName = &FlowName(n!(0xa930e2402496ae55));
pub const NPC_HYLIA_TALON_ADULT_SHOW_POCKET_CUCCO: &FlowName = &FlowName(n!(0x873c51db3e5d4be9));
pub const OPENING_EVENT: &FlowName = &FlowName(n!(0xf87607ce40ecc835));
pub const REPLACE_EQUIPMENT_FOR_ERA_CHANGE: &FlowName = &FlowName(n!(0x541c61b65314665e));
pub const SAGE_OF_FIRE: &FlowName = &FlowName(n!(0xdebde68e90e09e64));
pub const SAGE_OF_FIRE_CITY_IN: &FlowName = &FlowName(n!(0xa29fe80e977846b9));
pub const SAGE_OF_FIRE_MELODY_GET_FIRE: &FlowName = &FlowName(n!(0x2c89129ffedd65db));
pub const SAGE_OF_FOREST: &FlowName = &FlowName(n!(0xe455cf02e398d6f9));
pub const SAGE_OF_SHADOW: &FlowName = &FlowName(n!(0xcee1a2568a1c3b24));
pub const SAGE_OF_SHDAWO_GET_HOVER_BOOTS: &FlowName = &FlowName(n!(0x5fe3f2ee85467d5e));
pub const SAGE_OF_SPIRIT: &FlowName = &FlowName(n!(0x2ea35737f9f26d71));
pub const SAGE_OF_SPIRIT_NABOOR_IS_TAKEN_AWAY: &FlowName = &FlowName(n!(0x28ed970711d25cda));
pub const SAGE_OF_SPIRIT_NAVI_CRAWL_TUNNEL: &FlowName = &FlowName(n!(0xeca7bed0eddd8868));
pub const SAGE_OF_SPIRIT_RESCUE_CARPENTER: &FlowName = &FlowName(n!(0x340cf0e8909e2145));
pub const SAGE_OF_WATER: &FlowName = &FlowName(n!(0x336cf77a134d362f));
pub const SAGE_OF_WATER_MELODY_GET_WATER: &FlowName = &FlowName(n!(0xe4f52c432b09dd58));
pub const SIGNBOARD_CHECK_GORON_CITY_SECRET_HOLE_00: &FlowName = &FlowName(n!(0xc5bcf4560a5ad0b1));
pub const SIGNBOARD_CHECK_ONLY_FRONT: &FlowName = &FlowName(n!(0x627282c2d2bafc5a));
pub const SIMPLE_SHOP: &FlowName = &FlowName(n!(0xb3852f791456d4d3));
pub const STONE_BIRD_STATUE: &FlowName = &FlowName(n!(0xd01bf799cb4a2ce9));
pub const STONE_OF_WATER_ELEVATED_FLOOR_NAVI_TALK: &FlowName = &FlowName(n!(0xc69587f63d0c7398));
pub const SUB_EVENT_ALL_BOSS_BATTLE: &FlowName = &FlowName(n!(0x58494a34f75fa168));
pub const SUB_EVENT_FIND_RICHARD: &FlowName = &FlowName(n!(0xf060153a48db419a));
pub const SUB_EVENT_GET_FIRE_ARROW: &FlowName = &FlowName(n!(0x5900fb390e2bd819));
pub const SUB_EVENT_GET_GLASS_TRUTH: &FlowName = &FlowName(n!(0x8b02a144d57ec089));
pub const SUB_EVENT_GET_ICE_ARROW: &FlowName = &FlowName(n!(0xff98b6ec8ffceeb8));
pub const SUB_EVENT_GET_SWORD_BIG_GORON: &FlowName = &FlowName(n!(0xf0811cd102e65d92));
pub const SUB_EVENT_GET_SWORD_BIG_GORON_STEP11: &FlowName = &FlowName(n!(0x93d8ce9c3c302677));
pub const SUB_EVENT_MASK_SALESMAN: &FlowName = &FlowName(n!(0xf50231a90cf90c04));
pub const SIGNBOARD_WOOD: &FlowName = &FlowName(n!(0x01465fbd2c16dd61));
pub const TRI_FORCE_POINT: &FlowName = &FlowName(n!(0x42476325cd2ef211));

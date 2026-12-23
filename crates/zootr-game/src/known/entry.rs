//! What a flow holds: its entry points, and what its events do.

use super::EntryName;

pub const BACKTO_CHOICE: &EntryName = &EntryName(n!(0xbbcfcb9bc83398f4));
pub const BIG_GORON_TIMER_STEP04: &EntryName = &EntryName(n!(0x77f6c3c81f2bc7e2));
pub const BIG_GORON_TIMER_STEP09: &EntryName = &EntryName(n!(0x77f6c8c81f2bd061));
pub const BIG_GORON_TIMER_STEP10: &EntryName = &EntryName(n!(0x77fa45c81f2eda9f));
pub const BOMB_HITS_TALK: &EntryName = &EntryName(n!(0xe28cbdfc4623fabe));
pub const BUY_BLUE_POTION: &EntryName = &EntryName(n!(0xcb3a89eb2bd6b51f));
pub const CHECK_RESTRICTED_DOOR: &EntryName = &EntryName(n!(0x8dcce5512cd97b12));
pub const CHECK_RESTRICTED_DOOR_ADULT: &EntryName = &EntryName(n!(0x3592f2e8293dd5cd));
pub const CHECK_SOIL: &EntryName = &EntryName(n!(0x8f75e8c802375864));
pub const COW_GIVE_MILK: &EntryName = &EntryName(n!(0xe55addfe001e03cf));
pub const COW_GIVE_MILK_GERUDO: &EntryName = &EntryName(n!(0x381c992c0e98d5e8));
pub const DEATH_MT_TRAIL_NPC_NPC_GORON_007_CHILD_TALK: &EntryName =
    &EntryName(n!(0x2a8b3ac015c9f085));
pub const DEFAULT_GET_MESSAGE: &EntryName = &EntryName(n!(0x08fdc3430ecd09b1));
pub const DIGGING_HOLE_TOUR_DEMO: &EntryName = &EntryName(n!(0xb88065bcec40f0b6));
pub const DISPLAY_GET_BY_ACTOR_NAME: &EntryName = &EntryName(n!(0xf676f46b9b9d4fe8));
pub const DISPLAY_RUTO_GET_BY_ACTOR_NAME: &EntryName = &EntryName(n!(0x54247f72bcbbd76c));
pub const DONT_PAY1: &EntryName = &EntryName(n!(0xc6b08ab87e88f8fb));
pub const DONT_PAY2: &EntryName = &EntryName(n!(0xc6b08bb87e88faae));
pub const DOOR_OF_TIME_DRAW: &EntryName = &EntryName(n!(0x563e905baaeea7b0));
pub const DOOR_OF_TIME_ESCAPE: &EntryName = &EntryName(n!(0xa2e58fbdf8eba879));
pub const DOOR_OF_TIME_NAVI_REPEAT: &EntryName = &EntryName(n!(0x5e2a17664a75eef5));
pub const DOOR_OF_TIME_OPEN_DOOR: &EntryName = &EntryName(n!(0x7ff0baba3b9d773a));
pub const DOOR_OF_TIME_SEND_OFF: &EntryName = &EntryName(n!(0xdd1cbf2d81619f81));
pub const ENTRY_POINT0: &EntryName = &EntryName(n!(0xf5edcc858f84aaf1));
pub const EVENT_AI_SCHEDULE_WARP_TO_ANCHOR: &EntryName = &EntryName(n!(0xd299f8ed74d1af02));
pub const EVENT_CLOSE_RUPEE_DISPLAY: &EntryName = &EntryName(n!(0xaa96101ebe412e0c));
pub const EVENT_DELETE_SHOW_ITEM: &EntryName = &EntryName(n!(0xc14c058a71b17cf6));
pub const EVENT_DEMO_PRODUCT_SUPPORT_COMMENT: &EntryName = &EntryName(n!(0x2389ac156cd4d5db));
pub const EVENT_DOOR_CLOSE: &EntryName = &EntryName(n!(0xba3d8444c5ac34ad));
pub const EVENT_EVENT_FADE_IN: &EntryName = &EntryName(n!(0xb69285a3c44c8bd8));
pub const EVENT_EVENT_FADE_OUT: &EntryName = &EntryName(n!(0x99d7194698bab91d));
pub const EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP: &EntryName = &EntryName(n!(0xb59ba4ffcfe11d44));
pub const EVENT_GO_OFFSTAGE_FOR_USER: &EntryName = &EntryName(n!(0xc8661cc3b197f878));
pub const EVENT_MINI_GAME_DIGGING_HOLE_DIG_OUT: &EntryName = &EntryName(n!(0x0d69d67d47c840af));
pub const EVENT_MOVE_TO_TARGET_POS_CAMERA: &EntryName = &EntryName(n!(0x89e0dc9aed88f573));
pub const EVENT_NAVI_WARP_TO_PLAYER_HOME_POSITION: &EntryName = &EntryName(n!(0x5d21611ac0f94055));
pub const EVENT_OPEN_NUM_DISPLAY_FOR_SHOP: &EntryName = &EntryName(n!(0x7a9f48ee6267e1c0));
pub const EVENT_PLAYER_SLOW_WALK_STOP: &EntryName = &EntryName(n!(0x4e550fb06380aa9a));
pub const EVENT_PLAYER_UNEQUIP: &EntryName = &EntryName(n!(0x90fb3311a20e06fb));
pub const EVENT_PLAYER_WARP_TO_STARTER_LINK_ANCHOR: &EntryName = &EntryName(n!(0xc75d641560724335));
pub const EVENT_PLAYER_WARP_TO_TARGET_ACTOR: &EntryName = &EntryName(n!(0x0230b5cfa5588bc9));
pub const EVENT_PLAYER_WARP_TO_TARGET_POS_AND_ROT: &EntryName = &EntryName(n!(0xf08554ebb945d240));
pub const EVENT_QUERY_CAN_ADD_TO_PORCH: &EntryName = &EntryName(n!(0x06bd814e9f144c0d));
pub const EVENT_QUERY_CAN_ADD_TO_PORCH_BY_GAME_DATA: &EntryName =
    &EntryName(n!(0x965530404a334326));
pub const EVENT_QUERY_CHECK_ELAPSED_TIME: &EntryName = &EntryName(n!(0x82226b5c68a5d18c));
pub const EVENT_QUERY_CHECK_IS_GET: &EntryName = &EntryName(n!(0x8e463c6b231de4d5));
pub const EVENT_QUERY_CHECK_LOSE_MONEY_IF_SELL_SOME: &EntryName =
    &EntryName(n!(0x1037e8eac7dbe341));
pub const EVENT_QUERY_GAME_DATA_INT_BRANCH: &EntryName = &EntryName(n!(0x2c0daf5c1035c410));
pub const EVENT_QUERY_GOSSIP_STONE_CHECK_INSTANCE_NAME: &EntryName =
    &EntryName(n!(0xabcac46650dd56d7));
pub const EVENT_QUERY_HAS_RUPPE: &EntryName = &EntryName(n!(0x25148c91071bf675));
pub const EVENT_QUERY_HAVE_PLAYED_EVENT: &EntryName = &EntryName(n!(0x488823d702f69ff0));
pub const EVENT_QUERY_IS_BOOL: &EntryName = &EntryName(n!(0x155279201a4eaa4d));
pub const EVENT_QUERY_IS_DISTANCE_BETWEEN_ACTORS_CLOSE: &EntryName =
    &EntryName(n!(0x349adbfa3c5b18ac));
pub const EVENT_QUERY_IS_DREAM_WORLD: &EntryName = &EntryName(n!(0x349d28690f9eed98));
pub const EVENT_QUERY_IS_EVENT_SKIPED_MOST_RECENT: &EntryName = &EntryName(n!(0x15fc832b9f124499));
pub const EVENT_QUERY_IS_EXIST_IN_POUCH: &EntryName = &EntryName(n!(0xd9620c89841e7e0e));
pub const EVENT_QUERY_IS_GAME_DATA_BOOL: &EntryName = &EntryName(n!(0x28f08d9ea9e25fdb));
pub const EVENT_QUERY_IS_GAME_DATA_BOOL_EXP: &EntryName = &EntryName(n!(0x1baba44cd34b9f62));
pub const EVENT_QUERY_IS_GAME_DATA_INT: &EntryName = &EntryName(n!(0xdb722c981009d6f0));
pub const EVENT_QUERY_IS_GAME_DATA_STRING64: &EntryName = &EntryName(n!(0x03cb040110dd9160));
pub const EVENT_QUERY_IS_GHOST_SHOP_SELL_BY_BOTTLE_CONTENT: &EntryName =
    &EntryName(n!(0xf9665093d2645f26));
pub const EVENT_QUERY_IS_RECOMMENDED_MELODY: &EntryName = &EntryName(n!(0x6b9572c4952cebd8));
pub const EVENT_QUERY_MINI_GAME_DIGGING_HOLE_CHECK_LEARN_RESPONSE_POINT: &EntryName =
    &EntryName(n!(0x2ad7fd14e6429b5e));
pub const EVENT_QUERY_MINI_GAME_DIGGING_HOLE_LOTTERY: &EntryName =
    &EntryName(n!(0x4ebb4680aa5e7e36));
pub const EVENT_QUERY_MINI_GAME_DIGGING_STORED_RANDOM_CHOICE3: &EntryName =
    &EntryName(n!(0x07a5e8b6b0a8fac5));
pub const EVENT_QUERY_PLAYER_IS_CHILD: &EntryName = &EntryName(n!(0x53929a8ac35d80be));
pub const EVENT_QUERY_TALK_CHOICE2: &EntryName = &EntryName(n!(0x2f1b150fc9c95a4a));
pub const EVENT_QUERY_TALK_CHOICE3: &EntryName = &EntryName(n!(0x2f1b160fc9c95bfd));
pub const EVENT_QUERY_TALK_CHOICE4: &EntryName = &EntryName(n!(0x2f1b0f0fc9c95018));
pub const EVENT_REBUILD_CONDITION_ENV_TIME_PALETTE: &EntryName = &EntryName(n!(0x75c56897888f5b69));
pub const EVENT_RESERVE_BANC_CHANGE: &EntryName = &EntryName(n!(0xec063570bb26d2af));
pub const EVENT_RESET_TO_IN_GAME_PARAMETERS_DO_F: &EntryName = &EntryName(n!(0xb56035b5fb8de663));
pub const EVENT_SCRUB_BUSINESS_WRITE_GAME_DATA_BANC_ITEM_NAME: &EntryName =
    &EntryName(n!(0x95f4f089c2ede18f));
pub const EVENT_SOUND_REQUEST_DUCKING: &EntryName = &EntryName(n!(0xd79fe062fdfd0dd2));
pub const EVENT_START_RECOVER_OR_ADD_HEART_GAUGE: &EntryName = &EntryName(n!(0x6bf482ccb66dd18e));
pub const EVENT_TALK: &EntryName = &EntryName(n!(0x0a42f49982fbd9ad));
pub const EVENT_TALK_WITH_INSTANCE_NAME_LABEL: &EntryName = &EntryName(n!(0x3226e7e41129c915));
pub const EVENT_TERRAIN_PIN_RESOURCE: &EntryName = &EntryName(n!(0x8c6a78d572ba5103));
pub const EVENT_TRANSITION: &EntryName = &EntryName(n!(0xb0f28e5bbb7bcfd0));
pub const EVENT_TRIGGER_ADD_GAME_DATA_INT_TO_RUPEE: &EntryName = &EntryName(n!(0x62d1a8f91fca0b63));
pub const EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT: &EntryName =
    &EntryName(n!(0x78fb919e283023b9));
pub const EVENT_TRIGGER_ADD_OR_SUB_GAME_DATA_INT: &EntryName = &EntryName(n!(0xbf8cada070659150));
pub const EVENT_TRIGGER_ADD_SHOP_ITEM_SOLD_NUM: &EntryName = &EntryName(n!(0xdb002c53d933966b));
pub const EVENT_TRIGGER_BANC_REQUEST_BEFOREHAND_LOAD: &EntryName =
    &EntryName(n!(0xf1eeba0aaef6a81e));
pub const EVENT_TRIGGER_BORROW_MASK_AT_SHOP: &EntryName = &EntryName(n!(0x8a975ebe7fd45efd));
pub const EVENT_TRIGGER_CONTROLLER_RUMBLE: &EntryName = &EntryName(n!(0x524895c606bee574));
pub const EVENT_TRIGGER_COPY_GAME_DATA_STRING64: &EntryName = &EntryName(n!(0x045bb6bcfe074421));
pub const EVENT_TRIGGER_HEAL_LIFE_MAX: &EntryName = &EntryName(n!(0xb18ef9a2a62f4441));
pub const EVENT_TRIGGER_INCREASE_RUPEE_BY_SELL: &EntryName = &EntryName(n!(0x67c75d790a7c869f));
pub const EVENT_TRIGGER_LEAVE_GAME_SAFETY_SECTION: &EntryName = &EntryName(n!(0x8c5ddd46f564e85b));
pub const EVENT_TRIGGER_NAVI_WARP_TO_TARGET_POS_AND_ROT: &EntryName =
    &EntryName(n!(0x48bbd5f86526cf29));
pub const EVENT_TRIGGER_OPEN_LOCATION_UI: &EntryName = &EntryName(n!(0xe7fcd27d9f1318a8));
pub const EVENT_TRIGGER_PARTICIPATE_EVENT: &EntryName = &EntryName(n!(0x5da576d2c5173dc9));
pub const EVENT_TRIGGER_PLAYER_EVENT_START_WITH_DRAWN: &EntryName =
    &EntryName(n!(0x7b1d35ab22858c04));
pub const EVENT_TRIGGER_PLAYER_EVENT_START_WITH_ROLLING: &EntryName =
    &EntryName(n!(0x210ad84813dd067d));
pub const EVENT_TRIGGER_PLAYER_HEAL_MP_MAX: &EntryName = &EntryName(n!(0xbec2d74ea7c9f40b));
pub const EVENT_TRIGGER_PLAYER_REQUEST_CREATE_DYNAMIC_EQUIPMENT_NO_RELATION_POUCH: &EntryName =
    &EntryName(n!(0xe28a1392a46daf50));
pub const EVENT_TRIGGER_REMOVE_OWNED_MASK: &EntryName = &EntryName(n!(0x3ee30e3f2034a342));
pub const EVENT_TRIGGER_REQUEST_AUTO_SAVE: &EntryName = &EntryName(n!(0xd19e47842a286e5c));
pub const EVENT_TRIGGER_REQUEST_CREATE_CONDITION_SENSOR: &EntryName =
    &EntryName(n!(0xe38ed616ea6b3ef9));
pub const EVENT_TRIGGER_REQUEST_DELETE_CONDITION_SENSOR: &EntryName =
    &EntryName(n!(0x2246aa42a4ee8244));
pub const EVENT_TRIGGER_REQUEST_LOAD_STAFF_ROLL_TABLE: &EntryName =
    &EntryName(n!(0x46a33914a0a04501));
pub const EVENT_TRIGGER_REQUEST_OPEN_ACTION_GUIDE: &EntryName = &EntryName(n!(0x7ceb4166f3594b5c));
pub const EVENT_TRIGGER_REQUEST_OPEN_PICK_UP_WINDOW: &EntryName =
    &EntryName(n!(0x5d49f3901e7abcce));
pub const EVENT_TRIGGER_REQUEST_OPEN_SIMPLE_INFO: &EntryName = &EntryName(n!(0xe6db3aa7902eef70));
pub const EVENT_TRIGGER_RESERVE_RECOVER_OR_ADD_HEART_GAUGE: &EntryName =
    &EntryName(n!(0xfe71662622479f40));
pub const EVENT_TRIGGER_SET_DISPLAY_HEART_GAUGE: &EntryName = &EntryName(n!(0x68b8ddc009e758b0));
pub const EVENT_TRIGGER_SET_FOR_GET_WINDOW: &EntryName = &EntryName(n!(0x8197af29e54720a2));
pub const EVENT_TRIGGER_SET_GAME_DATA_BOOL: &EntryName = &EntryName(n!(0xd5f1df4b81075ff5));
pub const EVENT_TRIGGER_SET_GAME_DATA_ENUM: &EntryName = &EntryName(n!(0x99eab11017eb1948));
pub const EVENT_TRIGGER_SET_GAME_DATA_INT: &EntryName = &EntryName(n!(0xea909551c49758b6));
pub const EVENT_TRIGGER_SET_GAME_DATA_STRING64: &EntryName = &EntryName(n!(0x0416ced63d691922));
pub const EVENT_TRIGGER_SET_HAVE_TALKED: &EntryName = &EntryName(n!(0xb227ff38fb7d80d2));
pub const EVENT_TRIGGER_SET_TIME: &EntryName = &EntryName(n!(0x0671e8bd6b62f9fb));
pub const EVENT_TRIGGER_STOP_IN_GAME_BGM: &EntryName = &EntryName(n!(0x6bc48b764cbfcb4a));
pub const EVENT_TRIGGER_SUB_GAME_DATA_INT: &EntryName = &EntryName(n!(0xe0a5064759c9649c));
pub const EVENT_WAIT: &EntryName = &EntryName(n!(0xbb69697cdb374606));
pub const EVENT_WAIT_CLOSE_LOADING_FADE: &EntryName = &EntryName(n!(0xb94b8f981c295d90));
pub const EVENT_WAIT_STABLE_NUM_DISPLAY: &EntryName = &EntryName(n!(0xa6c26d5127743497));
pub const EVENT_WARP_TO_TARGET_ACTOR: &EntryName = &EntryName(n!(0xa7d2172ec890dcf6));
pub const EVENT_WARP_TO_TARGET_POS_AND_ROT: &EntryName = &EntryName(n!(0x0e9b575452561a3f));
pub const FIRST_TIME_BLOCK: &EntryName = &EntryName(n!(0x9412ed97ab3d9c69));
pub const FOREST_TEMPLE_ROOM25_FIRST_TIME_BLOCK: &EntryName = &EntryName(n!(0xeca1d7c9d56f2cc5));
pub const GAME_STARTED_TALK: &EntryName = &EntryName(n!(0x6449868a226d9fcb));
pub const GERUDO_FORTRESS_DESTROY_GERUDO_THIEF01: &EntryName = &EntryName(n!(0x929f0e5524546e05));
pub const GERUDO_FORTRESS_DESTROY_GERUDO_THIEF02: &EntryName = &EntryName(n!(0x929f0b55245468ec));
pub const GERUDO_FORTRESS_DESTROY_GERUDO_THIEF03: &EntryName = &EntryName(n!(0x929f0c5524546a9f));
pub const GERUDO_FORTRESS_DESTROY_GERUDO_THIEF04: &EntryName = &EntryName(n!(0x929f095524546586));
pub const GET_IN_EVENT: &EntryName = &EntryName(n!(0xf4b9e29f03af9e14));
pub const GET_IN_EVENT_DEMO_NOT_LOOKAT_OBJECT_ENTRY: &EntryName =
    &EntryName(n!(0x7a97e3fffcaca5cb));
pub const GET_IN_EVENT_GORON: &EntryName = &EntryName(n!(0x6e0a6d4af5ddab3a));
pub const GET_IN_EVENT_GREAT_FAIRY_COURGE: &EntryName = &EntryName(n!(0xe03c3b9d3115f742));
pub const GET_IN_EVENT_GREAT_FAIRY_DIN: &EntryName = &EntryName(n!(0x203e794e6bc42006));
pub const GET_IN_EVENT_GREAT_FAIRY_WISDOM: &EntryName = &EntryName(n!(0xf1d1df711eaf5708));
pub const GET_IN_EVENT_IN_BOTTLE: &EntryName = &EntryName(n!(0x16cf8874daac6097));
pub const GET_IN_EVENT_ITEM_SWORD_BIGGORON: &EntryName = &EntryName(n!(0x5ff6617fa24b773b));
pub const GET_IN_EVENT_ITEM_SWORD_MEDIGORON: &EntryName = &EntryName(n!(0xc65df5a3c841a086));
pub const GET_IN_EVENT_MASK: &EntryName = &EntryName(n!(0x498c6e13f1e4840d));
pub const GET_IN_EVENT_NOT_LOOKAT_OBJECT_TURN_OFF: &EntryName = &EntryName(n!(0xef1a0cfe34c47439));
pub const GET_IN_EVENT_NOT_TURN: &EntryName = &EntryName(n!(0x5058dc99bdf4af7d));
pub const GET_IN_EVENT_NOT_TURN_2_D_SHOP: &EntryName = &EntryName(n!(0x27aef3932bbca294));
pub const GET_IN_EVENT_NOT_TURN_FADO: &EntryName = &EntryName(n!(0x4ebfff6fb4864a2e));
pub const GET_IN_EVENT_NOT_TURN_FIXED_CAMERA_WARP_LINK: &EntryName =
    &EntryName(n!(0x471a10f1314b25d6));
pub const GET_IN_EVENT_NOT_TURN_FOR_POS_CAMERA: &EntryName = &EntryName(n!(0x3afd0bd3576a4ee1));
pub const GET_IN_EVENT_NOT_TURN_FOR_POS_CAMERA_BIG_GORON: &EntryName =
    &EntryName(n!(0x16a78701d31461b1));
pub const GET_IN_EVENT_NOT_TURN_NOT_NPC: &EntryName = &EntryName(n!(0x46d9b794350bb0c2));
pub const GET_IN_EVENT_NOT_TURN_NOT_NPC_DAMPE: &EntryName = &EntryName(n!(0x2be6000044ddeec8));
pub const GET_IN_EVENT_NOT_TURN_POS_CAMERA: &EntryName = &EntryName(n!(0x5d485c05a05a1e9b));
pub const GET_IN_EVENT_POESHOP: &EntryName = &EntryName(n!(0x789e5146a2b4c30f));
pub const GET_IN_EVENT_ZELDALETTER: &EntryName = &EntryName(n!(0x9241950690d4b093));
pub const GET_POUCH_CONTENT_BY_ACTOR_NAME: &EntryName = &EntryName(n!(0x9976dc651cae39f4));
pub const GET_STONE_OF_FIRE_PLAY_OCARINA: &EntryName = &EntryName(n!(0x61aed46e5514c478));
pub const GIVE_REWARD: &EntryName = &EntryName(n!(0x5fa22f70f3f9a1ab));
pub const GOTO_HYRULE_CASTLE_MEET_ZELDA: &EntryName = &EntryName(n!(0x19547774e974bd98));
pub const HINT_DUNGEON_TUTORIAL_EVENT: &EntryName = &EntryName(n!(0x7e1d9f52b19166d7));
pub const HINT_TRIAL: &EntryName = &EntryName(n!(0xbb1b591c5cee1253));
pub const HOUNTED_WASTE_LAND_RESTART_NAVI: &EntryName = &EntryName(n!(0x222ac59b263fda30));
pub const INIT_TALK_DOOR: &EntryName = &EntryName(n!(0x63674fe34c66b646));
pub const INIT_TALK_GOSSIP_STONE: &EntryName = &EntryName(n!(0x19bedb9e59a060ec));
pub const INIT_TALK_NAVI_HELP: &EntryName = &EntryName(n!(0x20baf5fbbdfedbb1));
pub const ITEM_BOTTLE_TUTORIAL_EVENT_TALK: &EntryName = &EntryName(n!(0x402d40ac2d271b19));
pub const LIFT_ROCK_ALL_BROKEN_TALK: &EntryName = &EntryName(n!(0x785ed189b78f6227));
pub const MELODY_GET_TIME_AFTER: &EntryName = &EntryName(n!(0x90af2b4018ba762e));
pub const MELODY_GET_WATER_AFTER: &EntryName = &EntryName(n!(0xdd9844e658eaac71));
pub const MELODY_GET_ZELDA_AFTER_NPC_HYLIA_IMPA_CHILD_TALK: &EntryName =
    &EntryName(n!(0x7166c9d40ae0275b));
pub const MINI_GAME_ASK_WANT_TO_DIG: &EntryName = &EntryName(n!(0xba0f69bd0e12fe0f));
pub const MINI_GAME_BOMBCHU_BOWLING_GET_PRISE: &EntryName = &EntryName(n!(0x4c391b082ddfbe0d));
pub const MINI_GAME_DAMPE_RACE_NAVI_REPEAT: &EntryName = &EntryName(n!(0xeef040e794ef9fab));
pub const MINI_GAME_DIGGING_HOLE: &EntryName = &EntryName(n!(0xc304b5bb0a1fdb96));
pub const MUSHI_TORI_GAME: &EntryName = &EntryName(n!(0x90532e23e7e737b1));
pub const NAVI_HINT_SHIELD_HYLIAN_PLAY_CHECK: &EntryName = &EntryName(n!(0x85965305b7355a23));
pub const NAVI_HINT_SHIELD_HYLIAN_PLAY_CHECK_BUY_SHOP: &EntryName =
    &EntryName(n!(0x44edcfdc2ecf20d8));
pub const NAVI_LEAVE_DUNGEON: &EntryName = &EntryName(n!(0xf7ae19782b92fe29));
pub const NPC_COMMON_HAND_OVER_NPC_TO_PLAYER_EMPTY_BOTTLE: &EntryName =
    &EntryName(n!(0x0021829a1edef7df));
pub const NPC_COMMON_HAND_OVER_NPC_TO_PLAYER_NO_DISPLAY: &EntryName =
    &EntryName(n!(0xc6dbb8cf6b53b03d));
pub const NPC_COMMON_HAND_OVER_NPC_TO_PLAYER_NO_DISPLAY_BOMB_BAG: &EntryName =
    &EntryName(n!(0xc7f239a10e5bef44));
pub const NPC_HYLIA_TALON_ADULT_SHOW_POCKET_CUCCO_LON_LON: &EntryName =
    &EntryName(n!(0x9b70b8afef5a8468));
pub const OCARINA_WARP: &EntryName = &EntryName(n!(0x084da3a1bb8cf000));
pub const PAY: &EntryName = &EntryName(n!(0x8dd38519f42fc289));
pub const PLAY_OCARINA_FREE: &EntryName = &EntryName(n!(0x8613491154352262));
pub const PRESENT_DEKU_SHELD: &EntryName = &EntryName(n!(0x6f93d924f5298ef0));
pub const READY_NPC_HYLIA_049_CAGE_TALK: &EntryName = &EntryName(n!(0xd395dc6cf3914b1c));
pub const READ_BACK_SIDE: &EntryName = &EntryName(n!(0x39211b1fb7a9c691));
pub const RELEASE: &EntryName = &EntryName(n!(0x1cdeecda0baf365e));
pub const REMAIN_NUMBER: &EntryName = &EntryName(n!(0xe57aa85d21ce89d8));
pub const ROOT_BUY: &EntryName = &EntryName(n!(0x0d17b77b51b82d2e));
pub const SACRED_FOREST_FIRST_TIME_BLOCK: &EntryName = &EntryName(n!(0x2976d2306c15aa71));
pub const SAGE_OF_FIRE_NAVI_SCORCHING: &EntryName = &EntryName(n!(0x780533dbda5faad7));
pub const SELECT_ITEM_CHECK_AVAILABLE: &EntryName = &EntryName(n!(0xbbd1417268be1a58));
pub const SELL: &EntryName = &EntryName(n!(0x57a6e024d5764965));
pub const SELL_INPUT_RETURN2: &EntryName = &EntryName(n!(0x2fa6ab3e0c8eef6a));
pub const SELL_MASK: &EntryName = &EntryName(n!(0x2ef3fcee879ddd69));
pub const SESSION_START: &EntryName = &EntryName(n!(0x6b6431e9ed5d6bbd));
pub const SET_FISH_SIZE: &EntryName = &EntryName(n!(0x28e3576865711f60));
pub const SIMPLE_SHOP_ROOT: &EntryName = &EntryName(n!(0xff7a30ea66d19f0f));
pub const SIMPLE_SHOP_ROOT_3_CHOICES: &EntryName = &EntryName(n!(0x11b427b0f8d6c57b));
pub const SIMPLE_SHOP_ROOT_ENEMY_SCRUB_BUSINESS_POUCH: &EntryName =
    &EntryName(n!(0x3aa9dce09d07543b));
pub const SIMPLE_SHOP_ROOT_NPC_GORON_MEDIGORON_ADULT: &EntryName =
    &EntryName(n!(0x57106bd21b80c3b3));
pub const SIMPLE_SHOP_SUB_SCRUB_BUSINESS_ONE_TIME: &EntryName = &EntryName(n!(0xe0d1f262b474e438));
pub const STEP01_NPC_HYLIA_IMPA_CHILD_TALK: &EntryName = &EntryName(n!(0x1f45a96353cd9034));
pub const STONE_OF_WATER_BOSS_APPEAR: &EntryName = &EntryName(n!(0xd287d39f5162392b));
pub const SUB_EVENT_GET_GLASS_TRUTH_NAVI_REPEAT: &EntryName = &EntryName(n!(0xdb3cb1021217ef49));
pub const SUB_PLAY_OCARINA_SEQUENCE_FAIRY_FOUNTAIN: &EntryName = &EntryName(n!(0x6fda61bc03484766));
pub const SUCCESS: &EntryName = &EntryName(n!(0x92a0d19a28995530));
pub const SUCCESS_: &EntryName = &EntryName(n!(0xc09997f2fc8c2b9d));
pub const TAKEN_REWARD_COMMON_EVENT: &EntryName = &EntryName(n!(0xe9d178b7c7daf0ee));
pub const TAKEN_REWARD_COMMON_EVENT_200_RUPEE: &EntryName = &EntryName(n!(0x3c6a1f461eb6c98c));
pub const TALK: &EntryName = &EntryName(n!(0x03c95cfb08fae04f));
pub const TEACH_NEW_MUSIC: &EntryName = &EntryName(n!(0x7b1c6cf888f40a37));
pub const UNLOCK_GANON_BOSS_ROOM_MOVE_TO0: &EntryName = &EntryName(n!(0xb9ef8ca8e8c51666));
pub const WATER_TEMPLE_WATER_LEVEL_CHANGE_NAVI: &EntryName = &EntryName(n!(0x9155f7277d07d4e2));
pub const WINDOWHINT: &EntryName = &EntryName(n!(0xbff63688005418c0));
pub const WINDOWHINT_1: &EntryName = &EntryName(n!(0x49859dbad08ad194));
pub const WINDOWHINT_4: &EntryName = &EntryName(n!(0x49859abad08acc7b));

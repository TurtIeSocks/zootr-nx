//! The logic modules: the graphs in `Logic/` the game runs for a map, a room or
//! an actor, each by its file's name.

use super::ModuleName;

pub const BIG_POE_SET: &ModuleName = &ModuleName(n!(0x579f67827be6470b));
pub const COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1: &ModuleName = &ModuleName(n!(0xc367585dc48dbaf2));
pub const DEATH_MOUNTAIN_CRATER_ADULT_PREFAB_E63C: &ModuleName =
    &ModuleName(n!(0x672a6bef06c1260b));
pub const DUNGEON_SWITCH_SHUTTER_BOSS_WITH_CHAIN_LOCK_SET_15E6: &ModuleName =
    &ModuleName(n!(0xf831b9c98cf3219f));
pub const ENEMY_DUNGEON_BOSS_MORPHA_PREFAB_870E: &ModuleName = &ModuleName(n!(0x7be88f5a8f173c43));
pub const ENEMY_DUNGEON_BOSS_VOLVAGIA_MAIN_E0CF: &ModuleName = &ModuleName(n!(0xb80f8d3e98092c86));
pub const FIRE_TEMPLE_LEVEL_ROOM_02_PREFAB_BDC7: &ModuleName = &ModuleName(n!(0x19cb46838a78f5b4));
pub const FOREST_TEMPLE_LEVEL_ROOM_02_PREFAB_7182: &ModuleName =
    &ModuleName(n!(0x02517e0abba14fe3));
pub const FOREST_TEMPLE_LEVEL_ROOM_22_PREFAB_BE60: &ModuleName =
    &ModuleName(n!(0xa12102fd6a3f07c8));
pub const GERUDO_VALLEY_ADULT_PREFAB_9E43: &ModuleName = &ModuleName(n!(0x131e54f64aefe67e));
pub const GIMMICK_DODONGO_CAVERN_CRACK_FLOOR_64AB: &ModuleName =
    &ModuleName(n!(0x4e65e2ee1cca04f5));
pub const GIMMICK_DODONGO_CAVERN_MIDDLE_BOSS01_2807: &ModuleName =
    &ModuleName(n!(0x58468dcbdbac48be));
pub const GIMMICK_DODONGO_CAVERN_MIDDLE_BOSS02_6DEE: &ModuleName =
    &ModuleName(n!(0x4bf931d837158cf6));
pub const GIMMICK_NIGHTTIME_SKULLTULA_GOLD_APPEAR_05A9: &ModuleName =
    &ModuleName(n!(0xba33f21cf60935c1));
pub const GORON_CITY_COMMON_2AA4: &ModuleName = &ModuleName(n!(0x9899a8c8ab301514));
pub const HRL_MARKET_CHILD_DOG_PREFAB_7574: &ModuleName = &ModuleName(n!(0x5f0ad4d3e9a0f33e));
pub const HYRULE_FIELD_CHILD_PREFAB_32F7: &ModuleName = &ModuleName(n!(0xe03776a923158da3));
pub const HYRULE_FIELD_CHILD_PREFAB_592D: &ModuleName = &ModuleName(n!(0x968dc8baa4187b11));
pub const HYRULE_FIELD_CHILD_PREFAB_F06D: &ModuleName = &ModuleName(n!(0x297b28435073bc05));
pub const HYRULE_FIELD_LAKE_HYLIA_ADULT_PREFAB_8C26: &ModuleName =
    &ModuleName(n!(0x9fef7e402d7e15b7));
pub const HYRULE_FIELD_LAKE_HYLIA_CHILD_PREFAB_9E98: &ModuleName =
    &ModuleName(n!(0x36dfd20d9e9fec1f));
pub const INSIDE_GANON_CASTLE_LEVEL_ROOM_01_PREFAB_75AF: &ModuleName =
    &ModuleName(n!(0x69a6ac7fe476ac1a));
pub const INSIDE_GANON_CASTLE_LEVEL_ROOM_01_PREFAB_E183: &ModuleName =
    &ModuleName(n!(0x37188409a0d31386));
pub const INSIDE_JABU_JABU_BELLY_LEVEL_ROOM_15_PREFAB_39E3: &ModuleName =
    &ModuleName(n!(0x470bbf143ce9dee3));
pub const INSIDE_THE_DEKU_TREE_LEVEL_ROOM_A_PREFAB_66A2: &ModuleName =
    &ModuleName(n!(0x4e91e827053315cb));
pub const INSIDE_THE_DEKU_TREE_LEVEL_ROOM_E_PREFAB_E259: &ModuleName =
    &ModuleName(n!(0x4d84b03946d38f45));
pub const KAKARIKO_VILLAGE_CHILD_GATE_CLOSE_PREFAB_6B8B: &ModuleName =
    &ModuleName(n!(0xfc477b7ab0d3da97));
pub const KAKARIKO_VILLAGE_CHILD_OPEN_GATE_PREFAB_1FCC: &ModuleName =
    &ModuleName(n!(0xda736feab626d152));
pub const KAKARIKO_VILLAGE_CHILD_PREFAB_6885: &ModuleName = &ModuleName(n!(0xe306ccd7ae758742));
pub const LON_LON_RANCH_CHILD_NO_TERRAIN_PREFAB_72FC: &ModuleName =
    &ModuleName(n!(0xcd7fdc2b5bb11ea7));
pub const LOST_WOOD_ADULT_PREFAB_B5E7: &ModuleName = &ModuleName(n!(0xbd191302958d8f74));
pub const LOST_WOOD_COMMON_91CD: &ModuleName = &ModuleName(n!(0xa3f31d9626c03852));
pub const MARKET_ADULT_PREFAB_7F43: &ModuleName = &ModuleName(n!(0xd53d3f0527f3ca4e));
pub const MARKET_ADULT_PREFAB_89DA: &ModuleName = &ModuleName(n!(0xe87e05edd184ea1a));
pub const MARKET_CHILD_PREFAB_0A39: &ModuleName = &ModuleName(n!(0x49b933cead22b357));
pub const MARKET_CHILD_PREFAB_0C76: &ModuleName = &ModuleName(n!(0x59c5faceb5dd9e30));
pub const MARKET_CHILD_PREFAB_7C39: &ModuleName = &ModuleName(n!(0xd34aa1c79039b562));
pub const MARKET_CHILD_PREFAB_7DCB: &ModuleName = &ModuleName(n!(0xede361c79f767a42));
pub const MARKET_CHILD_PREFAB_F3A2: &ModuleName = &ModuleName(n!(0x6e7ab422b6bbbed0));
pub const MARKET_COMMON_F252: &ModuleName = &ModuleName(n!(0x22980c4174e4b7db));
pub const MINI_GAME_CATCH_CUCCO_C69B: &ModuleName = &ModuleName(n!(0xdabdd8603ef3cdde));
pub const NORMAL_DOOR_SINGLE_KAKARIKO_ADF3: &ModuleName = &ModuleName(n!(0xc5897ffb17e09fda));
pub const OBJ_DOOR_SHOP_BOMB_CHU_26FC: &ModuleName = &ModuleName(n!(0x386597f7425e6c20));
pub const OBJ_DOOR_SHOP_HIT_TARGET_F80F: &ModuleName = &ModuleName(n!(0x114de499ef827761));
pub const RESTRICTED_DOOR_SINGLE_GRAVEYARD_831C: &ModuleName = &ModuleName(n!(0xb2ffb2ae23bf4391));
pub const RESTRICTED_DOOR_SINGLE_KAKARIKO_ABSENCE_7DE2: &ModuleName =
    &ModuleName(n!(0x508436b244b3afad));
pub const RESTRICTED_DOOR_SINGLE_MINIGAME_LON_LON_RANCH_727F: &ModuleName =
    &ModuleName(n!(0x557f0c1e4a60da61));
pub const SHADOW_TEMPLE_LEVEL_ROOM_B3FB4F_O_PREFAB_F595: &ModuleName =
    &ModuleName(n!(0xadcc76f64c8fba1e));
pub const SPIRIT_TEMPLE_LEVEL_ROOM_33_PREFAB_B8EC: &ModuleName =
    &ModuleName(n!(0x6a6cf72c0bccaaf3));
pub const WATER_TEMPLE_LEVEL_ROOM_23_PREFAB_EB85: &ModuleName = &ModuleName(n!(0x67b80ea96968e940));
pub const ZORA_DOMAIN_ADULT_COMMON_1185: &ModuleName = &ModuleName(n!(0xbba47402eb7813d8));
pub const ZORA_DOMAIN_ADULT_COMMON_3B0A: &ModuleName = &ModuleName(n!(0x4227b1129df0d563));
pub const ZORA_DOMAIN_ADULT_COMMON_8AC9: &ModuleName = &ModuleName(n!(0xd3f7b04e376758ee));
pub const ZORA_DOMAIN_ADULT_COMMON_F0E4: &ModuleName = &ModuleName(n!(0xe7c75989808e117a));
pub const ZORA_FOUNTAIN_ADULT_PREFAB_C60B: &ModuleName = &ModuleName(n!(0xcaa0646ad53a839b));
pub const ZORA_FOUNTAIN_CHILD_PREFAB_41C4: &ModuleName = &ModuleName(n!(0x98fc693e2a6c28f2));
pub const ZORA_RIVER_ADULT_PREFAB_0AD7: &ModuleName = &ModuleName(n!(0x6b3e51c5b7811666));
pub const ZORA_RIVER_ADULT_PREFAB_3667: &ModuleName = &ModuleName(n!(0x1520d0dfbd323012));

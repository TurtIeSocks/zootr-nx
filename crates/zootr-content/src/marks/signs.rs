//! The models signs show, each painted violet while it holds a check.

use super::{Model, Paint};
use crate::known::{actor, field, texture};
use crate::paint::VIOLET;

/// A sign's model in `$project`, its `$albedo`s violet.
macro_rules! sign {
    ($project:expr, $fmdb:expr, [$($albedo:ident),+ $(,)?]) => {
        Model {
            project: $project,
            fmdb: $fmdb,
            albedos: &[$(texture::$albedo),+],
            paint: Paint::Tint(VIOLET),
            colored: false,
        }
    };
}

/// A wooden sign: Kokiri Forest's, and the guide action signs.
pub(super) static SIGNBOARD: Model = sign!(
    field::OBJ_KOKIRI_SIGNBOARD_A,
    actor::OBJ_KOKIRI_SIGNBOARD_A_01.name(),
    [WOOD_SIGN_BOARD_A_ALB]
);

/// A wooden signpost.
pub(super) static GUIDE_POST_01: Model = sign!(
    field::OBJ_KOKIRI_GUIDE_POST_A,
    field::OBJ_KOKIRI_GUIDE_POST_A_01,
    [WOOD_GUIDE_POST_A_ALB]
);

/// A wooden signpost, its other shape.
pub(super) static GUIDE_POST_02: Model = sign!(
    field::OBJ_KOKIRI_GUIDE_POST_A,
    field::OBJ_KOKIRI_GUIDE_POST_A_02,
    [WOOD_GUIDE_POST_A_ALB]
);

/// A Zora's Domain signpost.
pub(super) static ZORA_POST_01: Model = sign!(
    field::OBJ_ZORA_GUIDE_POST_A,
    actor::OBJ_ZORA_GUIDE_POST_A_01.name(),
    [ZORA_GUIDE_POST_A_ALB]
);

/// A Zora's Domain signpost, its other shape.
pub(super) static ZORA_POST_02: Model = sign!(
    field::OBJ_ZORA_GUIDE_POST_A,
    actor::OBJ_ZORA_GUIDE_POST_A_02.name(),
    [ZORA_GUIDE_POST_A_ALB]
);

/// A Zora's Domain sign.
pub(super) static ZORA_SIGN: Model = sign!(
    field::OBJ_ZORA_SIGNBOARD_A,
    field::OBJ_ZORA_SIGNBOARD_A_01,
    [WOOD_SIGN_BOARD_ZORA_A_ALB]
);

/// Death Mountain Crater's stone sign.
pub(super) static CRATER_SIGN: Model = sign!(
    field::OBJ_DEATH_MT_CRATER_SIGNBOARD_A,
    actor::OBJ_DEATH_MT_CRATER_SIGNBOARD_A_01.name(),
    [ROCK_DEATH_MT_CRATER_SIGNBOARD_A_ALB]
);

/// Death Mountain Trail's stone sign.
pub(super) static TRAIL_SIGN: Model = sign!(
    field::OBJ_DEATH_MT_TRAIL_SIGNBOARD_A,
    actor::OBJ_DEATH_MT_TRAIL_SIGNBOARD_A_01.name(),
    [ROCK_DEATH_MT_TRAIL_SIGNBOARD_A_01_ALB]
);

/// Lake Hylia's fishing sign: its board, its plank's shared albedo left.
pub(super) static LAKE_SIGN: Model = sign!(
    field::OBJ_LAKE_HRL_SIGN_BOARD_A,
    actor::OBJ_LAKE_HRL_SIGN_BOARD_A_01.name(),
    [OBJ_LAKE_HRL_SIGN_BOARD_A_01_ALB]
);

/// The Market's sign, drawn as the mask shop's board.
pub(super) static MASK_SIGN: Model = sign!(
    field::LAND_HRL_CITY_SHOP_MASK_INSIDE,
    field::LAND_HRL_CITY_SHOP_MASK_INSIDE_BOAD,
    [HRL_CITY_SHOP_MASK_INSIDE_PARTS_D_ALB]
);

/// A shop's hanging sign, the Market's and Kakariko's.
pub(super) static SHOP_SIGN: Model = sign!(
    field::LAND_KAKARIKO_BUILDING_A,
    actor::LAND_KAKARIKO_SHOP_SIGN_A_02.name(),
    [WOOD_KAKARIKO_SIGNBOARD_B_ALB, ETC_KAKARIKO_SHEIKAH_A_ALB]
);

/// Lon Lon Ranch's door sign.
pub(super) static DOOR_SIGN: Model = sign!(
    field::LAND_LON_LON_DOOR_SIGN_A,
    actor::LAND_LON_LON_DOOR_SIGN_A_01.name(),
    [LAND_LON_LON_DOOR_SIGN_A_01_ALB]
);

/// A shooting gallery's rules sign.
pub(super) static RULES_SIGN: Model = sign!(
    field::LAND_HRL_CITY_SHOP_HIT_TARGET_INSIDE,
    field::LAND_HRL_CITY_SHOP_HIT_TARGET_INSIDE_SIGN_BOARD,
    [LAND_HRL_CITY_SHOP_HIT_TARGET_INSIDE_RULE_ALB]
);

/// Hyrule Field's stone sign.
pub(super) static STONE_SIGN_01: Model = sign!(
    field::LAND_HRL_FIELD_FIELD_PROP_A,
    field::LAND_HRL_FIELD_STONE_SIGN_BOARD_A_01,
    [ROCK_HRL_FIELD_STONE_SIGN_BOARD_A_01_ALB]
);

/// Hyrule Field's stone sign, its other shape.
pub(super) static STONE_SIGN_02: Model = sign!(
    field::LAND_HRL_FIELD_FIELD_PROP_A,
    field::LAND_HRL_FIELD_STONE_SIGN_BOARD_A_02,
    [
        ROCK_HRL_FIELD_STONE_SIGN_BOARD_A_01_ALB,
        ROCK_HRL_FIELD_STONE_SIGN_BOARD_A_02_ALB
    ]
);

/// Dodongo's Cavern's tablets: the slab, its bones and rubble left.
pub(super) static DODONGO_TABLET_01: Model = sign!(
    field::OBJ_DODONGO_CAVE_STONE_TABLET_A,
    actor::OBJ_DODONGO_CAVE_STONE_TABLET_A_01.name(),
    [ROCK_DODONGO_CAVE_STONE_TABLET_A_ALB]
);

pub(super) static DODONGO_TABLET_02: Model = sign!(
    field::OBJ_DODONGO_CAVE_STONE_TABLET_A,
    actor::OBJ_DODONGO_CAVE_STONE_TABLET_A_02.name(),
    [ROCK_DODONGO_CAVE_STONE_TABLET_B_ALB]
);

/// The Spirit Temple's lobby tablets.
pub(super) static SPIRIT_TABLET_01: Model = sign!(
    field::OBJ_SPIRIT_TEMPLE_STONE_TABLET_A,
    actor::OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_01.name(),
    [
        OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_01_ALB,
        OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_02_ALB,
        OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_03_ALB
    ]
);

pub(super) static SPIRIT_TABLET_02: Model = sign!(
    field::OBJ_SPIRIT_TEMPLE_STONE_TABLET_A,
    actor::OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_02.name(),
    [
        OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_01_ALB,
        OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_02_ALB,
        OBJ_SPIRIT_TEMPLE_STONE_TABLET_A_03_ALB
    ]
);

/// The Shadow Temple's wall plaques.
pub(super) static SHADOW_WALL_SIGN: Model = sign!(
    field::OBJ_SHADOW_TEMPLE_AREA_START_A,
    actor::OBJ_SHADOW_TEMPLE_AREA_START_A_01.name(),
    [CMN_TEX_ETC_SHADOW_TEMPLE_AREA_START_A_ALB]
);

/// The Shadow Temple's bird statue: the plaque it carries, the bird left.
pub(super) static SHADOW_STATUE: Model = sign!(
    field::OBJ_SHADOW_TEMPLE_STATUE_A,
    actor::OBJ_SHADOW_TEMPLE_STATUE_A_01.name(),
    [CMN_TEX_ETC_SHADOW_TEMPLE_STONE_MONUMENT_A_ALB]
);

/// The plaques the Shadow Temple and the Well share, on a floor or a wall.
pub(super) static MONUMENT_02: Model = sign!(
    field::OBJ_WELL_MONUMENT_A,
    actor::OBJ_WELL_MONUMENT_A_02.name(),
    [CMN_TEX_ETC_SHADOW_TEMPLE_STONE_MONUMENT_A_ALB]
);

pub(super) static MONUMENT_03: Model = sign!(
    field::OBJ_WELL_MONUMENT_A,
    actor::OBJ_WELL_MONUMENT_A_03.name(),
    [CMN_TEX_ETC_SHADOW_TEMPLE_STONE_MONUMENT_A_ALB]
);

pub(super) static MONUMENT_04: Model = sign!(
    field::OBJ_WELL_MONUMENT_A,
    actor::OBJ_WELL_MONUMENT_A_04.name(),
    [CMN_TEX_ETC_SHADOW_TEMPLE_STONE_MONUMENT_A_ALB]
);

/// The board in Saria's and Mido's houses, its rope left.
pub(super) static MESSAGE_BOARD: Model = sign!(
    field::OBJ_KOKIRI_MESSAGE_BOARD_A,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_01.name(),
    [KOKIRI_WOOD_BOARD_A_01_ALB, WOOD_KOKIRI_MESSAGE_BOARD_B_ALB]
);

/// The Graveyard's Sheikah stone.
pub(super) static GRAVEYARD_STONE: Model = sign!(
    field::OBJ_GRAVEYARD_A,
    actor::OBJ_GRAVEYARD_MONUMENT_A_01.name(),
    [READ_MONUMENT_GRAVEYARD_ASSETS_A_ALB]
);

/// Dampé's headstone.
pub(super) static DAMPE_TOMB: Model = sign!(
    field::OBJ_TOMBSTONE_A,
    actor::OBJ_TOMBSTONE_A_02.name(),
    [GENERAL_TOMBSTONE_GRAVEYARD_ASSETS_A_ALB]
);

/// The stone at Zora's River's altar, the altar left.
pub(super) static RIVER_STONE: Model = sign!(
    field::LAND_ZORA_RIVER_ALTAR_A,
    actor::LAND_ZORA_RIVER_ALTAR_A_02.name(),
    [ROCK_ZORA_RIVER_STONE_MONUMENT_A_ALB]
);

/// The Haunted Wasteland's tablet.
pub(super) static GERUDO_TABLET: Model = sign!(
    field::OBJ_GERUDO_STONE_TABLET_A,
    actor::OBJ_GERUDO_STONE_TABLET_A_01.name(),
    [OBJ_GERUDO_STONE_TABLET_A_01_ALB]
);

/// Lake Hylia's Fire Arrows tablet, its shared grass left.
pub(super) static LAKE_TABLET: Model = sign!(
    field::OBJ_LAKE_HRL_STONE_TABLET_A,
    actor::OBJ_LAKE_HRL_STONE_TABLET_A_01.name(),
    [LAKE_HRL_STONE_TABLET_A_ALB]
);

/// The Temple of Time's altar, its shared trim left.
pub(super) static ALTAR: Model = sign!(
    field::OBJ_TIME_TEMPLE_SPIRIT_STONE_BASE_A,
    actor::OBJ_TIME_TEMPLE_SPIRIT_STONE_BASE_A_01.name(),
    [LAND_TEMPLE_OF_TIME_SPIRT_STONE_BASE_A_01_ALB]
);

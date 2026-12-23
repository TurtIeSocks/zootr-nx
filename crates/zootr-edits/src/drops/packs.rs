//! Which tables the drop settings change, and every pack with a copy of one:
//! whichever loads first serves its table to all.

use crate::known::{ActorName, Name, actor, drop_table};

/// Who drops a table's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// What a breakable rolls when its spot has no drop set.
    Breakable,
    Enemy,
    /// What a spot's set drop or a mini-boss gives: only its size changes.
    Set,
}

impl Family {
    /// The family of the sub-table at `path` in a pack, or `None` for one
    /// the settings leave alone: tokens, spirits, Deku Baba drops, stolen
    /// gear, what the last fights hand out, and the club Moblin's, which
    /// inherits its rows from [`Self::Enemy`] tables in its own pack.
    pub fn of(path: &str) -> Option<Self> {
        let name = path.strip_prefix("Drop/DropSubTable/")?.split('.').next()?;
        let has = |tables: &[&Name]| tables.iter().any(|t| ***t == *name);
        [
            (Self::Breakable, BREAKABLE),
            (Self::Enemy, ENEMY),
            (Self::Set, SET),
        ]
        .into_iter()
        .find_map(|(family, tables)| has(tables).then_some(family))
    }
}

const BREAKABLE: &[&Name] = &[
    drop_table::ENEMY_RUPEE_02,
    drop_table::OBJ_GERUDO_COW_BONE_DECORATION_A_01,
    drop_table::RESOURCE_SUPPLY_00,
    drop_table::RESOURCE_SUPPLY_01,
    drop_table::RESOURCE_SUPPLY_02,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS_BOMB,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS_HEART_BOMB,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS_HEAR_MAGIC,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS_MAGIC_HEAR,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS_NO_BOMB,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS_POT_CHILD,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS_POT_CHILD_HEART,
    drop_table::RESOURCE_SUPPLY_BEFORE_BOSS_RANGE_WEAPON,
    drop_table::RESOURCE_SUPPLY_BROKEN_ROCK_01,
];

const ENEMY: &[&Name] = &[
    drop_table::ENEMY_BOMB_00,
    drop_table::ENEMY_MAGIC_JAR_00,
    drop_table::ENEMY_MAGIC_JAR_01,
    drop_table::ENEMY_MAGIC_JAR_02,
    drop_table::ENEMY_RUPEE_00,
    drop_table::ENEMY_RUPEE_01,
    drop_table::ENEMY_RUPEE_03,
    drop_table::HIGH_LEVEL_ENEMY_00,
    drop_table::HIGH_LEVEL_ENEMY_00_STALFOS,
    drop_table::HIGH_LEVEL_ENEMY_01,
    drop_table::LOW_LEVEL_ENEMY_00,
    drop_table::LOW_LEVEL_ENEMY_01,
    drop_table::LOW_LEVEL_ENEMY_02,
    drop_table::LOW_LEVEL_ENEMY_03,
    drop_table::LOW_LEVEL_ENEMY_04,
    drop_table::LOW_LEVEL_ENEMY_ICE,
    drop_table::LOW_LEVEL_ENEMY_LIGHT,
    drop_table::MIDDLE_LEVEL_ENEMY_00,
];

const SET: &[&Name] = &[
    drop_table::ENEMY_RANGED_WEAPON_00,
    drop_table::ENEMY_RANGED_WEAPON_01,
    drop_table::ENEMY_RANGED_WEAPON_02,
    drop_table::OBJ_BOMB,
    drop_table::OBJ_BOMB_01,
    drop_table::OBJ_BOMB_02,
    drop_table::OBJ_DEKU_NUT,
    drop_table::OBJ_DEKU_STICK,
    drop_table::OBJ_FAIRY,
    drop_table::OBJ_HEART,
    drop_table::OBJ_MAGIC_JAR_SMALL,
    drop_table::RANGE_WEAPON_01,
    drop_table::RANGE_WEAPON_02,
    drop_table::RESOURCE_SUPPLY_GOHMA,
];

/// Every pack with a [`Family::Breakable`] table. The [`Family::Set`] ones
/// of pots and the like sit in these too.
pub const BREAKABLES: &[&ActorName] = &[
    actor::ENEMY_FLYING_POT,
    actor::ENEMY_FLYING_POT_ICE_CAVERN,
    actor::ENEMY_FLYING_POT_SHADOW_TEMPLE,
    actor::ENEMY_FLYING_POT_SPIRIT_TEMPLE,
    actor::LAND_TREE_BASE_M,
    actor::OBJ_BROKEN_BOX_A_01,
    actor::OBJ_BROKEN_BOX_A_01_DREAM,
    actor::OBJ_BROKEN_BOX_A_03,
    actor::OBJ_BROKEN_ROCK_A_01,
    actor::OBJ_BROKEN_ROCK_A_02,
    actor::OBJ_GERUDO_COW_BONE_DECORATION_A_01,
    actor::OBJ_GERUDO_COW_BONE_DECORATION_B_01,
    actor::OBJ_GERUDO_COW_BONE_DECORATION_B_02,
    actor::OBJ_GERUDO_COW_BONE_DECORATION_B_03,
    actor::OBJ_GERUDO_HANGING_SIGN_B_01,
    actor::OBJ_GERUDO_PALM_FRUIT_A_01,
    actor::OBJ_GERUDO_PALM_TREE_A_01,
    actor::OBJ_KOKIRI_BEEHIVE_A_01,
    actor::OBJ_LIFT_ROCK_A_01,
    actor::OBJ_PLANT_GRASS_A_01,
    actor::OBJ_PLANT_GRASS_A_01_RESPAWN,
    actor::OBJ_POT_A_01,
    actor::OBJ_POT_A_02,
    actor::OBJ_POT_A_02_RESPAWN,
    actor::OBJ_POT_A_03,
    actor::OBJ_POT_A_03_DREAM,
    actor::OBJ_POT_A_04,
    actor::OBJ_POT_A_05,
    actor::OBJ_POT_A_05_DREAM,
    actor::OBJ_POT_A_05_RESPAWN,
    actor::OBJ_POT_A_06,
    actor::OBJ_POT_A_06_DREAM,
    actor::OBJ_POT_A_07,
    actor::OBJ_POT_A_07_RESPAWN,
    actor::OBJ_POT_A_08,
    actor::OBJ_POT_A_08_RESPAWN,
    actor::OBJ_T_BOX_A_04,
    actor::OBJ_TREE_A_01,
    actor::OBJ_TREE_A_02,
    actor::OBJ_TREE_TUTORIAL_A_01,
];

/// Every pack with a [`Family::Enemy`] table.
pub const ENEMIES: &[&ActorName] = &[
    actor::ENEMY_AMOS,
    actor::ENEMY_BABY_DODONGO,
    actor::ENEMY_BEAMOS,
    actor::ENEMY_BEAMOS_FOR_HIGH_PLACE,
    actor::ENEMY_BIRI,
    actor::ENEMY_BUBBLE_BLUE,
    actor::ENEMY_BUBBLE_GREEN,
    actor::ENEMY_BUBBLE_GREEN_BIG,
    actor::ENEMY_BUBBLE_RED,
    actor::ENEMY_BUBBLE_WHITE,
    actor::ENEMY_DEAD_HAND,
    actor::ENEMY_DINOLFOS,
    actor::ENEMY_DODONGO,
    actor::ENEMY_DUNGEON_BOSS_GOHMA_EGG,
    actor::ENEMY_FLOORMASTER,
    actor::ENEMY_FLOORMASTER_TRUTH,
    actor::ENEMY_FREEZARD,
    actor::ENEMY_FREEZARD_FIXED,
    actor::ENEMY_GIBDO,
    actor::ENEMY_GOHMA_EGG,
    actor::ENEMY_GOHMA_LARVA,
    actor::ENEMY_GUAY,
    actor::ENEMY_GUAY_BOSS,
    actor::ENEMY_GUAY_FIXED,
    actor::ENEMY_GUAY_FLOCK,
    actor::ENEMY_IRON_KNUCKLE_BLACK,
    actor::ENEMY_IRON_KNUCKLE_SILVER,
    actor::ENEMY_IRON_KNUCKLE_WHITE,
    actor::ENEMY_KEESE,
    actor::ENEMY_KEESE_FIRE,
    actor::ENEMY_KEESE_ICE,
    actor::ENEMY_KEESE_TRUTH,
    actor::ENEMY_LEEVER,
    actor::ENEMY_LEEVER_BIG,
    actor::ENEMY_LEEVER_FIXED,
    actor::ENEMY_LIKE_LIKE,
    actor::ENEMY_LIZALFOS,
    actor::ENEMY_MIDDLE_BOSS_BIG_OCTO,
    actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER,
    actor::ENEMY_MOBLIN,
    actor::ENEMY_MOBLIN_CLUB,
    actor::ENEMY_OCTOROK,
    actor::ENEMY_PEAHAT,
    actor::ENEMY_PEAHAT_AIRCRAFT_CARRIER,
    actor::ENEMY_PEAHAT_LARVA_INDEPENDENT,
    actor::ENEMY_POE_AMY,
    actor::ENEMY_POE_BETH,
    actor::ENEMY_POE_JOELLE,
    actor::ENEMY_POE_SISTERS_BASE,
    actor::ENEMY_RE_DEAD,
    actor::ENEMY_RE_DEAD_ALWAYS_RESPAWN,
    actor::ENEMY_SCRUB_MAD,
    actor::ENEMY_SHABOM,
    actor::ENEMY_SHABOM_ALWAYS_RESPAWN,
    actor::ENEMY_SHELL_BLADE,
    actor::ENEMY_SKULLTULA,
    actor::ENEMY_SKULLTULA_TRUTH,
    actor::ENEMY_SKULLWALLTULA,
    actor::ENEMY_SPIKE,
    actor::ENEMY_STALCHILD,
    actor::ENEMY_STALCHILD_BIG,
    actor::ENEMY_STALFOS,
    actor::ENEMY_STALFOS_ALWAYS_RESPAWN,
    actor::ENEMY_STALFOS_FOR_CHILD,
    actor::ENEMY_STALFOS_WEAK,
    actor::ENEMY_STINGER,
    actor::ENEMY_STINGER_UNDER_WATER,
    actor::ENEMY_TAILPASARAN,
    actor::ENEMY_TEKTITE_BLUE,
    actor::ENEMY_TEKTITE_RED,
    actor::ENEMY_TORCH_SLUG,
    actor::ENEMY_TRICKY_DOOR,
    actor::ENEMY_TRICKY_DOOR_SPIRIT_TEMPLE,
    actor::ENEMY_WALLMASTER,
    actor::ENEMY_WOLFOS,
    actor::ENEMY_WOLFOS_WHITE,
];

/// The packs with only [`Family::Set`] tables.
pub const SETS: &[&ActorName] = &[actor::ENEMY_MIDDLE_BOSS_POE_MEG];

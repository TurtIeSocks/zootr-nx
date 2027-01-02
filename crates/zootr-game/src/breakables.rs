//! What Link breaks for the item inside, by the actors the game places.

use crate::known::{ActorName, actor};

/// Every pot. The `_Respawn` ones come back with their area.
pub const POTS: &[&ActorName] = &[
    actor::OBJ_POT_A_01,
    actor::OBJ_POT_A_02,
    actor::OBJ_POT_A_03,
    actor::OBJ_POT_A_04,
    actor::OBJ_POT_A_05,
    actor::OBJ_POT_A_06,
    actor::OBJ_POT_A_07,
    actor::OBJ_POT_A_08,
    actor::OBJ_POT_A_02_RESPAWN,
    actor::OBJ_POT_A_05_RESPAWN,
    actor::OBJ_POT_A_07_RESPAWN,
    actor::OBJ_POT_A_08_RESPAWN,
    // The Dream World's stages, copies of the rooms their fights are in.
    actor::OBJ_POT_A_03_DREAM,
    actor::OBJ_POT_A_05_DREAM,
];

/// Wooden crates, which break to a rolling Link.
pub const CRATES: &[&ActorName] = &[actor::OBJ_BROKEN_BOX_A_01, actor::OBJ_BROKEN_BOX_A_01_DREAM];

/// Small rocks Link lifts and throws, both of the light grade.
pub const ROCKS: &[&ActorName] = &[actor::OBJ_LIFT_ROCK_A_01, actor::OBJ_LIFT_ROCK_A_03];

/// Grass shrubs Link cuts or lifts: the plain tuft, and its copy that grows
/// back after a cut. The tall ones are [`TALL_GRASS`], and Hyrule Field's own
/// [`FIELD_GRASS`].
pub const GRASS: &[&ActorName] = &[
    actor::OBJ_PLANT_GRASS_A_01,
    actor::OBJ_PLANT_GRASS_A_01_RESPAWN,
];

/// The tall grass shrubs: a bigger model of the same plant, with bugs of its
/// own.
pub const TALL_GRASS: &[&ActorName] = &[actor::OBJ_PLANT_GRASS_A_03];

/// The grass the game places in Hyrule Field, of its Kokiri plants. It drops
/// from a table of its own and can't be lifted.
pub const FIELD_GRASS: &[&ActorName] = &[actor::LAND_KOKIRI_PLANT_A_02_DROP_FIXED_03];

/// Bushes Link cuts: Kokiri Forest's ferns and leafy plants.
pub const BUSHES: &[&ActorName] = &[
    actor::LAND_KOKIRI_ZENMAI_A_02,
    actor::LAND_KOKIRI_PLANT_G_01,
];

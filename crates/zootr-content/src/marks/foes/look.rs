//! Where the Triforce piece goes on each enemy's model.

use crate::known::{Name, actor, field};

/// An enemy's model, and the piece over it.
pub(super) struct Look {
    /// Its project and its fmdb, which every enemy's model shares a name
    /// for.
    pub(super) model: &'static Name,
    /// The material whose first shape the piece is added to: a solid one
    /// that draws a plain albedo.
    pub(super) material: &'static Name,
    /// How far over the model's floor the piece's foot is, in metres.
    pub(super) foot: f32,
    /// How tall the piece is, in metres.
    pub(super) height: f32,
}

const fn over(model: &'static Name, material: &'static Name, foot: f32, height: f32) -> Look {
    Look {
        model,
        material,
        foot,
        height,
    }
}

pub(super) const LOOKS: [Look; 8] = [
    over(field::PLAYER_ADULT_DARK, field::MT_HAND, 1.95, 0.4),
    over(
        actor::ENEMY_MIDDLE_BOSS_BIG_OCTO.name(),
        field::MT_FUR,
        4.8,
        1.0,
    ),
    over(
        field::ENEMY_MIDDLE_BOSS_FLARE_DANCER_CORE,
        field::MT_BODY,
        1.45,
        0.4,
    ),
    over(actor::ENEMY_DEAD_HAND.name(), field::MT_BODY, 3.8, 0.7),
    over(actor::ENEMY_POE_JOELLE.name(), field::MT_BODY, 1.95, 0.35),
    over(actor::ENEMY_POE_BETH.name(), field::MT_BODY, 1.75, 0.35),
    over(actor::ENEMY_POE_AMY.name(), field::MT_BODY, 1.85, 0.35),
    over(
        actor::ENEMY_MIDDLE_BOSS_POE_MEG.name(),
        field::MT_BODY,
        1.75,
        0.35,
    ),
];

/// The bone the piece hangs from, upright whatever the enemy does.
pub(super) const ROOT: &str = "Root";

/// Each word a marked copy of an enemy's name takes in place of the one
/// there, as long, as a model's rename needs.
pub(super) const WORDS: [(&str, &str); 2] = [("Enemy_", "EnemZ_"), ("Player_", "PlayeZ_")];

/// What a map of the material holds where the piece is drawn, by the end of
/// its name.
pub(super) const MAPS: [(&str, [u8; 4]); 7] = [
    ("_AO", [255; 4]),
    ("_Nrm", [128; 4]),
    ("_Rgh", [70, 70, 70, 255]),
    ("_Mtl", [0, 0, 0, 255]),
    ("_Emm", [0, 0, 0, 255]),
    ("_Emc", [0, 0, 0, 255]),
    ("_Fzn", [0, 0, 0, 255]),
];

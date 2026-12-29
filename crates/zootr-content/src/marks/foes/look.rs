//! Where the Triforce piece goes on each enemy's model.

use crate::known::{ActorName, Name, actor, field};

/// An enemy's model, and the piece over it.
pub(super) struct Look {
    /// Its project and its fmdb, which every enemy's model shares a name
    /// for.
    pub(super) model: &'static Name,
    /// The material whose first shape the piece is added to: a solid one
    /// that draws a plain albedo.
    pub(super) material: &'static Name,
    /// How far over the model's floor the piece's foot is, in metres. Over
    /// the tallest it stands in a fight, which can be well over its rest.
    pub(super) foot: f32,
    /// How tall the piece is, in metres.
    pub(super) height: f32,
    /// The bone it hangs from: the root, upright whatever the enemy does.
    pub(super) bone: &'static Name,
    /// Whether each of its materials is colored by a picture of a ball, by
    /// the way its surface faces, whatever its albedo: Dark Link's black.
    /// The piece takes its host's shape whole, a lit ball of its own and the
    /// marks' gold as its material's color.
    pub(super) balled: bool,
}

const fn over(model: &'static Name, material: &'static Name, foot: f32, height: f32) -> Look {
    Look {
        model,
        material,
        foot,
        height,
        bone: field::ROOT,
        balled: false,
    }
}

pub(super) const LOOKS: [Look; 9] = [
    // His teeth: he never shows them.
    Look {
        balled: true,
        ..over(field::PLAYER_ADULT_DARK, field::MT_TEETH, 1.95, 0.4)
    },
    over(
        actor::ENEMY_MIDDLE_BOSS_BIG_OCTO.name(),
        field::MT_FUR,
        5.5,
        1.0,
    ),
    over(
        field::ENEMY_MIDDLE_BOSS_FLARE_DANCER_CORE,
        field::MT_BODY,
        1.45,
        0.4,
    ),
    over(
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER.name(),
        field::MT_BUSTINN,
        4.3,
        0.6,
    ),
    // His root stays where he burrows. His body's bone takes the piece down.
    Look {
        bone: field::SKL_ROOT,
        ..over(actor::ENEMY_DEAD_HAND.name(), field::MT_BODY, 4.05, 0.6)
    },
    over(actor::ENEMY_POE_JOELLE.name(), field::MT_BODY, 2.5, 0.35),
    over(actor::ENEMY_POE_BETH.name(), field::MT_BODY, 2.15, 0.35),
    over(actor::ENEMY_POE_AMY.name(), field::MT_BODY, 2.3, 0.35),
    over(
        actor::ENEMY_MIDDLE_BOSS_POE_MEG.name(),
        field::MT_BODY,
        2.5,
        0.35,
    ),
];

/// Each enemy another actor hides until Link knocks it off, and that actor,
/// which the enemy's holder param spawns: a Flare Dancer's body of fire.
pub(super) const WORN: [(&ActorName, &ActorName); 1] = [(
    actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER,
    actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER_FIRE_BODY,
)];

/// Each word a marked copy of an enemy's name takes in place of the one
/// there, as long, as a model's rename needs.
pub(super) const WORDS: [(&str, &str); 3] = [
    ("Enemy_", "EnemZ_"),
    ("Player_", "PlayeZ_"),
    // Dark Link's teeth draw everyone's.
    ("CmnTex_", "CmnTeZ_"),
];

/// The sampler of a [`Look::balled`] material's picture of a ball.
pub(super) const BALL: &str = "_ec0";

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

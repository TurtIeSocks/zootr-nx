//! Where the Triforce piece goes on each enemy's model.

use crate::known::{ActorName, Name, actor, field, texture};

/// An enemy's model, and the piece over it.
pub(super) struct Look {
    /// Its project and its fmdb, which every enemy's model shares a name
    /// for.
    pub(super) model: &'static Name,
    /// The materials whose first shape the piece is added to: solid ones
    /// that draw a plain albedo. More than one where the game shows one or
    /// the other.
    pub(super) materials: &'static [&'static Name],
    /// What the game draws in place of the material's albedo on the model's
    /// other kinds.
    pub(super) recolors: &'static [&'static Name],
    /// How far over the model's floor the piece's foot is, in metres. Over
    /// the tallest it stands in a fight, which can be well over its rest.
    pub(super) foot: f32,
    /// How tall the piece is, in metres.
    pub(super) height: f32,
    /// The bone it hangs from: the root, upright whatever the enemy does.
    pub(super) bone: &'static Name,
    pub(super) gold: Gold,
}

/// Where the piece's gold comes from.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Gold {
    /// A square of the material's albedo that no triangle uses.
    Patch,
    /// All of the material's albedo, where that is one texel: a Keese's eyes
    /// turn gold with it.
    Whole,
    /// The material's color. A picture of a ball colors it by the way its
    /// surface faces, whatever its albedo: Dark Link's black. The piece
    /// takes its host's shape whole, and a lit ball of its own.
    Ball,
    /// The enemy itself, turned gold: a bubble has no paint, only a shine
    /// that drifts over all of it, the piece included.
    Shine,
}

const fn over(
    model: &'static Name,
    materials: &'static [&'static Name],
    foot: f32,
    height: f32,
) -> Look {
    Look {
        model,
        materials,
        recolors: &[],
        foot,
        height,
        bone: field::ROOT,
        gold: Gold::Patch,
    }
}

pub(super) const LOOKS: [Look; 52] = [
    // His teeth: he never shows them.
    Look {
        gold: Gold::Ball,
        ..over(field::PLAYER_ADULT_DARK, &[field::MT_TEETH], 1.95, 0.4)
    },
    over(
        actor::ENEMY_MIDDLE_BOSS_BIG_OCTO.name(),
        &[field::MT_FUR],
        5.5,
        1.0,
    ),
    over(
        field::ENEMY_MIDDLE_BOSS_FLARE_DANCER_CORE,
        &[field::MT_BODY],
        1.45,
        0.4,
    ),
    over(
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER.name(),
        &[field::MT_BUSTINN],
        4.3,
        0.6,
    ),
    // His root stays where he burrows. His body's bone takes the piece down.
    Look {
        bone: field::SKL_ROOT,
        ..over(actor::ENEMY_DEAD_HAND.name(), &[field::MT_BODY], 4.05, 0.6)
    },
    over(actor::ENEMY_POE_JOELLE.name(), &[field::MT_BODY], 2.5, 0.35),
    over(actor::ENEMY_POE_BETH.name(), &[field::MT_BODY], 2.15, 0.35),
    over(actor::ENEMY_POE_AMY.name(), &[field::MT_BODY], 2.3, 0.35),
    over(
        actor::ENEMY_MIDDLE_BOSS_POE_MEG.name(),
        &[field::MT_BODY],
        2.5,
        0.35,
    ),
    // The game shows him by one of the two, asleep or awake.
    over(
        actor::ENEMY_AMOS.name(),
        &[field::MT_BODY_ACTIVE, field::MT_BODY_DISGUISED],
        2.45,
        0.4,
    ),
    over(actor::ENEMY_ANUBIS.name(), &[field::MT_BODY], 2.65, 0.4),
    over(actor::ENEMY_BEAMOS.name(), &[field::MT_MECHA], 2.0, 0.4),
    over(actor::ENEMY_DINOLFOS.name(), &[field::MT_ARMOR], 2.6, 0.4),
    over(actor::ENEMY_DODONGO.name(), &[field::MT_BODY], 1.7, 0.4),
    // His root has no matrix and none to spare. He never bends.
    Look {
        bone: field::SPINE_1,
        ..over(actor::ENEMY_FREEZARD.name(), &[field::MT_ORAL], 2.0, 0.4)
    },
    over(actor::ENEMY_GIBDO.name(), &[field::MT_BODY], 2.4, 0.35),
    over(
        actor::ENEMY_IRON_KNUCKLE_SILVER.name(),
        &[field::MT_INNER],
        3.1,
        0.45,
    ),
    over(actor::ENEMY_LIKE_LIKE.name(), &[field::MT_BODY], 3.0, 0.4),
    over(actor::ENEMY_LIZALFOS.name(), &[field::MT_ARMOR], 2.6, 0.4),
    over(actor::ENEMY_MOBLIN.name(), &[field::MT_ARMOR], 4.05, 0.5),
    over(
        actor::ENEMY_MOBLIN_CLUB.name(),
        &[field::MT_CLOTH],
        5.4,
        0.6,
    ),
    over(actor::ENEMY_PEAHAT.name(), &[field::MT_BRADE], 4.95, 0.6),
    over(
        actor::ENEMY_PEAHAT_LARVA.name(),
        &[field::MT_BODY],
        1.1,
        0.25,
    ),
    over(actor::ENEMY_RE_DEAD.name(), &[field::MT_BODY], 2.35, 0.35),
    over(actor::ENEMY_STALFOS.name(), &[field::MT_BODY], 3.0, 0.4),
    over(
        actor::ENEMY_TORCH_SLUG.name(),
        &[field::MT_BODY],
        0.85,
        0.25,
    ),
    Look {
        recolors: &[texture::MT_BODY_ENEMY_FLOORMASTER_001_ALB],
        ..over(
            actor::ENEMY_FLOORMASTER.name(),
            &[field::MT_BODY],
            1.75,
            0.35,
        )
    },
    Look {
        recolors: &[texture::MT_EYE_ENEMY_WOLFOS_WHITE_ALB],
        ..over(actor::ENEMY_WOLFOS.name(), &[field::MT_EYE], 2.45, 0.35)
    },
    // It dives through the floor and takes the piece down, as do the Leever
    // and the Stinger.
    Look {
        bone: field::SKL_ROOT,
        ..over(
            actor::ENEMY_BABY_DODONGO.name(),
            &[field::MT_BODY],
            0.95,
            0.25,
        )
    },
    Look {
        bone: field::SKL_ROOT,
        ..over(actor::ENEMY_LEEVER.name(), &[field::MT_BODY], 1.5, 0.3)
    },
    Look {
        bone: field::SKL_ROOT,
        ..over(actor::ENEMY_STINGER.name(), &[field::MT_TEETH], 0.65, 0.25)
    },
    over(actor::ENEMY_BARI.name(), &[field::MT_HAND], 1.95, 0.35),
    over(actor::ENEMY_BIRI.name(), &[field::MT_BODY], 0.45, 0.25),
    over(field::ENEMY_BUBBLE, &[field::MT_CLOTH], 1.1, 0.3),
    over(field::ENEMY_BUBBLE_BIG, &[field::MT_CLOTH], 2.3, 0.5),
    Look {
        recolors: &[texture::MT_BODY_ENEMY_DEKUBABA_WITHERED_ALB],
        ..over(actor::ENEMY_DEKUBABA.name(), &[field::MT_BODY_A], 3.25, 0.4)
    },
    over(actor::ENEMY_GUAY.name(), &[field::MT_BEAKED], 0.5, 0.25),
    Look {
        gold: Gold::Whole,
        ..over(actor::ENEMY_KEESE.name(), &[field::MT_EYE], 0.65, 0.25)
    },
    over(actor::ENEMY_OCTOROK.name(), &[field::MT_SHELL], 1.35, 0.3),
    over(actor::ENEMY_POE.name(), &[field::MT_BODY], 2.1, 0.35),
    over(actor::ENEMY_POE_BIG.name(), &[field::MT_BODY], 4.6, 0.6),
    over(actor::ENEMY_POE_HYRULE.name(), &[field::MT_BODY], 2.1, 0.35),
    over(
        actor::ENEMY_SCRUB_MAD.name(),
        &[field::MT_REDLEAF],
        1.65,
        0.3,
    ),
    Look {
        gold: Gold::Shine,
        ..over(
            actor::ENEMY_SHABOM.name(),
            &[field::MT_STRUCTURAL_COLOR],
            0.5,
            0.25,
        )
    },
    over(
        actor::ENEMY_SHELL_BLADE.name(),
        &[field::MT_BODY],
        2.05,
        0.35,
    ),
    over(actor::ENEMY_SKULLTULA.name(), &[field::MT_LEG], 1.35, 0.35),
    over(
        actor::ENEMY_SKULLWALLTULA.name(),
        &[field::MT_BODY],
        0.6,
        0.25,
    ),
    over(actor::ENEMY_SPIKE.name(), &[field::MT_CORE], 1.15, 0.3),
    over(
        actor::ENEMY_TAILPASARAN.name(),
        &[field::MT_BODY],
        0.6,
        0.25,
    ),
    over(
        actor::ENEMY_TEKTITE_BLUE.name(),
        &[field::MT_BODY],
        1.0,
        0.3,
    ),
    over(actor::ENEMY_TEKTITE_RED.name(), &[field::MT_BODY], 1.0, 0.3),
    // It hangs from the ceiling to the floor, so the piece goes round it over
    // Link's head, its corners out to either side.
    Look {
        bone: field::SPINE_23,
        recolors: &[
            texture::MT_VEIN_ENEMY_TENTACLE_RED_ALB_1,
            texture::MT_VEIN_ENEMY_TENTACLE_RED_ALB_2,
        ],
        ..over(
            actor::ENEMY_TENTACLE_RED.name(),
            &[field::MT_VEIN],
            -20.5,
            2.6,
        )
    },
];

/// Each enemy another actor hides until Link knocks it off, and that actor,
/// which the enemy's holder param spawns: a Flare Dancer's body of fire.
pub(super) const WORN: [(&ActorName, &ActorName); 1] = [(
    actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER,
    actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER_FIRE_BODY,
)];

/// Enemies who carry a lantern, which drops a spirit of its own as they're
/// beaten. A marked one's drops nothing, as the Big Poe's does.
pub(super) const LIT: [&ActorName; 2] = [actor::ENEMY_POE, actor::ENEMY_POE_HYRULE];
pub(super) const LANTERN: &ActorName = actor::WEAPON_POE_CANTERA;

/// Each word a marked copy of an enemy's name takes in place of the one
/// there, as long, as a model's rename needs.
pub(super) const WORDS: [(&str, &str); 4] = [
    ("Enemy_", "EnemZ_"),
    ("Player_", "PlayeZ_"),
    ("Weapon_", "WeapoZ_"),
    // Dark Link's teeth draw everyone's.
    ("CmnTex_", "CmnTeZ_"),
];

/// The sampler of a [`Gold::Ball`] material's picture of a ball, and of a
/// [`Gold::Shine`] one's shine.
pub(super) const BALL: &str = "_ec0";

/// What a map of the material holds where the piece is drawn, by the end of
/// its name.
pub(super) const MAPS: [(&str, [u8; 4]); 9] = [
    ("_AO", [255; 4]),
    ("_Nrm", [128; 4]),
    ("_Rgh", [70, 70, 70, 255]),
    ("_Mtl", [0, 0, 0, 255]),
    ("_Emm", [0, 0, 0, 255]),
    ("_Emc", [0, 0, 0, 255]),
    ("_Fzn", [0, 0, 0, 255]),
    // No light comes through it.
    ("_Trs", [0, 0, 0, 255]),
    ("_Thc", [255; 4]),
];

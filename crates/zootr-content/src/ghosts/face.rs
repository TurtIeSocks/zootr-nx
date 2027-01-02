//! Each soul's look: its owner's face, small ([`crate::small`]).

use std::f32::consts::FRAC_PI_2;

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};

use crate::dog_coat;
use crate::known::{ActorName, Name, actor, field};
use crate::living::{SOULS, Soul};
use crate::shown::Shown;
use crate::small::{Face, Small, small};

/// The bones a face goes without, with all under them: hair or a tail so
/// long that the face would be tiny, the halo Dampé's ghost wears, and a
/// scrub's arms, which hang on its head. A Flare Dancer's go with her skirt.
const LOOSE: [(&ActorName, &[&Name]); 11] = [
    (actor::NPC_HYLIA_SHEIK_ADULT, &[field::PH_HAIR_BACK_1]),
    (actor::NPC_GERUDO_NABOORU_ADULT, &[field::PH_PONYTAIL_ROOT]),
    (
        actor::NPC_HYLIA_MALON_CHILD,
        &[
            field::PH_HAIR_BACK_3,
            field::PH_HAIR_BACK_3_L,
            field::PH_HAIR_BACK_3_R,
        ],
    ),
    (
        actor::DEMO_NPC_GREAT_FAIRY_001,
        &[field::BRAID_1_L, field::BRAID_1_R, field::BRAID_1_CENTER],
    ),
    (actor::NPC_ZORA_001, &[field::PH_HEAD_FIN_2]),
    (actor::NPC_ZORA_002, &[field::PH_HEAD_FIN_2]),
    (actor::NPC_ZORA_011_SHOP_CHILD, &[field::PH_HEAD_FIN_2]),
    (actor::NPC_HYLIA_DAMPE_001, &[field::PH_RING]),
    (actor::NPC_HYLIA_044_ADULT, &[field::PH_HAIR_BACK]),
    (
        actor::ENEMY_SCRUB_BUSINESS,
        &[field::CLAVICLE_L, field::CLAVICLE_R],
    ),
    (
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER_FIRE_BODY,
        &[
            field::CLAVICLE_L,
            field::CLAVICLE_R,
            field::PH_SKIRT,
            field::HAIR_1,
        ],
    ),
];

/// Whose face isn't on the head: a Flare Dancer's is on her chest, and her
/// head is a flame. A Beamos's turns on its neck.
const ELSEWHERE: [(&ActorName, &Name); 2] = [
    (
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER_FIRE_BODY,
        field::SPINE_2,
    ),
    (actor::ENEMY_BEAMOS, field::FACE_ROOT),
];

/// Who has no head to cut, or is all head, and shows whole.
const HEADLESS: [&ActorName; 16] = [
    actor::ENEMY_FREEZARD,
    actor::ENEMY_AMOS,
    actor::ENEMY_WALLMASTER,
    actor::ENEMY_FLOORMASTER,
    actor::ENEMY_TEKTITE_RED,
    actor::ENEMY_LEEVER,
    actor::ENEMY_OCTOROK,
    actor::ENEMY_STINGER,
    actor::ENEMY_SHABOM,
    actor::ENEMY_BUBBLE_BLUE,
    actor::ENEMY_BIRI,
    actor::ENEMY_BARI,
    actor::ENEMY_SPIKE,
    actor::ENEMY_SHELL_BLADE,
    actor::ENEMY_TENTACLE_RED,
    actor::ENEMY_GOHMA_EGG,
];

/// A frog's model rests upright, its nose to the sky: a quarter turn puts
/// its eyes on top.
const TURNED: [(&ActorName, [f32; 4]); 1] = [(actor::ANIMAL_FROG_BLUE, [FRAC_PI_2, 0.0, 0.0, 0.0])];

/// What the owner of `soul` shows where they stand.
fn shown(romfs: &Romfs, soul: &Soul) -> Result<Shown> {
    Shown::of(&ActorPack::load(romfs, soul.shown)?)
}

/// Which of the souls `soul` is, counting from 1.
pub(super) fn number(soul: &Soul) -> usize {
    1 + SOULS.iter().take_while(|s| s.actor != soul.actor).count()
}

/// Its owner's face, made from the dump, under its model's own name.
pub(super) fn face(romfs: &Romfs, soul: &Soul) -> Result<Small> {
    let shown = shown(romfs, soul)?;
    let loose = LOOSE.iter().find(|(who, _)| *who == soul.shown);
    let name = shown.project.clone();
    let turned = TURNED.iter().find(|(who, _)| *who == soul.shown);
    let elsewhere = ELSEWHERE.iter().find(|(who, _)| *who == soul.shown);
    let face = Face {
        on: elsewhere.map_or(field::HEAD, |e| e.1),
        loose: loose.map_or(&[], |l| l.1),
    };
    let face = (!HEADLESS.contains(&soul.shown)).then_some(face);
    let mut face = small(romfs, &shown, name, face, turned.map(|t| t.1))?;
    if soul.shown == actor::ANIMAL_DOG_BROWN {
        face.data = dog_coat::brown(&face.data)?;
    }
    Ok(face)
}

#[cfg(test)]
mod tests {
    use ounce_formats::{shape_names, triangles};

    use super::*;
    use crate::game::dev_dump;
    use crate::known::ours::name;
    use crate::living::soul_of;
    use crate::small::tests::assert_stands;

    /// The Great Fairy's braids are most of her: without them her face
    /// stands at a pickup's size, and the file is a fraction of hers. Every
    /// face is asked of a whole seed (the suite's `looks`).
    #[test]
    fn a_face_is_a_small_part_of_its_person() {
        let Some(romfs) = dev_dump() else { return };
        let fairy = soul_of(name::SOUL_GREAT_FAIRIES).unwrap();
        let face = face(&romfs, fairy).unwrap();
        assert_stands(&face.data);
        assert!(face.data.len() * 5 < romfs.read(&face.like).unwrap().len());
        let faces = |data: &[u8]| -> usize {
            let shapes = shape_names(data);
            shapes
                .iter()
                .map(|s| triangles(data, s).unwrap().len())
                .sum()
        };
        assert!(faces(&face.data) > 1_000);
    }

    /// A Flare Dancer's face isn't on her head, which is a flame.
    #[test]
    fn a_flare_dancers_face_is_cut_from_her_chest() {
        let Some(romfs) = dev_dump() else { return };
        let dancer = soul_of(name::SOUL_FLARE_DANCER).unwrap();
        assert_stands(&face(&romfs, dancer).unwrap().data);
    }
}

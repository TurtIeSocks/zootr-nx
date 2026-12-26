//! Each soul's look: its person's face, small ([`crate::small`]).

use std::f32::consts::FRAC_PI_2;

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};

use crate::known::{ActorName, Name, actor, field};
use crate::npcs::{NPCS, Npc};
use crate::shown::Shown;
use crate::small::{Small, small};

/// The bones a face goes without, with all under them: hair or a tail so
/// long that the face would be tiny, the halo Dampé's ghost wears, and a
/// scrub's arms, which hang on its head.
const LOOSE: [(&ActorName, &[&Name]); 10] = [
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
];

/// A frog's model rests upright, its nose to the sky: a quarter turn puts
/// its eyes on top.
const TURNED: [(&ActorName, [f32; 4]); 1] = [(actor::ANIMAL_FROG_BLUE, [FRAC_PI_2, 0.0, 0.0, 0.0])];

/// What `npc` shows where they stand.
fn shown(romfs: &Romfs, npc: &Npc) -> Result<Shown> {
    Shown::of(&ActorPack::load(romfs, npc.shown)?)
}

/// Which of the people `npc` is, counting from 1.
pub(super) fn number(npc: &Npc) -> usize {
    1 + NPCS.iter().take_while(|n| n.actor != npc.actor).count()
}

/// `npc`'s face, made from the dump, under its model's own name.
pub(super) fn face(romfs: &Romfs, npc: &Npc) -> Result<Small> {
    let shown = shown(romfs, npc)?;
    let loose = LOOSE.iter().find(|(who, _)| *who == npc.shown);
    let name = shown.project.clone();
    let turned = TURNED.iter().find(|(who, _)| *who == npc.shown);
    let loose: &[&Name] = loose.map_or(&[], |l| l.1);
    small(romfs, &shown, name, Some(loose), turned.map(|t| t.1))
}

#[cfg(test)]
mod tests {
    use ounce_formats::{shape_names, triangles};

    use super::*;
    use crate::game::dev_dump;
    use crate::known::ours::name;
    use crate::npcs::woken_by;
    use crate::small::tests::assert_stands;

    /// The Great Fairy's braids are most of her: without them her face
    /// stands at a pickup's size, and the file is a fraction of hers. Every
    /// face is asked of a whole seed (the suite's `looks`).
    #[test]
    fn a_face_is_a_small_part_of_its_person() {
        let Some(romfs) = dev_dump() else { return };
        let fairy = woken_by(name::SOUL_GREAT_FAIRIES).unwrap();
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
}

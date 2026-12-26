//! Each soul's look: its person's face, small ([`crate::small`]).

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};

use crate::known::{ActorName, Name, actor, field};
use crate::npcs::{NPCS, Npc};
use crate::shown::Shown;
use crate::small::{Small, small};

/// What each face's name starts with: ours, as `_Rando_` says, so nothing
/// looks for it in the dump. A name is as long as the model's it copies,
/// and the shortest leaves three letters for the number.
const FACE: &str = "Npc_Rando_";

/// The bones a face goes without, with all under them: hair so long that
/// the face would be tiny.
const LOOSE: [(&ActorName, &[&Name]); 4] = [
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
];

/// What `npc` shows where they stand.
fn shown(romfs: &Romfs, npc: &Npc) -> Result<Shown> {
    Shown::of(&ActorPack::load(romfs, npc.shown)?)
}

/// `npc`'s face's name, where their model's is `len` long.
fn named(npc: &Npc, len: usize) -> String {
    let n = 1 + NPCS.iter().take_while(|n| n.actor != npc.actor).count();
    format!("{FACE}{n:0width$}", width = len.saturating_sub(FACE.len()))
}

/// `npc`'s face's name.
pub(super) fn name(romfs: &Romfs, npc: &Npc) -> Result<String> {
    Ok(named(npc, shown(romfs, npc)?.project.len()))
}

/// `npc`'s face, made from the dump.
pub(super) fn face(romfs: &Romfs, npc: &Npc) -> Result<Small> {
    let shown = shown(romfs, npc)?;
    let loose = LOOSE.iter().find(|(who, _)| *who == npc.shown);
    let name = named(npc, shown.project.len());
    small(romfs, &shown, name, Some(loose.map_or(&[], |l| l.1)))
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
        assert_eq!(face.name, super::name(&romfs, fairy).unwrap());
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

    #[test]
    fn every_face_has_a_name_of_its_own_however_short() {
        let names = NPCS.iter().map(|n| named(n, FACE.len() + 3));
        let names: std::collections::BTreeSet<_> = names.collect();
        assert!(names.len() == NPCS.len() && names.iter().all(|n| n.len() == FACE.len() + 3));
    }
}

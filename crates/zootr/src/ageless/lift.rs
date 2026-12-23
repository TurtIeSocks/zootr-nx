//! A child lifts with the gauntlets. Link lifts by the lower of two
//! grades: the one his strength items raise, and his own pack's cap. An
//! adult's cap is the highest, a child's the Goron Bracelet's, so the
//! gauntlets add nothing for him. Raising his cap is the whole gate: the
//! rocks he lifts and the blocks he pushes both ask the lower grade.

use anyhow::{Context, Result};
use ounce_formats::{Byml, murmur3};
use ounce_romfs::{ActorPack, ModBuilder, pack_file};

use crate::actors::component_edited;
use crate::known::{actor, field};

/// A lift grade a child's cap rises to, lowest first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Grade {
    /// The Silver Gauntlets'.
    Middle,
    /// The Golden Gauntlets'.
    High,
}

impl Grade {
    /// The game's value for it: its name's hash.
    fn value(self) -> Byml {
        Byml::U32(murmur3(match self {
            Self::Middle => "Middle",
            Self::High => "High",
        }))
    }
}

/// Raise child Link's cap to `grade`, in the file his pack names.
pub fn write(builder: &mut ModBuilder, grade: Grade) -> Result<()> {
    let file = pack_file(actor::PLAYER_CHILD);
    let pack = ActorPack::from_bytes(actor::PLAYER_CHILD, builder.read(&file)?)?;
    let param = (pack.actor_param()?)
        .with_context(|| format!("{} has no {}", pack.name, field::ACTOR_PARAM))?;
    let (path, old, new) = component_edited(&pack, &param, field::PLAYER_LIFTER_REF, |_, own| {
        own.insert(field::LIFT_GRADE.get().into(), grade.value());
        Ok(())
    })?;
    builder.resize(&path, old.len(), new.len())?;
    let mut writer = pack.writer();
    writer.add_file(path, new);
    builder.write(&file, &writer.to_binary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::resolved;
    use crate::game::dev_dump;
    use crate::known::Name;

    /// `link`'s cap as `pack` has it, and the rest of the file.
    fn cap(pack: &ActorPack) -> (Byml, ounce_formats::BymlMap) {
        let path = crate::actors::path_of(pack, field::PLAYER_LIFTER_REF.get()).unwrap();
        let mut lifter = resolved(pack, &path).unwrap();
        let cap = lifter.remove(field::LIFT_GRADE.get()).unwrap();
        (cap, lifter)
    }

    #[test]
    fn the_childs_cap_rises_to_the_gauntlets_and_the_golden_is_the_adults() {
        let Some(romfs) = dev_dump() else { return };
        let shipped = |link: &'static Name| cap(&ActorPack::load(&romfs, link).unwrap());
        let (low, rest) = shipped(actor::PLAYER_CHILD);
        assert_eq!(low, Byml::U32(murmur3(b"Low")), "the Goron Bracelet's");
        assert_eq!(Grade::High.value(), shipped(actor::PLAYER_ADULT).0);
        for grade in [Grade::Middle, Grade::High] {
            let dir = scratch::dir(&format!("zootr-ageless-lift-{grade:?}"));
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            write(&mut builder, grade).unwrap();
            let file = pack_file(actor::PLAYER_CHILD);
            let bytes = builder.read(&file).unwrap();
            let child = ActorPack::from_bytes(actor::PLAYER_CHILD, bytes).unwrap();
            assert_eq!(cap(&child), (grade.value(), rest.clone()));
        }
    }
}

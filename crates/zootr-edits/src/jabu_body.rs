//! Jabu-Jabu's collision under the Adult Jabu-Jabu setting. A body that
//! never moves collides only out of its map's baked tiles
//! (`Phive/StaticCompoundBody`), and the adult fountain's hold no Jabu, so
//! adult Link walked through his copy (#1510). A body that can move is made
//! with its actor, wherever that is placed. His upper jaw is one already:
//! with the setting on, the rest of him moves as it does.

use anyhow::{Result, ensure};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ActorPack, ModBuilder, pack_file};

use crate::actors::{self, resolved};
use crate::known::actor;
use crate::settings::AdultJabu;

/// Where a pack keeps its bodies' params.
const BODIES: &str = "Phive/RigidBodyEntityParam/";
/// How a body moves. One without it never does.
const MOTION: &str = "MotionType";

/// Moves each of Jabu's still bodies as his jaw moves, when the setting is
/// on.
pub fn write(builder: &mut ModBuilder, mode: AdultJabu) -> Result<()> {
    if mode == AdultJabu::Off {
        return Ok(());
    }
    let (pack, still, motions) = bodies(builder)?;
    ensure!(!still.is_empty(), "none of Jabu's bodies stands still");
    let [motion] = <[Byml; 1]>::try_from(motions)
        .map_err(|m| anyhow::anyhow!("{} of Jabu's bodies move, not his jaw alone", m.len()))?;
    let moving = |path: String| {
        let old = actors::raw(&pack, &path)?;
        let mut doc = BymlDoc::parse(&old)?;
        (doc.root.as_mut_map()?).insert(MOTION.into(), motion.clone());
        Ok((path, old, doc.to_binary()))
    };
    let edits = still.into_iter().map(moving).collect::<Result<Vec<_>>>()?;
    actors::rewrite(builder, &pack, edits)
}

/// Jabu's pack as the mod has him so far, his bodies that stand still, by
/// path, and how each of the others moves.
fn bodies(builder: &ModBuilder) -> Result<(ActorPack, Vec<String>, Vec<Byml>)> {
    let name = actor::NPC_JABU_JABU.get();
    let pack = ActorPack::from_bytes(name, builder.read(&pack_file(name))?)?;
    let (mut still, mut motions) = (Vec::new(), Vec::new());
    for path in pack.files().into_iter().filter(|f| f.starts_with(BODIES)) {
        match resolved(&pack, &path)?.get(MOTION) {
            Some(motion) => motions.push(motion.clone()),
            None => still.push(path),
        }
    }
    Ok((pack, still, motions))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jabu_collides_wherever_he_floats() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-jabu-body");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&mut builder, AdultJabu::Off).unwrap();
        assert!(builder.written().is_empty());
        let (_, still, _) = bodies(&builder).unwrap();
        write(&mut builder, AdultJabu::Always).unwrap();
        let (_, left, motions) = bodies(&builder).unwrap();
        assert!(left.is_empty(), "{left:?} still stand still");
        assert_eq!(motions.len(), still.len() + 1);
    }
}

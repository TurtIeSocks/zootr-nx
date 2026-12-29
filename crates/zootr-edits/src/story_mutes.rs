//! The areas' music, on whatever the story is up to.
//!
//! The game keeps a table of stretches of the story, each from one flag to
//! another, that an area's music is off for (`zootr probe music`). They're
//! short when the story plays in order. A seed plays it in any order, and a
//! skipped cutscene's flag is set from the start, so a stretch could begin
//! with the game and never end: Hyrule Field was silent until the moat's
//! gifts. With no stretch in the table nothing turns a track off.

use anyhow::{Context, Result, ensure};
use ounce_formats::BymlDoc;
use ounce_romfs::{ModBuilder, Romfs};

use crate::boot_pack;
use crate::known::{Name, field};
use crate::settings::NewGame;

/// The table's key in the general music settings.
pub const STRETCHES: &Name = field::SEQUENCE_RANGE_DISABLE_BGM;

/// Whether `new_game` plays the story out of order or skips its scenes.
pub fn lifted(new_game: &NewGame) -> bool {
    new_game.randomized || !new_game.skips.is_empty()
}

/// Write the general music settings with no stretch.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    boot_pack::edit(romfs, builder, STRETCHES, |_, _, old| without(old))
}

fn without(settings: &[u8]) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(settings)?;
    let stretches = (doc.root.as_mut_map()?)
        .get_mut(STRETCHES.get())
        .context("no stretches in the music settings")?
        .as_mut_array()?;
    ensure!(!stretches.is_empty(), "the game mutes no area");
    stretches.clear();
    Ok(doc.to_binary())
}

#[cfg(test)]
mod tests {
    use ounce_formats::Byml;
    use roead::sarc::Sarc;

    use super::*;
    use crate::game::{dev_dump, read_built};
    use crate::known;
    use crate::settings::{Setting, Settings};
    use crate::start_card;

    #[test]
    fn a_seed_that_skips_or_shuffles_lifts_them() {
        let read = |on: &[Setting]| {
            let mut settings = Settings::default();
            for id in on {
                settings.set(*id, true);
            }
            lifted(&NewGame::from_settings(&settings).unwrap())
        };
        assert!(!read(&[]));
        assert!(read(&[Setting::SkipCutscenes]));
        assert!(read(&[Setting::Pots]));
    }

    #[test]
    fn only_the_stretches_go() {
        let Some(romfs) = dev_dump() else { return };
        let rel = &romfs.files(known::BOOTUP).unwrap()[0];
        let settings = |pack: Vec<u8>| {
            let (_, table) = boot_pack::table(&Sarc::new(pack).unwrap(), STRETCHES).unwrap();
            let mut root = BymlDoc::parse(&table).unwrap().root;
            let stretches = root.as_mut_map().unwrap().remove(STRETCHES.get());
            (stretches.unwrap().as_array().unwrap().len(), root)
        };
        let dir = scratch::dir("story-mutes");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder).unwrap();
        // The guides' table shares the pack: neither edit undoes the other.
        start_card::write(&romfs, &mut builder, &NewGame::default()).unwrap();
        builder.finish().unwrap();
        let (before, old): (usize, Byml) = settings(romfs.read(rel).unwrap());
        let (after, new) = settings(read_built(&romfs, &dir, rel));
        assert!(before > 0);
        assert_eq!(after, 0);
        assert_eq!(old, new);
    }
}

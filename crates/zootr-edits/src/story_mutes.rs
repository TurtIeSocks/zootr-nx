//! The areas' music, on whatever the story is up to.
//!
//! The game keeps a table of stretches of the story, each from one flag to
//! another, that change an area's music (`zootr probe music`). Most turn it
//! off, and they're short when the story plays in order. A seed plays it in
//! any order, and a skipped cutscene's flag is set from the start, so a
//! stretch could begin with the game and never end: Hyrule Field was silent
//! until the moat's gifts. Those go. The rest put other music on, so they stay.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Fields};
use ounce_romfs::{ModBuilder, Romfs};

use crate::boot_pack;
use crate::known::{Name, field};
use crate::settings::NewGame;

/// The table's key in the general music settings.
pub const STRETCHES: &Name = field::SEQUENCE_RANGE_DISABLE_BGM;

/// The hash each stretch names what it switches by. The dump has no name for
/// these three: which Lost Woods track plays, the ranch's once Epona's race is
/// won, and the temple's carrying on past the Forest Temple's boss door.
const LOST_WOODS: u32 = 0x4a64c01a;
const RACE_WON: u32 = 0xff736282;
const FOREST_BOSS_DOOR: u32 = 0x672d59a4;
const KEPT: [u32; 3] = [LOST_WOODS, RACE_WON, FOREST_BOSS_DOOR];

/// Whether `new_game` plays the story out of order or skips its scenes.
pub fn lifted(new_game: &NewGame) -> bool {
    new_game.randomized || !new_game.skips.is_empty()
}

/// What a stretch switches, by hash.
pub fn switches(stretch: &Byml) -> Option<u32> {
    match stretch.look("PropertyNameHash")? {
        Byml::U32(n) => Some(*n),
        Byml::I32(n) => Some(*n as u32),
        _ => None,
    }
}

fn kept(stretch: &Byml) -> bool {
    switches(stretch).is_some_and(|hash| KEPT.contains(&hash))
}

/// Write the general music settings with only the stretches in [`KEPT`].
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    boot_pack::edit(romfs, builder, STRETCHES, |_, _, old| without(old))
}

fn without(settings: &[u8]) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(settings)?;
    let stretches = (doc.root.as_mut_map()?)
        .get_mut(STRETCHES.get())
        .context("no stretches in the music settings")?
        .as_mut_array()?;
    let all = stretches.len();
    stretches.retain(kept);
    ensure!(stretches.len() == KEPT.len(), "a stretch to keep is gone");
    ensure!(all > KEPT.len(), "the game mutes no area");
    Ok(doc.to_binary())
}

#[cfg(test)]
mod tests {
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
    fn only_the_mutes_go() {
        let Some(romfs) = dev_dump() else { return };
        let rel = &romfs.files(known::BOOTUP).unwrap()[0];
        let settings = |pack: Vec<u8>| {
            let (_, table) = boot_pack::table(&Sarc::new(pack).unwrap(), STRETCHES).unwrap();
            let mut root = BymlDoc::parse(&table).unwrap().root;
            let stretches = root.as_mut_map().unwrap().remove(STRETCHES.get());
            (stretches.unwrap().as_array().unwrap().to_vec(), root)
        };
        let dir = scratch::dir("story-mutes");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder).unwrap();
        // The guides' table shares the pack: neither edit undoes the other.
        start_card::write(&romfs, &mut builder, &NewGame::default()).unwrap();
        builder.finish().unwrap();
        let (before, old): (Vec<Byml>, Byml) = settings(romfs.read(rel).unwrap());
        let (after, new) = settings(read_built(&romfs, &dir, rel));
        assert!(before.len() > KEPT.len());
        assert_eq!(after, before.into_iter().filter(kept).collect::<Vec<_>>());
        assert_eq!(after.len(), KEPT.len());
        assert_eq!(old, new);
    }
}

//! The memory the game keeps its flags in: a fixed size for each part of
//! the game, from a table it reads as it starts. A seed's flag list outgrows
//! the flags' share once hundreds of checks hold ammo, each with its
//! stand-ins, and the game crashes on the way to the title.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ModBuilder, Romfs};

/// The folder of the game's table of heap sizes.
pub const DIR: &str = "System/HeapSize";
/// The table, by the stem of its file (named for its platform).
const TABLE: &str = "System/HeapSize/Product.";
/// The flags' heap in a seed, in KB: four times the game's own 4096.
const KB: i32 = 4 * 4096;

/// Give the flags [`KB`].
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let table = &table(romfs)?;
    let mut doc = BymlDoc::parse(&builder.read(table)?).context("the heap sizes")?;
    *size(&mut doc.root)? = Byml::I32(KB);
    builder.write(table, &doc.to_binary())
}

/// The table's path under the romfs.
fn table(romfs: &Romfs) -> Result<String> {
    let found = crate::known::starting(romfs, TABLE)?.into_iter().next();
    let file = found.with_context(|| format!("no {TABLE}* in the dump"))?;
    let name = file.file_name().and_then(|f| f.to_str());
    Ok(format!(
        "{DIR}/{}",
        name.context("a heap table with no name")?
    ))
}

/// The size of the flags' heap in the table `root`.
fn size(root: &mut Byml) -> Result<&mut Byml> {
    let heaps = root.as_mut_map()?.get_mut("Heaps").context("no Heaps")?;
    let flags = heaps.as_mut_map()?.get_mut("GameData");
    let flags = flags.context("no heap for the flags")?.as_mut_map()?;
    flags.get_mut("Size").context("the flags' heap has no size")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_gives_the_flags_four_times_the_games_memory() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let file = &table(&romfs).unwrap();
        let mut game = BymlDoc::parse(&romfs.read(file).unwrap()).unwrap();
        assert_eq!(size(&mut game.root).unwrap(), &Byml::I32(KB / 4));
        let dir = scratch::dir("flag-heap");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder).unwrap();
        let mut seed = BymlDoc::parse(&builder.read(file).unwrap()).unwrap();
        assert_eq!(size(&mut seed.root).unwrap(), &Byml::I32(KB));
        // The game reads it before its dictionaries, so it takes none.
        builder.finish().unwrap();
        let written = std::fs::read(dir.join("romfs").join(file)).unwrap();
        assert_eq!(ounce_formats::frame_dict_id(&written), 0);
        // Nothing else moves.
        *size(&mut seed.root).unwrap() = Byml::I32(KB / 4);
        assert_eq!(seed.root, game.root);
    }
}

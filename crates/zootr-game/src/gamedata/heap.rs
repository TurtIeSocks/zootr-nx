//! The memory the game gives each of its parts: a fixed size for each, from
//! a table it reads as it starts. A seed outgrows two of them:
//!
//! - The flags', once hundreds of checks hold ammo, each with its stand-ins:
//!   the game crashes on the way to the title.
//! - The breakables', once a map's pots are shuffled, each with its twin: the
//!   game crashes as it loads the child's Market (#1872). The heap inside it
//!   has its size in the game's code, which the hook's patch raises to
//!   [`BREAKABLES_MB`].

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ModBuilder, Romfs};

/// The table, by the stem of its file (named for its platform).
const TABLE: &str = "System/HeapSize/Product.";
/// The breakables' own heap in a seed, in MB: four times the game's 9. The
/// child's Market takes 3.3 as the game has it and 9.3 with its pots
/// shuffled.
pub const BREAKABLES_MB: u32 = 4 * 9;
/// Each part a seed grows: its name in the table, the game's size and the
/// seed's, in KB. The breakables' part is their heap and 1 MB beside it.
const GROWN: [(&str, i32, i32); 2] = [
    ("GameData", 4096, 4 * 4096),
    ("Destruction", 10 * 1024, (BREAKABLES_MB as i32 + 1) * 1024),
];

/// Give each heap we need bigger its size.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let table = &table(romfs)?;
    let mut doc = BymlDoc::parse(&builder.read(table)?).context("the heap sizes")?;
    for (part, _, kb) in GROWN {
        *size(&mut doc.root, part)? = Byml::I32(kb);
    }
    builder.write(table, &doc.to_binary())
}

/// The table's path under the romfs.
fn table(romfs: &Romfs) -> Result<String> {
    let found = romfs.files(TABLE)?.into_iter().next();
    found.with_context(|| format!("no {TABLE}* in the dump"))
}

/// The size of `part`'s heap in the table `root`.
fn size<'a>(root: &'a mut Byml, part: &str) -> Result<&'a mut Byml> {
    let heaps = root.as_mut_map()?.get_mut("Heaps").context("no Heaps")?;
    let heap = heaps.as_mut_map()?.get_mut(part);
    let heap = heap.with_context(|| format!("no heap for {part}"))?;
    let size = heap.as_mut_map()?.get_mut("Size");
    size.with_context(|| format!("{part}'s heap has no size"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_gives_the_flags_and_breakables_more_memory() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let file = &table(&romfs).unwrap();
        let mut game = BymlDoc::parse(&romfs.read(file).unwrap()).unwrap();
        for (part, kb, _) in GROWN {
            assert_eq!(size(&mut game.root, part).unwrap(), &Byml::I32(kb));
        }
        let dir = scratch::dir("flag-heap");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder).unwrap();
        let mut seed = BymlDoc::parse(&builder.read(file).unwrap()).unwrap();
        for (part, _, kb) in GROWN {
            assert_eq!(size(&mut seed.root, part).unwrap(), &Byml::I32(kb));
        }
        // The game reads it before its dictionaries, so it takes none.
        builder.finish().unwrap();
        let written = std::fs::read(dir.join("romfs").join(file)).unwrap();
        assert_eq!(ounce_formats::frame_dict_id(&written), 0);
        // Nothing else moves.
        for (part, kb, _) in GROWN {
            *size(&mut seed.root, part).unwrap() = Byml::I32(kb);
        }
        assert_eq!(seed.root, game.root);
    }
}

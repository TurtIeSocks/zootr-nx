//! Clearing a map of its zones in the checkout (draw the logic spec, part
//! 5): its rooms' files and its dungeon's small-key counts, saved
//! together or not at all.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::draw::{self, Files, Undo};

use crate::key_counts::recount;

/// Clears the map `node` in the logic folder `dir`. Returns what puts the
/// files back.
pub fn clear(romfs: &Romfs, dir: &Path, node: &str) -> Result<Undo> {
    let (before, book) = draw::load(dir)?;
    let after = cleared(romfs, &before, &book, node)?;
    draw::save(dir, &before, &after)?;
    Ok(Undo { before, after })
}

/// `files`, which `book` was read from, with the map `node` cleared and
/// its keys counted again.
pub fn cleared(romfs: &Romfs, files: &Files, book: &Book, node: &str) -> Result<Files> {
    let mut after = draw::clear(files.clone(), book, node)?;
    recount(romfs, book, &mut after, node)?;
    Ok(after)
}

#[cfg(test)]
mod tests {
    use zootr_logic::rules::data;
    use zootr_logic::rules::rooms::write::deku_scratch;

    use super::*;
    use crate::dungeon::Dungeon;

    /// The Deku Tree has no small key to count.
    #[test]
    fn a_map_is_cleared_in_the_folder_and_put_back() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let dir = deku_scratch("clear-map", &[]);
        let before = data::read(&dir).unwrap();
        let undo = clear(&romfs, &dir, Dungeon::DekuTree.name().get()).unwrap();
        assert!(undo.before == before && undo.after != before);
        assert!(data::read(&dir).unwrap() == undo.after);
        undo.put_back(&dir).unwrap();
        assert!(data::read(&dir).unwrap() == before);
    }
}

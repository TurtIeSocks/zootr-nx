//! Clearing maps of their zones in the checkout (draw the logic spec, part
//! 5): their rooms' files and a dungeon's small-key counts, saved together
//! or not at all.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_logic::rules::rooms::draw::{self, Files};
use zootr_logic::rules::{Book, data};

use crate::key_counts::recount;

/// Clears the maps `nodes` in the logic folder `dir`, all or none.
pub fn clear(romfs: &Romfs, dir: &Path, nodes: &[String]) -> Result<()> {
    let (before, mut book) = draw::load(dir)?;
    let mut after = before.clone();
    for (i, node) in nodes.iter().enumerate() {
        // Two maps may share a file, whose lines the first moved.
        if i > 0 {
            book = Book::from_tree(&data::pairs(&after))?;
        }
        after = cleared(romfs, &after, &book, node)?;
    }
    draw::save(dir, &before, &after).map(drop)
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
    use oot_api::Area;
    use zootr_logic::rules::rooms::write::deku_scratch;

    use super::*;
    use crate::dungeon::Dungeon;

    /// The Deku Tree has no small key to count.
    #[test]
    fn a_map_is_cleared_in_the_folder() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let dir = deku_scratch("clear-map", &[]);
        let before = data::read(&dir).unwrap();
        clear(&romfs, &dir, &[Dungeon::DekuTree.name().get().into()]).unwrap();
        assert!(data::read(&dir).unwrap() != before);
    }

    /// Both of a river's maps go in one save, and neither does when one
    /// can't.
    #[test]
    fn two_maps_are_cleared_together_or_not_at_all() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let dir = deku_scratch("clear-maps", &[Area::ZoraRiver]);
        let (before, book) = draw::load(&dir).unwrap();
        let of = format!("/{}/", Area::ZoraRiver);
        let nodes: Vec<String> = (book.rooms.iter())
            .filter(|r| r.leaf.contains(&of))
            .map(|r| r.node.clone())
            .collect();
        assert_eq!(nodes.len(), 2, "a map for each age");
        let bad = [nodes[0].clone(), "FakeField_Adult".into()];
        assert!(clear(&romfs, &dir, &bad).is_err());
        assert!(data::read(&dir).unwrap() == before, "neither is written");
        clear(&romfs, &dir, &nodes).unwrap();
        let (_, book) = draw::load(&dir).unwrap();
        for node in &nodes {
            assert_eq!(draw::clears(&book, node).unwrap().zones, 0, "{node}");
        }
    }
}

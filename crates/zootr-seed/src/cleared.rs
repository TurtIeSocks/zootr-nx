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
fn cleared(romfs: &Romfs, files: &Files, book: &Book, node: &str) -> Result<Files> {
    let mut after = draw::clear(files.clone(), book, node)?;
    recount(romfs, book, &mut after, node)?;
    Ok(after)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};
    use std::sync::Mutex;

    use anyhow::Context;
    use zootr_logic::logic::{Data, World};
    use zootr_logic::rules::{LOGIC_DIR, data};

    use super::*;
    use crate::bare::Bare;

    /// Every check `world` gets with everything in hand.
    fn got(bare: &Bare, world: &World) -> BTreeSet<u64> {
        let play = world.play(&bare.everything, &HashMap::new());
        play.reached.into_iter().collect()
    }

    /// Clearing any map leaves logic that builds, and every check it got
    /// with everything in hand before.
    #[test]
    fn a_cleared_map_keeps_every_check() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let (files, book) = draw::load(Path::new(LOGIC_DIR)).unwrap();
        let bare = Bare::build(&romfs, &book).unwrap();
        let before = got(&bare, &bare.world);
        assert!(before.len() > 1000, "{} checks", before.len());
        let nodes: BTreeSet<&str> = (book.rooms.iter().filter(|r| r.drawn))
            .map(|r| r.node.as_str())
            .collect();
        let lost = |node: &str, data: &mut Data| -> Result<Vec<String>> {
            let after = cleared(&romfs, &files, &book, node)?;
            let after = Book::from_tree(&data::pairs(&after))?;
            let world = World::from_data(data, &after, &bare.ctx, &bare.checks)?;
            let got = got(&bare, &world);
            Ok((before.difference(&got).copied())
                .map(|hash| book.check(hash).map_or("?", |c| &c.name).to_owned())
                .collect())
        };
        // Counting a dungeon's keys is slow, so the maps share the threads.
        let next = Mutex::new(nodes.into_iter());
        let work = || {
            let mut data = Data::read(&romfs, &bare.checks).unwrap();
            loop {
                let Some(node) = next.lock().unwrap().next() else {
                    return;
                };
                let lost = lost(node, &mut data).with_context(|| node.to_owned());
                assert_eq!(lost.unwrap(), Vec::<String>::new(), "{node} loses these");
            }
        };
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(work);
            }
        });
    }
}

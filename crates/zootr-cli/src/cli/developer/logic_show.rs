//! `zootr logic show`: a place in words (hand-owned places spec, A6).

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_logic::rules::{Book, data};

pub(super) fn run(romfs: &Romfs, place: &str, room: Option<u32>, dir: &Path) -> Result<()> {
    let tree = data::read(dir)?;
    let tree = data::pairs(&tree);
    let book = Book::from_tree(&tree)?;
    print!(
        "{}",
        zootr_devtools::audits::show::show(romfs, &tree, &book, place, room)?
    );
    Ok(())
}

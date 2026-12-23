//! `zootr logic show`: a place in words (hand-owned places spec, A6).

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_logic::rules::Book;

pub(super) fn run(romfs: &Romfs, place: &str, room: Option<u32>, dir: &Path) -> Result<()> {
    let book = Book::load_from(dir)?;
    print!(
        "{}",
        zootr_devtools::audits::show::show(romfs, &book, place, room)?
    );
    Ok(())
}

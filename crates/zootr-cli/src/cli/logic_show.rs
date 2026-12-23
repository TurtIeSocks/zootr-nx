//! `zootr logic show`: a place in words (hand-owned places spec, A6).

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::rules::Book;

pub(super) fn run(romfs: &Romfs, place: &str, room: Option<u32>, dir: &Path) -> Result<()> {
    let book = Book::load_from(dir)?;
    print!("{}", crate::audits::show::show(romfs, &book, place, room)?);
    Ok(())
}

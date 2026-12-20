//! `zootr logic show`: a place in words (hand-owned places spec, A6).

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::rules::{Book, data};

pub(super) fn run(romfs: &Romfs, place: &str, room: Option<u32>, dir: &Path) -> Result<()> {
    let book = Book::from_tree(&data::pairs(&data::read(dir)?))?;
    print!("{}", crate::logic::show::show(romfs, &book, place, room)?);
    Ok(())
}

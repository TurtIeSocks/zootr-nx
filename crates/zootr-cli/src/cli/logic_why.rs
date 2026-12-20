//! `zootr logic why`: a check's trail in words (hand-owned places spec,
//! A6).

use anyhow::Result;
use ounce_formats::Romfs;

use crate::logic::why;
use crate::rules::Book;

pub(super) fn run(romfs: &Romfs, check: &str) -> Result<()> {
    let book = Book::load()?;
    print!("{}", why::why(romfs, &book, why::find(&book, check)?)?);
    Ok(())
}

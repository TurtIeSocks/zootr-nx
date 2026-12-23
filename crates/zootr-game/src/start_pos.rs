//! The arrival points every map lists, changed. Reading them is
//! `zootr-raw`'s.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ModBuilder, Romfs};
pub use zootr_raw::arrivals::{FILE, ROT, TRANS};

/// Writes the list with `edits` made, the maps by name.
pub fn edit(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    edits: impl Fn(&mut Byml) -> Result<()>,
) -> Result<()> {
    let bytes = romfs.read(FILE)?;
    let mut doc = BymlDoc::parse(&bytes).with_context(|| format!("parsing {FILE}"))?;
    edits(&mut doc.root).with_context(|| FILE.to_owned())?;
    builder.write(FILE, &doc.to_binary())
}

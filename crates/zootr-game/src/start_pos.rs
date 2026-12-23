//! The arrival points every map lists.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ModBuilder, Romfs};

/// The list. `AoC1/` holds a second, for a Master Quest add-on: this one's
/// maps and points with twelve dungeons more. No seed changes that one.
pub const FILE: &str = "Banc/BancBasedResource/StartPos.byml.zs";
/// An arrival point's keys for where Link stands and which way he faces.
pub const TRANS: &str = "Trans";
pub const ROT: &str = "Rot";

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

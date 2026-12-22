//! The arrival points every map lists, in both files that hold them.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ModBuilder, Romfs};

/// Each copy of the list.
pub const FILES: [&str; 2] = [
    "Banc/BancBasedResource/StartPos.byml.zs",
    "AoC1/Banc/BancBasedResource/StartPos.byml.zs",
];
/// An arrival point's keys for where Link stands and which way he faces.
pub const TRANS: &str = "Trans";
pub const ROT: &str = "Rot";

/// Writes both lists with `edits` made, each the maps by name.
pub fn edit(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    edits: impl Fn(&mut Byml) -> Result<()>,
) -> Result<()> {
    let mut written = 0;
    for rel in FILES {
        let Ok(bytes) = romfs.read(rel) else { continue };
        let mut doc = BymlDoc::parse(&bytes).with_context(|| format!("parsing {rel}"))?;
        edits(&mut doc.root).with_context(|| rel.to_owned())?;
        builder.write(rel, &doc.to_binary())?;
        written += 1;
    }
    ensure!(written > 0, "no {} in the dump", FILES[0]);
    Ok(())
}

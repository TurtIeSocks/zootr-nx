//! The pack the game boots from, and the tables of its own it holds.

use anyhow::{Context, Result, ensure};
use ounce_romfs::{ModBuilder, Romfs};
use roead::sarc::{Sarc, SarcWriter};

use crate::known::{self, Name};

/// The file of `pack` that holds `key`, a key no other file there has: its
/// path, and what it says.
pub fn table(pack: &Sarc, key: &Name) -> Result<(String, Vec<u8>)> {
    let holds = |f: &roead::sarc::File| memchr::memmem::find(f.data(), key.get().as_bytes());
    (pack.files())
        .find(|f| holds(f).is_some())
        .and_then(|f| Some((f.name()?.to_owned(), f.data().to_vec())))
        .with_context(|| format!("no {key} in the boot pack"))
}

/// Rewrite the table that holds `key` with `edit`, given the table's path and
/// what it says so far.
pub(crate) fn edit(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    key: &Name,
    edit: impl Fn(&mut ModBuilder, &str, &[u8]) -> Result<Vec<u8>>,
) -> Result<()> {
    let packs = romfs.files(known::BOOTUP)?;
    ensure!(!packs.is_empty(), "no boot pack to hold {key}");
    for rel in packs {
        let sarc = Sarc::new(builder.read(&rel)?).with_context(|| format!("reading {rel}"))?;
        let (path, old) = table(&sarc, key)?;
        let new = edit(builder, &path, &old)?;
        let mut packed = SarcWriter::from_sarc(&sarc).with_file(path, new);
        builder.write(&rel, &packed.to_binary())?;
    }
    Ok(())
}

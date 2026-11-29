//! Probes of the RSDB tables: a table's rows, and the tags of actors.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use super::formats::unpacked;
use crate::items::{scalar, show};

/// The rows of RSDB `table` whose id holds `pattern`, each in full.
pub(super) fn rsdb(romfs: &Romfs, game: &Path, table: &str, pattern: &str) -> Result<()> {
    unpacked(romfs, game, &format!("RSDB/{table}."), |_, data, _| {
        let doc = ounce_formats::BymlDoc::parse(data)?;
        for row in doc.root.as_array()? {
            let name = row.as_map()?.get("__RowId").map(scalar).unwrap_or_default();
            if name.contains(pattern) {
                println!("{name} {}", show(row));
            }
        }
        Ok(())
    })
}

/// The tags each of `actors` has in the `Tag` table.
pub(super) fn tags(romfs: &Romfs, game: &Path, actors: &[String]) -> Result<()> {
    unpacked(romfs, game, "RSDB/Tag.", |_, data, _| {
        let table = crate::rsdb::Tags::parse(data)?;
        for actor in actors {
            match table.of(actor) {
                Some(on) => println!("{actor}: {}", on.join(" ")),
                None => println!("{actor}: not listed"),
            }
        }
        Ok(())
    })
}

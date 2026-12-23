//! The maps (Banc files), found and read.

use anyhow::{Context, Result};
use ounce_formats::BymlDoc;
use ounce_romfs::{Romfs, files_with_suffix};

pub(crate) const BANC_SUFFIX: &str = ".bcett.byml.zs";

/// Every Banc file, as romfs-relative paths.
pub fn banc_files(romfs: &Romfs) -> Result<Vec<String>> {
    files_with_suffix(&romfs.root().join("Banc"), BANC_SUFFIX)?
        .iter()
        .map(|p| romfs.rel(p))
        .collect()
}

/// The area folder a Banc file `rel` sits in.
pub fn banc_area(rel: &str) -> Option<&str> {
    rel.split('/').nth(1)
}

/// [`banc_area`], or `"?"` for a path with no folder.
pub fn area_of(rel: &str) -> &str {
    banc_area(rel).unwrap_or("?")
}

/// Whether Banc file `rel` is a child map's.
pub fn is_child(rel: &str) -> bool {
    rel.contains("_Child_")
}

/// The map `rel`, parsed.
pub fn load_banc(romfs: &Romfs, rel: &str) -> Result<BymlDoc> {
    BymlDoc::parse(&romfs.read(rel)?).with_context(|| format!("parsing {rel}"))
}

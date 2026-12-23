//! A map by its name: its age, and the files it's made of.

use anyhow::Result;
use ounce_formats::{BymlDoc, paths};
use ounce_romfs::Romfs;

use crate::banc::{banc_files, load_banc};

/// The suffix of a map's child copy.
pub const CHILD: &str = "_Child";
/// The suffix of a map's adult copy.
pub const ADULT: &str = "_Adult";

/// Whether `map` is a child copy, an adult copy, or neither. The copy the
/// game swaps one for (`_Alternative`) reads as neither.
pub fn era(map: &str) -> Option<bool> {
    if map.ends_with(CHILD) {
        Some(true)
    } else {
        map.ends_with(ADULT).then_some(false)
    }
}

/// The map the banc file `rel` is a half of: its name less the `_Static`
/// or `_Dynamic` it ends in.
pub fn map_of(rel: &str) -> &str {
    let stem = paths::stem(rel);
    stem.rsplit_once('_').map_or(stem, |(map, _)| map)
}

/// The banc files `map` is made of, none for a map there isn't.
pub fn files_of(romfs: &Romfs, map: &str) -> Result<Vec<String>> {
    let mut files = banc_files(romfs)?;
    files.retain(|rel| map_of(rel) == map);
    Ok(files)
}

/// The docs of [`files_of`], each read as it's reached.
pub fn docs_of(romfs: &Romfs, map: &str) -> Result<impl Iterator<Item = Result<BymlDoc>>> {
    let files = files_of(romfs, map)?;
    Ok(files.into_iter().map(move |rel| load_banc(romfs, &rel)))
}

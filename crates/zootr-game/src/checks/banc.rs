//! The maps (Banc files), walked. Finding and reading one is `zootr-raw`'s.

use std::sync::Arc;

use anyhow::Result;
use ounce_formats::{BymlDoc, par_batches, par_map};
use ounce_romfs::Romfs;
pub use zootr_raw::banc::*;

use super::parsed;

/// A walk over maps: each one's path with its doc.
type Walk<'a, Doc> = Box<dyn Iterator<Item = (String, Result<Doc>)> + 'a>;

/// Every Banc file with its path and its doc: see [`load_bancs`].
pub fn bancs(romfs: &Romfs) -> Result<Walk<'_, Arc<BymlDoc>>> {
    Ok(load_bancs(romfs, banc_files(romfs)?))
}

/// Each of `files` with its doc, in order: the docs a seed in the making
/// holds ([`crate::per_seed`]), else read and parsed a batch at a time on
/// every core. A parsed doc is many times its file, so outside a seed
/// only a batch is held at once.
pub fn load_bancs(romfs: &Romfs, files: Vec<String>) -> Walk<'_, Arc<BymlDoc>> {
    let load = move |rel: &String| load_banc(romfs, rel).map(Arc::new);
    // A map that won't parse fails the walk below at its own file.
    match parsed::docs(romfs).ok().flatten() {
        Some(held) => Box::new(files.into_iter().map(move |rel| {
            let doc = held.0.get(&rel).cloned().map_or_else(|| load(&rel), Ok);
            (rel, doc)
        })),
        None => Box::new(par_batches(files, load)),
    }
}

/// What `read` makes of each of `files` and its doc, in the files' order,
/// read on every core: for a walk whose maps each answer alone. The docs
/// are a held seed's, else each core parses its own, one at a time.
pub fn each_banc<T: Send>(
    romfs: &Romfs,
    files: &[String],
    read: impl Fn(&str, &BymlDoc) -> Result<T> + Sync,
) -> Result<Vec<T>> {
    let held = parsed::docs(romfs)?;
    let one = |rel: &String| match held.as_ref().and_then(|held| held.0.get(rel)) {
        Some(doc) => read(rel, doc),
        None => read(rel, &load_banc(romfs, rel)?),
    };
    par_map(files, one).into_iter().collect()
}

/// [`bancs`] for a caller that changes each doc. It takes the docs a seed
/// holds for good, so it's that seed's last walk over them: one after it
/// parses its own.
pub fn take_bancs(romfs: &Romfs) -> Result<Walk<'_, BymlDoc>> {
    let files = banc_files(romfs)?;
    let load = move |rel: &String| load_banc(romfs, rel);
    Ok(match parsed::take(romfs) {
        Some(mut held) => Box::new(files.into_iter().map(move |rel| {
            let doc = held.remove(&rel).map(Arc::unwrap_or_clone);
            let doc = doc.map_or_else(|| load(&rel), Ok);
            (rel, doc)
        })),
        None => Box::new(par_batches(files, load)),
    })
}

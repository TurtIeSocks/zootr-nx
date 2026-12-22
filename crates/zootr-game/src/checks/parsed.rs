//! Every map parsed once for a seed in the making. A cold seed walks all
//! the maps a dozen times (the checks, the logic's places, the exits, the
//! gates, the cutscenes, the shops, the write), and each walk read and
//! parsed every file again: a quarter of the seed's CPU. A held seed
//! ([`crate::per_seed`]) parses them at its first walk and reads those after.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;
use ounce_formats::{BymlDoc, par_map};
use ounce_romfs::Romfs;

use super::{banc_files, load_banc};

/// Each map's doc, by its path.
pub(super) struct Docs(pub HashMap<String, Arc<BymlDoc>>);

/// Every map of `romfs`, parsed on every core the first time its seed
/// asks. `None` when no seed holds it, or once [`take`] gave them up: a
/// walk then parses its own, a batch at a time.
pub(super) fn docs(romfs: &Romfs) -> Result<Option<Arc<Docs>>> {
    crate::per_seed::held(romfs, || {
        let files = banc_files(romfs)?;
        let parsed = par_map(&files, |rel| load_banc(romfs, rel).map(Arc::new));
        let docs = files
            .into_iter()
            .zip(parsed)
            .map(|(rel, doc)| Ok((rel, doc?)));
        Ok(Docs(docs.collect::<Result<_>>()?))
    })
}

/// The maps held for `romfs`, given up to the walk that changes them.
/// `None` when none are held: none were parsed for it.
pub(super) fn take(romfs: &Romfs) -> Option<HashMap<String, Arc<BymlDoc>>> {
    let docs = crate::per_seed::take::<Docs>(romfs)?;
    // A walk still under way on another thread keeps its own handle.
    Some(Arc::try_unwrap(docs).map_or_else(|shared| shared.0.clone(), |docs| docs.0))
}

// The one test links the dump's folder under another name, which takes a
// Unix symlink.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::checks::{bancs, take_bancs};

    /// A walk reads the held docs, the write takes them, and a walk after
    /// it parses its own again: the same docs each way.
    #[test]
    fn held_maps_are_the_parsed_ones() {
        let Some(dump) = crate::game::dev_dump() else {
            return;
        };
        // The dump's folder under another name, so no other test's seed
        // holds or takes this one's maps.
        let dir = scratch::dir("held-maps");
        std::fs::create_dir_all(&*dir).unwrap();
        std::os::unix::fs::symlink(dump.root(), dir.join("romfs")).unwrap();
        let romfs = Romfs::open(dir.join("romfs")).unwrap();
        let fresh: Vec<(String, BymlDoc)> = (bancs(&romfs).unwrap())
            .map(|(rel, doc)| (rel, Arc::unwrap_or_clone(doc.unwrap())))
            .collect();
        assert!(docs(&romfs).unwrap().is_none(), "held with no seed");
        let hold = crate::per_seed::hold(&romfs);
        let walked: Vec<_> = bancs(&romfs).unwrap().collect();
        let held = docs(&romfs).unwrap().unwrap();
        assert_eq!(walked.len(), fresh.len());
        for ((rel, doc), (fresh_rel, fresh_doc)) in walked.iter().zip(&fresh) {
            let doc = doc.as_ref().unwrap();
            assert_eq!((rel, &**doc), (fresh_rel, fresh_doc));
            assert!(Arc::ptr_eq(doc, &held.0[rel]), "{rel} was parsed again");
        }
        drop((walked, held));
        let taken: Vec<_> = (take_bancs(&romfs).unwrap())
            .map(|(rel, doc)| (rel, doc.unwrap()))
            .collect();
        assert!(taken == fresh);
        assert!(docs(&romfs).unwrap().is_none(), "taken maps are held");
        assert_eq!(bancs(&romfs).unwrap().count(), fresh.len());
        drop(hold);
    }
}

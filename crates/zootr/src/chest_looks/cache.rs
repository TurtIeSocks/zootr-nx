//! The looks' files, painted once per dump and build instead of once per
//! seed (seconds of every seed). Kept for the process, and on disk beside
//! the dump's other caches for the next one.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use crate::per_dump::{self, PerDump};
use crate::standins::Added;

/// The folder's index: the key it was kept under, then each file.
const INDEX: &str = "index.json";
/// Where each file's bytes sit, under its romfs path.
const FILES: &str = "files";

static PAINTED: PerDump<Arc<Vec<Added>>> = PerDump::new();

/// Every file the looks add, painted the first time this build asks for
/// `romfs`'s.
pub(super) fn painted(romfs: &ounce_formats::Romfs) -> Result<Arc<Vec<Added>>> {
    PAINTED.get(romfs, || {
        let key = per_dump::key(romfs);
        let dir = crate::game::cached(romfs.root(), "chest-looks")?;
        if let Ok(files) = read(&dir, &key) {
            return Ok(Arc::new(files));
        }
        let files = super::paint_all(romfs)?;
        // Keeping them is a saving, never a reason for the seed to fail.
        if let Err(e) = keep(&dir, &key, &files) {
            log::warn!("couldn't keep the chest looks: {e:#}");
        }
        Ok(Arc::new(files))
    })
}

/// A file as the index lists it, with its size to catch a cut-short copy.
#[derive(Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    added: Added,
    size: usize,
}

#[derive(Serialize, Deserialize)]
struct Index {
    key: String,
    files: Vec<Kept>,
}

/// The files kept in `dir` under `key`. Errors on another key, or any file
/// missing or not its size.
fn read(dir: &Path, key: &str) -> Result<Vec<Added>> {
    let index: Index = serde_json::from_slice(&std::fs::read(dir.join(INDEX))?)?;
    ensure!(index.key == key, "kept by another build or dump");
    (index.files.into_iter())
        .map(|Kept { mut added, size }| {
            added.bytes = std::fs::read(dir.join(FILES).join(&added.rel))?;
            ensure!(added.bytes.len() == size, "{} was cut short", added.rel);
            Ok(added)
        })
        .collect()
}

/// Keep `files` in `dir` under `key`, written beside it first, so a cut
/// short write leaves what was there.
fn keep(dir: &Path, key: &str, files: &[Added]) -> Result<()> {
    let part = dir.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    for added in files {
        let path = part.join(FILES).join(&added.rel);
        std::fs::create_dir_all(path.parent().expect("a file has a folder"))?;
        std::fs::write(path, &added.bytes)?;
    }
    let index = Index {
        key: key.to_owned(),
        files: (files.iter())
            .map(|added| Kept {
                added: added.clone(),
                size: added.bytes.len(),
            })
            .collect(),
    };
    std::fs::write(part.join(INDEX), serde_json::to_vec(&index)?)?;
    let _ = std::fs::remove_dir_all(dir);
    std::fs::rename(&part, dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::tests::Scratch;

    fn files() -> Vec<Added> {
        let mut clone = Added::file(
            "Pack/Actor/FakeChest_G.pack.zs".into(),
            "Pack/Actor/FakeChest.pack.zs",
            vec![7; 300],
        );
        clone
            .entries
            .push(("Fake/Info.byml".into(), "Fake/Like.byml".into(), 40, 44));
        vec![
            Added::file(
                "Tex/FakeAlb_G.bntx.zs".into(),
                "Tex/FakeAlb.bntx.zs",
                vec![1, 2, 3],
            ),
            clone,
        ]
    }

    #[test]
    fn kept_files_read_back_as_they_were() {
        let dir = Scratch::new("chest-looks-kept");
        let at = dir.join("looks");
        keep(&at, "build a", &files()).unwrap();
        assert_eq!(read(&at, "build a").unwrap(), files());
        // Kept again over the first, for a new build.
        keep(&at, "build b", &files()).unwrap();
        assert_eq!(read(&at, "build b").unwrap(), files());
        assert!(!at.with_extension("part").exists());
    }

    #[test]
    fn another_key_or_a_cut_short_file_reads_as_nothing_kept() {
        let dir = Scratch::new("chest-looks-stale");
        let at = dir.join("looks");
        assert!(read(&at, "build a").is_err(), "nothing kept yet");
        keep(&at, "build a", &files()).unwrap();
        assert!(read(&at, "build b").is_err());
        std::fs::write(at.join(FILES).join("Tex/FakeAlb_G.bntx.zs"), [1, 2]).unwrap();
        assert!(read(&at, "build a").is_err());
    }

    /// The looks a seed writes are the ones painted fresh, whether they
    /// come from memory, disk or the dump.
    #[test]
    fn kept_looks_match_fresh_ones() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let fresh = super::super::paint_all(&romfs).unwrap();
        assert_eq!(*painted(&romfs).unwrap(), fresh);
        let dir = Scratch::new("chest-looks-dump");
        keep(&dir.join("looks"), "k", &fresh).unwrap();
        assert_eq!(read(&dir.join("looks"), "k").unwrap(), fresh);
    }
}

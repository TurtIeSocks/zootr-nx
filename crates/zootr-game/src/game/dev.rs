//! What tests ask of the dev dump: the game's own `.nup`, which a checkout
//! may not have. A PR's CI never does.

use std::path::Path;
use std::sync::OnceLock;
use std::{env, fs};

use ounce_romfs::{ActorPack, Romfs};

use super::{Release, prepare};
use crate::progress::Run;

/// Where tests find the dev dump.
pub const DEV_DUMP: &str = "../../dump/oot.nup";

/// The dev dump's 1.1.1 romfs, or `None` without the dump so tests that
/// need it pass vacuously.
pub fn dev_dump() -> Option<Romfs> {
    dev_dump_of(Release::V111)
}

/// The dev dump's romfs of `release`, or `None` without the dump. Opened
/// once a process: each test gets a clone, which shares it.
pub fn dev_dump_of(release: Release) -> Option<Romfs> {
    static DUMPS: [OnceLock<Option<Romfs>>; 2] = [OnceLock::new(), OnceLock::new()];
    DUMPS[release as usize]
        .get_or_init(|| {
            let path = Path::new(DEV_DUMP);
            path.exists().then(|| {
                let romfs = prepare(path, Some(release), &Run::silent()).unwrap();
                // Every test reads the same dump, so what a seed parses of
                // it is parsed once a test binary.
                #[cfg(test)]
                crate::per_seed::hold_for_good(&romfs);
                romfs
            })
        })
        .clone()
}

/// Whether this run holds the checks that only need to catch up after a
/// merge, like a committed derive against a fresh one. CI sets
/// `ZOOTR_AFTER_MERGE` in main's run after a merge (`dump-suite.sh`).
pub fn after_merge() -> bool {
    env::var_os("ZOOTR_AFTER_MERGE").is_some()
}

/// The file at `rel` a test's [`ModBuilder`](ounce_romfs::ModBuilder)
/// wrote under `dir`, decompressed.
pub fn read_built(romfs: &Romfs, dir: &Path, rel: &str) -> Vec<u8> {
    let raw = fs::read(dir.join("romfs").join(rel)).unwrap();
    romfs.dicts().decompress(rel, &raw).unwrap()
}

/// Whether tests run without the dev dump, and so without the game's
/// names. A test that reads a name returns early then, as the dump-backed
/// tests do: the names never live in the repo.
pub fn no_names() -> bool {
    !Path::new(DEV_DUMP).exists()
}

/// Every actor pack holding `file`, sorted by name.
pub fn packs_holding(romfs: &Romfs, file: &str) -> Vec<String> {
    let mut found = crate::flags::pack_actors(romfs).unwrap();
    found.retain(|pack| ActorPack::load(romfs, pack).is_ok_and(|p| p.raw(file).is_some()));
    found
}

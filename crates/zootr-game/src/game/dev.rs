//! What tests ask of the dev dump: the game's own `.nup`, which a checkout
//! may not have. A PR's CI never does.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::{env, fs, io};

use ounce_romfs::Romfs;

use super::{Release, prepare};
use crate::known::AreaName;
use crate::progress::Run;

/// Where tests find the dev dump.
pub const DEV_DUMP: &str = "../../dump/oot.nup";

/// `None`, saying once a process that the tests needing `what` pass
/// untested. Written to stderr itself, which the test harness doesn't
/// capture.
pub fn skipped<T>(what: &str) -> Option<T> {
    static SAID: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    if SAID.lock().unwrap().insert(what.to_owned()) {
        let _ = writeln!(
            io::stderr(),
            "skipped: no {what}, so tests that need it pass untested"
        );
    }
    None
}

/// The dev dump's 1.1.1 romfs, or `None` without the dump so tests that
/// need it pass vacuously.
pub fn dev_dump() -> Option<Romfs> {
    dev_dump_of(Release::V111)
}

/// The dev dump's romfs of `release`, or `None` without the dump. Opened
/// once a process: each test gets a clone, which shares it. 1.1.1 is opened
/// first whichever is asked for: a process reads its names from one dump, and
/// 1.0.0 lacks some.
pub fn dev_dump_of(release: Release) -> Option<Romfs> {
    if release != Release::V111 {
        dev_dump()?;
    }
    static DUMPS: [OnceLock<Option<Romfs>>; 2] = [OnceLock::new(), OnceLock::new()];
    DUMPS[release as usize]
        .get_or_init(|| {
            let path = Path::new(DEV_DUMP);
            if !path.exists() {
                return skipped("dev dump");
            }
            let romfs = prepare(path, Some(release), &Run::silent()).unwrap();
            // Every test reads the same dump, so what a seed parses of it
            // is parsed once a test binary.
            crate::per_seed::hold_for_good(&romfs);
            Some(romfs)
        })
        .clone()
}

/// The dev dump with the maps of `areas` alone, in the scratch folder `tag`:
/// what walks every map walks these.
pub fn dev_dump_maps(tag: &str, areas: &[&AreaName]) -> Option<(scratch::Scratch, Romfs)> {
    let dump = dev_dump()?;
    let dir = scratch::dir(tag);
    let maps = areas.iter().flat_map(|area| {
        let maps = dump.files(&format!("Banc/{area}")).unwrap();
        assert!(!maps.is_empty(), "no maps of {area}");
        maps
    });
    for rel in maps.chain([ounce_formats::DICT_PACK.to_owned()]) {
        let to = dir.join(&rel);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(dump.root().join(&rel), to).unwrap();
    }
    let romfs = Romfs::open(&*dir).unwrap();
    Some((dir, romfs))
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
    let none = !Path::new(DEV_DUMP).exists();
    if none {
        skipped::<()>("dev dump");
    }
    none
}

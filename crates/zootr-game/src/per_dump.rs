//! Results that depend only on the dump, built once per dump a process
//! opens, or kept on disk until the dump or this build changes. A seed asks
//! for some of them several times over, and the app makes every seed in one
//! process.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::durable;

/// One result per dump, by the romfs folder it came from. Keep only small
/// results here: each stays for the life of the process.
pub struct PerDump<T>(Mutex<Vec<(PathBuf, T)>>);

impl<T: Clone> Default for PerDump<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone> PerDump<T> {
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// The result for `romfs`, built by `build` the first time it's asked.
    /// A failed build keeps nothing.
    pub fn get(&self, romfs: &Romfs, build: impl FnOnce() -> Result<T>) -> Result<T> {
        self.at(romfs.root(), build)
    }

    fn at(&self, root: &Path, build: impl FnOnce() -> Result<T>) -> Result<T> {
        let mut kept = crate::lock(&self.0);
        if let Some((_, v)) = kept.iter().find(|(r, _)| r == root) {
            return Ok(v.clone());
        }
        let v = build()?;
        kept.push((root.to_path_buf(), v.clone()));
        Ok(v)
    }
}

/// What something built from `romfs` by this build of zootr is kept or
/// stamped under: the romfs folder, which names its dump and release
/// ([`crate::game::prepare`]), and this build.
pub fn key(romfs: &Romfs) -> String {
    format!("{}\n{}", build(), romfs.root().display())
}

/// This build of zootr: its executable's path, size and modified time. Any
/// rebuild changes it, so nothing an older build kept passes for this
/// one's. Unknown, it's this process alone.
fn build() -> &'static str {
    static BUILD: OnceLock<String> = OnceLock::new();
    BUILD.get_or_init(|| {
        let exe = std::env::current_exe().and_then(|exe| {
            let meta = std::fs::metadata(&exe)?;
            let at = crate::clock::modified(&exe)?.as_nanos();
            Ok(format!("{} {} {at}", exe.display(), meta.len()))
        });
        exe.unwrap_or_else(|_| {
            format!(
                "process {} {:?}",
                std::process::id(),
                std::time::Instant::now()
            )
        })
    })
}

/// What `read` reads from `romfs`'s dump, kept in its cache folder as
/// `<name>.json`. The copy holds until the dump or this build of zootr
/// changes, since a new build may read the dump differently.
pub fn kept<T: Serialize + DeserializeOwned>(
    romfs: &Romfs,
    name: &str,
    read: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let file = crate::game::cached(romfs, "data")?.join(format!("{name}.json"));
    kept_at(&file, build(), read)
}

/// [`kept`] at `file`, good while it carries `stamp`.
fn kept_at<T: Serialize + DeserializeOwned>(
    file: &Path,
    stamp: &str,
    build: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let had = std::fs::read(file).ok();
    if let Some((had, data)) = had.and_then(|b| serde_json::from_slice::<(String, T)>(&b).ok())
        && had == stamp
    {
        return Ok(data);
    }
    let data = build()?;
    // A copy that can't be written costs the next start a rebuild, nothing more.
    if let Err(e) = write(file, &(stamp, &data)) {
        log::warn!("Couldn't keep {}: {e:#}", file.display());
    }
    Ok(data)
}

/// [`kept`] for bytes, as `<name>.bin`: what JSON would make many times the
/// size.
pub fn kept_bytes(
    romfs: &Romfs,
    name: &str,
    read: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let file = crate::game::cached(romfs, "data")?.join(format!("{name}.bin"));
    kept_bytes_at(&file, build(), read)
}

/// [`kept_bytes`] at `file`, good while it starts with `stamp`.
fn kept_bytes_at(
    file: &Path,
    stamp: &str,
    build: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let stamp = format!("{stamp}\n");
    if let Ok(mut had) = std::fs::read(file)
        && had.starts_with(stamp.as_bytes())
    {
        return Ok(had.split_off(stamp.len()));
    }
    let data = build()?;
    if let Err(e) = durable::replace(file, [stamp.as_bytes(), &data].concat()) {
        log::warn!("Couldn't keep {}: {e:#}", file.display());
    }
    Ok(data)
}

/// Writes `data` to `file`, so a reader never finds half a copy.
fn write(file: &Path, data: &impl Serialize) -> Result<()> {
    Ok(durable::replace(file, serde_json::to_vec(data)?)?)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_result_is_built_once_per_dump() {
        let (a, b) = (Path::new("dump/a"), Path::new("dump/b"));
        let (kept, builds) = (PerDump::new(), Cell::new(0));
        let build = |v| {
            builds.set(builds.get() + 1);
            Ok(v)
        };
        assert_eq!(kept.at(a, || build(1)).unwrap(), 1);
        assert_eq!(kept.at(a, || build(9)).unwrap(), 1);
        assert_eq!(kept.at(b, || build(2)).unwrap(), 2);
        assert_eq!(builds.get(), 2);
        assert!(kept.at(a, || anyhow::bail!("no")).is_ok());
        let failing = PerDump::<u8>::new();
        assert!(failing.at(a, || anyhow::bail!("no")).is_err());
        assert_eq!(failing.at(a, || build(3)).unwrap(), 3);
    }

    #[test]
    fn a_kept_copy_lasts_until_the_stamp_changes() {
        let dir = scratch::dir("zootr-kept");
        let file = dir.join("FakeData.json");
        let builds = Cell::new(0);
        let build = |v: u8| {
            builds.set(builds.get() + 1);
            Ok(v)
        };
        assert_eq!(kept_at(&file, "a", || build(1)).unwrap(), 1);
        assert_eq!(kept_at(&file, "a", || build(2)).unwrap(), 1);
        assert_eq!(builds.get(), 1, "the second read is the copy");
        assert_eq!(kept_at(&file, "b", || build(3)).unwrap(), 3);
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(kept_at(&file, "b", || build(4)).unwrap(), 4);
        assert_eq!(builds.get(), 3, "a new stamp or a broken copy builds again");
    }

    #[test]
    fn kept_bytes_last_until_the_stamp_changes() {
        let file = scratch::dir("zootr-kept-bytes").join("fake/FakeData.bin");
        let kept = |stamp, v: u8| kept_bytes_at(&file, stamp, || Ok(vec![v, b'\n', v])).unwrap();
        assert_eq!(kept("a", 1), [1, b'\n', 1]);
        assert_eq!(kept("a", 2), [1, b'\n', 1]);
        assert_eq!(kept("b", 3), [3, b'\n', 3]);
    }
}

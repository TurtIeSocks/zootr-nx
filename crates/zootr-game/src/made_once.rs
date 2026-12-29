//! What every seed makes the same way, made once and kept on disk: a soul's
//! ghost, a chest's look, a texture in a color. An entry is a file named for
//! what it is, what it was made from, the dump and this build of zootr, so
//! it's never out of date, and two runs or two builds at once leave each
//! other's alone. The ones used longest ago go once the folder is past
//! [`MOST`].
//!
//! Keeping is a saving, never a reason for a seed to fail: an entry that
//! can't be read is made again, and one that can't be written is a warning.

use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::SystemTime;

use anyhow::{Context, Result, ensure};
use ounce_formats::hex;
use ounce_romfs::Romfs;
use sha2::{Digest, Sha256};

use crate::actors::Added;
use crate::{durable, game, per_dump};

/// The cache folder's own folder for these.
const FOLDER: &str = "made";

/// The most the entries take together, in bytes.
const MOST: u64 = 3 << 30;

/// How many bytes a digest is.
const SUM: usize = 32;

/// The bytes `make` makes of the dump and of `from`. `what` says what they
/// are and names everything else they depend on: a color, a layer.
pub fn bytes(
    romfs: &Romfs,
    what: &str,
    from: &[&[u8]],
    make: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let Ok(folder) = game::cache() else {
        return make();
    };
    let folder = folder.join(FOLDER);
    let key = per_dump::key(romfs);
    let parts = [key.as_bytes(), what.as_bytes()];
    kept(&folder, &name(parts.iter().chain(from)), make)
}

/// The files `make` makes of the dump alone, as `what`.
pub fn files(
    romfs: &Romfs,
    what: &str,
    make: impl FnOnce() -> Result<Vec<Added>>,
) -> Result<Vec<Added>> {
    unpack(&bytes(romfs, what, &[], || pack(&make()?))?)
}

/// The files `make` makes, as `what`, of the dump and of what it reads
/// through the function it's given, which is `read`. They're good while
/// each file it read is the same, or still can't be read.
pub fn files_from(
    romfs: &Romfs,
    what: &str,
    read: &dyn Fn(&str) -> Result<Vec<u8>>,
    make: impl Fn(&dyn Fn(&str) -> Result<Vec<u8>>) -> Result<Vec<Added>>,
) -> Result<Vec<Added>> {
    let sum = |path: &str| read(path).map_or([0; SUM], |data| digest([&data]));
    let mut made = None;
    // The paths alone: what they hold is asked anew each time.
    let paths = bytes(romfs, &format!("{what}, its paths"), &[], || {
        let (files, paths) = traced(read, &make)?;
        made = Some(files);
        Ok(paths.join("\n").into_bytes())
    })?;
    let paths = String::from_utf8(paths)?;
    let sums: Vec<_> = paths.lines().map(sum).collect();
    let sums: Vec<&[u8]> = sums.iter().map(|s| &s[..]).collect();
    let packed = bytes(romfs, what, &sums, || {
        pack(&match made {
            Some(files) => files,
            None => make(read)?,
        })
    })?;
    unpack(&packed)
}

/// What `make` makes, and every path it read, in order.
fn traced<T>(
    read: &dyn Fn(&str) -> Result<Vec<u8>>,
    make: impl Fn(&dyn Fn(&str) -> Result<Vec<u8>>) -> Result<T>,
) -> Result<(T, Vec<String>)> {
    let paths = RefCell::new(Vec::new());
    let made = make(&|path| {
        let mut paths = paths.borrow_mut();
        if !paths.iter().any(|p| p == path) {
            paths.push(path.to_owned());
        }
        read(path)
    })?;
    Ok((made, paths.into_inner()))
}

/// `parts`' digest, each with its length so no two lists read the same.
fn digest<'a>(parts: impl IntoIterator<Item = &'a (impl AsRef<[u8]> + ?Sized + 'a)>) -> [u8; SUM] {
    let mut sum = Sha256::new();
    for part in parts {
        let part = part.as_ref();
        sum.update((part.len() as u64).to_le_bytes());
        sum.update(part);
    }
    sum.finalize().into()
}

/// The name of the entry made from `parts`.
fn name<'a>(parts: impl IntoIterator<Item = &'a &'a [u8]>) -> String {
    hex(&digest(parts))
}

/// The entry `name` in `folder`, made by `make` and kept there when it isn't
/// yet, or was cut short.
fn kept(folder: &Path, name: &str, make: impl FnOnce() -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    let file = folder.join(name);
    if let Some(data) = whole(&file) {
        // Used now, so it's the last to go.
        let _ = File::options()
            .write(true)
            .open(&file)
            .and_then(|f| f.set_modified(SystemTime::now()));
        return Ok(data);
    }
    static PRUNED: Once = Once::new();
    PRUNED.call_once(|| {
        prune(folder, MOST);
        // Where the chests' looks were kept up to 0.45.
        let _ = std::fs::remove_dir_all(folder.with_file_name("chest-looks"));
    });
    let data = make()?;
    let sum = digest([&data]);
    if let Err(e) = durable::replace(&file, [&sum[..], &data].concat()) {
        log::warn!("couldn't keep {}: {e:#}", file.display());
    }
    Ok(data)
}

/// What `file` keeps, if it's all there.
fn whole(file: &Path) -> Option<Vec<u8>> {
    let mut data = std::fs::read(file).ok()?;
    let body = data.split_off(SUM.min(data.len()));
    (digest([&body])[..] == data[..]).then_some(body)
}

/// Deletes the entries of `folder` used longest ago, until the rest take no
/// more than `most` bytes.
fn prune(folder: &Path, most: u64) {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut entries: Vec<(SystemTime, u64, PathBuf)> = entries
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), e.path()))
        })
        .collect();
    entries.sort_unstable();
    let mut total: u64 = entries.iter().map(|(_, size, _)| size).sum();
    for (_, size, path) in entries {
        if total <= most {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

/// `files` as one entry: a line of JSON that lists them with their sizes,
/// then their bytes.
fn pack(files: &[Added]) -> Result<Vec<u8>> {
    let list: Vec<(&Added, usize)> = files.iter().map(|f| (f, f.bytes.len())).collect();
    let mut out = serde_json::to_vec(&list)?;
    out.push(b'\n');
    files.iter().for_each(|f| out.extend_from_slice(&f.bytes));
    Ok(out)
}

/// The files [`pack`] made `data` of.
fn unpack(data: &[u8]) -> Result<Vec<Added>> {
    let end = data.iter().position(|b| *b == b'\n').context("no list")?;
    let (list, mut rest) = (&data[..end], &data[end + 1..]);
    let list: Vec<(Added, usize)> = serde_json::from_slice(list)?;
    let files = list.into_iter().map(|(mut file, size)| {
        let (own, after) = rest.split_at_checked(size).context("a file cut short")?;
        (file.bytes, rest) = (own.to_vec(), after);
        Ok(file)
    });
    let files = files.collect::<Result<_>>()?;
    ensure!(rest.is_empty(), "more than its files");
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use super::*;

    fn looks() -> Vec<Added> {
        let mut clone = Added::file("Pack/FakeChest_G".into(), "Pack/FakeChest", vec![7; 300]);
        (clone.entries).push(("Fake/Info".into(), "Fake/Like".into(), 40, 44));
        let texture = Added::file("Tex/FakeAlb_G".into(), "Tex/FakeAlb", b"1\n2".to_vec());
        vec![texture, clone]
    }

    #[test]
    fn packed_files_read_back_as_they_were() {
        let packed = pack(&looks()).unwrap();
        assert_eq!(unpack(&packed).unwrap(), looks());
        assert!(unpack(&packed[..packed.len() - 1]).is_err());
        assert_eq!(unpack(&pack(&[]).unwrap()).unwrap(), []);
    }

    #[test]
    fn an_entry_is_made_once_and_again_when_cut_short() {
        let dir = scratch::dir("made-once");
        let times = Cell::new(0);
        let ask = || {
            let make = || {
                times.set(times.get() + 1);
                Ok(vec![1, 2, 3])
            };
            kept(&dir, "a", make).unwrap()
        };
        assert_eq!([ask(), ask()], [[1, 2, 3]; 2]);
        assert_eq!(times.get(), 1);
        let file = dir.join("a");
        let whole = std::fs::read(&file).unwrap();
        for cut in [0, SUM - 1, SUM, whole.len() - 1] {
            let before = times.get();
            std::fs::write(&file, &whole[..cut]).unwrap();
            assert_eq!(ask(), [1, 2, 3]);
            assert_eq!(times.get(), before + 1, "cut to {cut}");
        }
    }

    #[test]
    fn a_failure_keeps_nothing() {
        let dir = scratch::dir("made-once-failed");
        assert!(kept(&dir, "a", || anyhow::bail!("no")).is_err());
        assert_eq!(kept(&dir, "a", || Ok(vec![1])).unwrap(), [1]);
    }

    #[test]
    fn no_two_lists_share_a_name() {
        let of = |parts: &[&[u8]]| name(parts);
        assert_ne!(of(&[b"ab", b"c"]), of(&[b"a", b"bc"]));
        assert_ne!(of(&[b"a"]), of(&[b"a", b""]));
    }

    #[test]
    fn whatever_is_made_says_what_it_read() {
        let read = |path: &str| match path {
            "none" => anyhow::bail!("no {path}"),
            _ => Ok(path.as_bytes().to_vec()),
        };
        let make = |read: &dyn Fn(&str) -> Result<Vec<u8>>| {
            let lost = read("none").is_err();
            Ok((lost, [read("b")?, read("a")?, read("b")?].concat()))
        };
        let (made, paths) = traced(&read, make).unwrap();
        assert_eq!(made, (true, b"bab".to_vec()));
        assert_eq!(paths, ["none", "b", "a"]);
    }

    #[test]
    fn the_entries_used_longest_ago_go_first() {
        let dir = scratch::dir("made-once-pruned");
        std::fs::create_dir_all(&dir).unwrap();
        for (age, name) in [(30, "old"), (10, "new"), (20, "middle")] {
            std::fs::write(dir.join(name), [0; 10]).unwrap();
            let file = File::options().write(true).open(dir.join(name)).unwrap();
            let at = SystemTime::now() - Duration::from_secs(age);
            file.set_modified(at).unwrap();
        }
        let left = || ["old", "middle", "new"].map(|n| dir.join(n).exists());
        prune(&dir, 30);
        assert_eq!(left(), [true; 3]);
        prune(&dir, 25);
        assert_eq!(left(), [false, true, true]);
        prune(&dir, 10);
        assert_eq!(left(), [false, false, true]);
    }
}

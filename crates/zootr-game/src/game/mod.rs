//! The game dump: a `.nup` or a folder with one as `oot.nup`, extracted into a
//! cache on first use, or an already extracted romfs folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{Context, Result, anyhow, bail};
use nup_format::{Node, Nup};
use ounce_formats::murmur3;
use ounce_romfs::{Romfs, files_with_suffix};

use crate::plain::Plain;
use crate::platform::{Folder, user_dir};
use crate::progress::{Run, Step};

#[cfg(any(test, feature = "fixture"))]
mod dev;
mod release;
pub mod version;
#[cfg(any(test, feature = "fixture"))]
pub use dev::*;
pub use oot_dump::{SAVED, TITLE, UPDATE, nup_at};
#[cfg(any(test, feature = "fixture"))]
pub use release::dumped_main;
pub use release::{Release, main_image, main_nso};

/// The base package, the game as it came out: 1.0.0, read for a dump
/// without an update. Its romfs stamps its files `Product.100`.
pub const BASE: u32 = 65536;
/// The pause menu's table: each page's slots, their items, and the ages
/// that use them. Equipment for both ages edits it, and the trade slot's
/// tests check it.
pub const POUCH_TABLE: &str = "UI/Pouch/PouchTable/PouchTable.game__ui__PouchTable.bgyml";

/// The folders the cache holds whole, under the romfs root: what a seed
/// walks, or reads most of. [`Romfs`] reads any other file from the `.nup`.
pub const SUBTREES: [&str; 9] = [
    "Banc",            // actor placement: chests, pots, freestanding items
    "GameData",        // save flag table
    "Pack",            // actor packs and the zstd dictionaries
    "System/Resource", // RESTBL
    "Mals",            // message text
    "Event/EventFlow", // cutscenes and NPC gifts
    "Logic",           // logic graphs: what makes a chest appear or unlock
    "RSDB",            // per-actor tables, for the actors shopsanity adds
    "Sequence",        // menu graphs: the flags a menu reads, like the tapestry's
];

/// Overrides where extracted dumps are cached.
const ENV: &str = "ZOOTR_CACHE";

/// Where extracted dumps and what's built from them are cached.
pub fn cache() -> Result<PathBuf> {
    match std::env::var_os(ENV) {
        Some(p) => Ok(p.into()),
        None => user_dir(Folder::Cache, ENV),
    }
}

/// Why a dump can't be read, each with one sentence a player can act on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadDump {
    /// No file at the path.
    Missing,
    /// Not a `.nup`, or a damaged one.
    NotAPackage,
    /// A package of something else.
    NotTheGame,
    /// The game without the update zootr reads, or with another.
    NoUpdate,
}

impl BadDump {
    /// What the player reads.
    pub const fn words(self) -> &'static str {
        match self {
            Self::Missing => "There's no file at that path. Check it, or choose the file again",
            Self::NotAPackage => {
                "That file isn't a game package, or it's damaged. Choose the .nup of your copy of the game"
            }
            Self::NotTheGame => {
                "That isn't Ocarina of Time. Choose the .nup of your copy of the game, or a folder of its extracted romfs"
            }
            Self::NoUpdate => "That dump doesn't include the 1.1.1 update. Choose one that does",
        }
    }

    /// `raw`, the developer's account, under this kind's words.
    fn with(self, raw: anyhow::Error) -> anyhow::Error {
        raw.context(Plain(self.words().into()))
    }
}

/// The romfs of `release`, or of the dump's build: the 1.1.1 update's if
/// the dump has it, else the base's. Each package's romfs is complete on
/// its own, so one is read, never the two layered. A dump with another
/// update runs that update's code, which no table here fits, so it's
/// refused rather than read as 1.0.0.
fn romfs(nup: &Nup, release: Option<Release>) -> Result<(nup_format::Dir, Release)> {
    let packages = nup.packages();
    let romfs_of = |r: Release| {
        let (title, version) = r.package();
        (nup.find_package(title, version))
            .and_then(|p| p.romfs)
            .map(|d| (d, r))
    };
    let update = packages.iter().any(|p| p.title_id == TITLE | 0x800);
    let found = match release {
        Some(r) => romfs_of(r),
        None => romfs_of(Release::V111).or_else(|| romfs_of(Release::V100).filter(|_| !update)),
    };
    if let Some(found) = found {
        return Ok(found);
    }
    let ours = packages.iter().any(|p| p.title_id & !0x800 == TITLE);
    let kind = if ours {
        BadDump::NoUpdate
    } else {
        BadDump::NotTheGame
    };
    let want = release.map_or("1.1.1 update", |r| r.name());
    Err(kind.with(anyhow!(
        "this dump has no {want} of Ocarina of Time (the 1.1.1 update is title {:016X}, version {UPDATE})",
        TITLE | 0x800
    )))
}

/// A `.nup` as it was opened: its path, size and when it was written.
type Opened = (PathBuf, u64, Option<std::time::SystemTime>);

/// An open `.nup`, with each release's romfs listed once a read walks it.
struct Dump {
    nup: Arc<Nup>,
    files: [OnceLock<Vec<(String, nup_format::File)>>; 2],
}

impl std::ops::Deref for Dump {
    type Target = Nup;

    fn deref(&self) -> &Nup {
        &self.nup
    }
}

impl Dump {
    /// Every file of `release`'s romfs by its path, in the order a walk
    /// meets them: a level reads a dozen files or more by a piece of
    /// their path, and walking the package's tree for each took 20 ms a
    /// file.
    fn files(&self, release: Release) -> Result<&[(String, nup_format::File)]> {
        let kept = &self.files[release as usize];
        if kept.get().is_none() {
            let (romfs, _) = romfs(&self.nup, Some(release))?;
            _ = kept.set(self.nup.files(romfs)?);
        }
        Ok(kept.get().map_or(&[], Vec::as_slice))
    }
}

/// The `.nup` opened last, kept while its file stays as it was: opening
/// one reads and hashes its whole table of contents, 0.1 s for the game's,
/// and a level reads a dozen files or more, each by its own open.
static OPENED: Mutex<Option<(Opened, Arc<Dump>)>> = Mutex::new(None);

fn open(path: &Path) -> Result<Arc<Dump>> {
    let path = &nup_at(path);
    let key = fs::metadata(path)
        .ok()
        .map(|m| (path.to_owned(), m.len(), m.modified().ok()));
    let kept = || crate::lock(&OPENED);
    if let Some((opened, dump)) = &*kept()
        && Some(opened) == key.as_ref()
    {
        return Ok(dump.clone());
    }
    let dump = Arc::new(Dump {
        nup: Arc::new(open_anew(path)?),
        files: Default::default(),
    });
    if let Some(key) = key {
        *kept() = Some((key, dump.clone()));
    }
    Ok(dump)
}

fn open_anew(path: &Path) -> Result<Nup> {
    Nup::open(path).map_err(|e| {
        let kind = match &e {
            _ if !path.exists() => Some(BadDump::Missing),
            nup_format::Error::Io(io) if io.kind() != std::io::ErrorKind::UnexpectedEof => None,
            _ => Some(BadDump::NotAPackage),
        };
        let raw = anyhow::Error::from(e).context(format!("opening {}", path.display()));
        match kind {
            Some(kind) => kind.with(raw),
            None => raw,
        }
    })
}

/// Whether the dump `path` is a romfs already extracted: a folder with no
/// `oot.nup` in it.
pub fn is_romfs(path: &Path) -> bool {
    nup_at(path).is_dir()
}

/// The romfs folder for `path`: a folder as is, a `.nup` extracted into the
/// cache first, `release`'s or the dump's build's (see [`romfs`]).
pub fn folder(path: &Path, release: Option<Release>, run: &Run) -> Result<PathBuf> {
    if is_romfs(path) {
        if !path.join("Pack").is_dir() {
            let raw = anyhow!("{} has no Pack folder", path.display());
            return Err(BadDump::NotTheGame.with(raw));
        }
        run.detail("a folder");
        return Ok(path.into());
    }
    Ok(extract(path, release, &cache()?.join("romfs"), run)?.0)
}

/// The dump at `path` opened, as [`folder`] finds it. Its build is
/// [`Release::of`] the romfs. The first time, a `.nup` is extracted into the
/// user's cache folder, or the one `ZOOTR_CACHE` names: about 640 MB.
pub fn prepare(path: &Path, release: Option<Release>, run: &Run) -> Result<Romfs> {
    run.step(Step::Dump)?;
    let romfs = match is_romfs(path) {
        true => Romfs::open(folder(path, release, run)?)?,
        false => {
            let (out, nup, dir) = extract(path, release, &cache()?.join("romfs"), run)?;
            Romfs::open(out)?.over(nup, dir)
        }
    };
    crate::known::names_from(&romfs);
    Ok(romfs)
}

/// Extract into `<cache>/<uuid>` (`<uuid>-v65536` for 1.0.0) each subtree
/// an earlier run didn't finish, so a cache from before a subtree was
/// added gains it. Builds in `<uuid>.part` so an interrupted run never
/// looks finished, and a stop lands between subtrees. `<uuid>.lock` is held
/// the while, so a second caller, in this process or another, waits and
/// reuses the result. A finished cache takes no lock: it may be in a folder
/// that can only be read. Gives the folder, and the package and romfs it
/// came from.
fn extract(
    path: &Path,
    release: Option<Release>,
    cache: &Path,
    run: &Run,
) -> Result<(PathBuf, Arc<Nup>, nup_format::Dir)> {
    let nup = open(path)?;
    let (romfs, release) = romfs(&nup, release)?;
    let uuid = uuid(&nup);
    let out = match release {
        Release::V111 => cache.join(&uuid),
        Release::V100 => cache.join(format!("{uuid}-v{BASE}")),
    };
    let missing = || {
        let gone = |sub: &&str| !out.join(sub).exists();
        SUBTREES.into_iter().filter(gone).collect::<Vec<_>>()
    };
    if !missing().is_empty() {
        let lock = out.with_extension("lock");
        let _lock =
            crate::durable::hold(&lock).with_context(|| format!("locking {}", lock.display()))?;
        // Another process may have finished it during the wait.
        let missing = missing();
        if !missing.is_empty() {
            extract_missing(&nup, romfs, release, &out, &missing, run)?;
        }
    } else {
        run.detail("cached");
    }
    Ok((out, nup.nup.clone(), romfs))
}

/// Extract each of `missing` into `out`, through `<out>.part`.
fn extract_missing(
    nup: &Nup,
    romfs: nup_format::Dir,
    release: Release,
    out: &Path,
    missing: &[&str],
    run: &Run,
) -> Result<()> {
    let part = out.with_extension("part");
    if part.exists() {
        fs::remove_dir_all(&part)?;
    }
    for (i, sub) in missing.iter().enumerate() {
        run.detail(format!("extracting {sub} ({} of {})", i + 1, missing.len()));
        run.check()?;
        let dest = part.join(sub);
        let extracting = || format!("extracting romfs/{sub}");
        let Some(Node::Dir(dir)) = nup.find(romfs, sub) else {
            bail!("the {} romfs has no {sub}", release.name());
        };
        nup.extract(dir, &dest).with_context(extracting)?;
    }
    for sub in missing {
        let dest = out.join(sub);
        fs::create_dir_all(dest.parent().context("no parent")?)?;
        crate::durable::rename(&part.join(sub), &dest)?;
    }
    fs::remove_dir_all(&part)?;
    Ok(())
}

/// A cache folder for what's built from the dump at `path`, named so a
/// different dump gets its own ([`dump_id`]).
pub fn cached(path: &Path, what: &str) -> Result<PathBuf> {
    Ok(cache()?.join(what).join(dump_id(path)?))
}

/// What names the dump at `path` in the cache: the `.nup`'s uuid, which
/// its packages' ids, versions and kinds make, so a dump of another
/// version gets another. A folder dump is named by its path.
pub fn dump_id(path: &Path) -> Result<String> {
    Ok(match is_romfs(path) {
        true => format!("{:08x}", murmur3(path.to_string_lossy().as_bytes())),
        false => uuid(&*open(path)?),
    })
}

/// `nup`'s uuid, in hex.
fn uuid(nup: &Nup) -> String {
    ounce_formats::hex(&nup.uuid())
}

/// Every file in the dump's romfs whose path contains `pattern`, read
/// straight from the `.nup`, so files outside [`SUBTREES`] are reachable.
/// `romfs` is the one [`prepare`] gave for `path`, whose release is read.
pub fn search(romfs: &Romfs, path: &Path, pattern: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let mut found = Vec::new();
    each(romfs, path, pattern, |rel, data| {
        found.push((rel, data));
        Ok(())
    })?;
    Ok(found)
}

/// The one file in the dump whose path contains `path`, decompressed, or
/// `None` without one.
pub fn dump_file(romfs: &Romfs, game: &Path, path: &str) -> Result<Option<Vec<u8>>> {
    match &search(romfs, game, path)?[..] {
        [] => Ok(None),
        [(path, data)] => romfs.dicts().decompress(path, data).map(Some),
        found => bail!("{} files match {path}", found.len()),
    }
}

/// [`search`], handing each file to `f` as it's read instead of keeping
/// them all.
pub fn each(
    romfs: &Romfs,
    path: &Path,
    pattern: &str,
    f: impl FnMut(String, Vec<u8>) -> Result<()>,
) -> Result<()> {
    // The pattern is made ready once for every path it's looked for in.
    let pattern = memchr::memmem::Finder::new(pattern);
    each_where(romfs, path, |p| pattern.find(p.as_bytes()).is_some(), f)
}

/// [`each_where`], opening archives: a SARC hands over each member as
/// `ARCHIVE/MEMBER` with `true`, any other file itself with `false`.
pub fn unpacked_where(
    romfs: &Romfs,
    path: &Path,
    keep: impl Fn(&str) -> bool,
    mut f: impl FnMut(&str, &[u8], bool) -> Result<()>,
) -> Result<()> {
    each_where(romfs, path, keep, |rel, data| {
        let data = romfs.dicts().decompress(&rel, &data)?;
        match roead::sarc::Sarc::new(&data) {
            Ok(sarc) => {
                for file in sarc.files() {
                    if let Some(name) = file.name() {
                        f(&format!("{rel}/{name}"), file.data(), true)?;
                    }
                }
                Ok(())
            }
            Err(_) => f(&rel, &data, false),
        }
    })
}

/// [`each`] for the files whose path `keep` takes, so one walk of the
/// `.nup` reads many named files.
pub fn each_where(
    romfs: &Romfs,
    path: &Path,
    keep: impl Fn(&str) -> bool,
    mut f: impl FnMut(String, Vec<u8>) -> Result<()>,
) -> Result<()> {
    if is_romfs(path) {
        for file in files_with_suffix(path, "")? {
            let rel = file
                .strip_prefix(path)?
                .to_string_lossy()
                .replace('\\', "/");
            if keep(&rel) {
                f(rel, fs::read(&file)?)?;
            }
        }
        return Ok(());
    }
    let dump = open(path)?;
    for (rel, file) in dump.files(Release::of(romfs.root()))? {
        if keep(rel) {
            f(rel.clone(), dump.read(*file)?)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use nup_format::fixture::{Package, build};

    use super::*;

    fn scratch(name: &str) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-game-{name}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The folder [`extract`] gives.
    fn extracted(path: &Path, release: Option<Release>, cache: &Path) -> Result<PathBuf> {
        Ok(extract(path, release, cache, &Run::silent())?.0)
    }

    /// A dump of `packages` in a fresh folder: the folder, the dump's path
    /// and where to cache it.
    fn written(name: &str, packages: &[Package]) -> (scratch::Scratch, PathBuf, PathBuf) {
        let dir = scratch(name);
        let path = dir.join("oot.nup");
        fs::write(&path, build(packages)).unwrap();
        let cache = dir.join("cache");
        (dir, path, cache)
    }

    /// [`SUBTREES`] as a package holds them, a file of `data` in each.
    fn subtrees(data: &[u8]) -> Vec<(String, &[u8])> {
        let file = |sub: &&str| (format!("romfs/{sub}/new.bin"), data);
        SUBTREES.iter().map(file).collect()
    }

    /// A dump with a base and an update.
    fn dump(name: &str, version: u32) -> (scratch::Scratch, PathBuf, PathBuf) {
        let mut update = subtrees(b"update");
        update.push(("romfs/Movie/skip.bin".into(), b"not read"));
        let update: Vec<(&str, &[u8])> = update.iter().map(|(p, d)| (p.as_str(), *d)).collect();
        let base: &[(&str, &[u8])] = &[
            ("romfs/Banc/new.bin", b"base"),
            ("romfs/Banc/old.Product.100.bin", b"base"),
        ];
        let packages = [
            Package {
                kind: 0,
                version: 0,
                title_id: TITLE,
                files: base,
            },
            Package {
                kind: 1,
                version,
                title_id: TITLE | 0x800,
                files: &update,
            },
        ];
        written(name, &packages)
    }

    /// The dev dump's romfs of each release holds every subtree a seed for
    /// it reads: one missing stops every seed for that release.
    #[test]
    fn each_release_holds_every_subtree() {
        let path = Path::new(DEV_DUMP);
        if !path.exists() {
            return;
        }
        let nup = open(path).unwrap();
        for release in [Release::V100, Release::V111] {
            let (romfs, _) = romfs(&nup, Some(release)).unwrap();
            for sub in SUBTREES {
                assert!(nup.find(romfs, sub).is_some(), "{}: {sub}", release.name());
            }
        }
    }

    /// A walk of the dump reads the romfs's own release: a 1.0.0 game gets
    /// none of the 1.1.1 update's files.
    #[test]
    fn a_walk_of_the_dump_takes_the_romfs_s_release() {
        let Some(romfs) = dev_dump_of(Release::V100) else {
            return;
        };
        let dump = Path::new(DEV_DUMP);
        for dump in [dump, dump.parent().unwrap()] {
            let found = search(&romfs, dump, "GameData/GameDataList.").unwrap();
            let paths: Vec<&str> = found.iter().map(|(p, _)| &**p).collect();
            assert!(
                !paths.is_empty() && paths.iter().all(|p| p.contains(".Product.100.")),
                "{paths:?}"
            );
        }
    }

    #[test]
    fn extracts_the_update_subtrees_only() {
        let (_dir, path, cache) = dump("update", UPDATE);
        let out = extracted(&path, None, &cache).unwrap();
        for sub in SUBTREES {
            assert_eq!(fs::read(out.join(sub).join("new.bin")).unwrap(), b"update");
        }
        assert!(!out.join("Banc/old.Product.100.bin").exists());
        assert!(!out.join("Movie").exists());
        assert_eq!(Release::of(&out), Release::V111);
    }

    #[test]
    fn a_folder_with_a_dump_in_it_is_that_dump() {
        let (dir, path, cache) = dump("folder", UPDATE);
        let out = extracted(&path, None, &cache).unwrap();
        assert_eq!(extracted(&dir, None, &cache).unwrap(), out);
        assert_eq!(dump_id(&dir).unwrap(), dump_id(&path).unwrap());

        // Both stop at the dump's version, before anything is extracted.
        let (dir, ..) = dump("folder-other", UPDATE + 1);
        let run = Run::silent();
        for err in [
            folder(&dir, None, &run).map(drop).unwrap_err(),
            prepare(&dir, None, &run).map(drop).unwrap_err(),
        ] {
            assert!(format!("{err:#}").contains("1.1.1"), "{err:#}");
        }
    }

    #[test]
    fn refuses_other_versions() {
        let (_dir, path, cache) = dump("version", UPDATE + 1);
        let err = extracted(&path, None, &cache).unwrap_err().to_string();
        assert!(err.contains("1.1.1"), "{err}");
        assert!(prepare(&path, None, &Run::silent()).is_err());
    }

    /// The kind of dump problem `path` reads as.
    fn kind(path: &Path) -> Option<&'static str> {
        let e = folder(path, None, &Run::silent()).unwrap_err();
        let plain = crate::plain::split(&e).map(|(p, _)| p.to_owned())?;
        [
            BadDump::Missing,
            BadDump::NotAPackage,
            BadDump::NotTheGame,
            BadDump::NoUpdate,
        ]
        .into_iter()
        .map(BadDump::words)
        .find(|w| *w == plain)
    }

    #[test]
    fn says_why_a_dump_cant_be_read() {
        let dir = scratch("kinds");
        assert_eq!(kind(&dir.join("gone.nup")), Some(BadDump::Missing.words()));

        let junk = dir.join("junk.nup");
        fs::write(&junk, b"not a container at all, just some words").unwrap();
        assert_eq!(kind(&junk), Some(BadDump::NotAPackage.words()));
        fs::write(&junk, b"").unwrap();
        assert_eq!(kind(&junk), Some(BadDump::NotAPackage.words()));

        let other = dir.join("other.nup");
        let files: &[(&str, &[u8])] = &[("romfs/a.bin", b"a")];
        let package = |kind, title_id| Package {
            kind,
            version: UPDATE,
            title_id,
            files,
        };
        fs::write(&other, build(&[package(0, 0x0100_0000_0000_0000)])).unwrap();
        assert_eq!(kind(&other), Some(BadDump::NotTheGame.words()));

        let base = dir.join("base.nup");
        fs::write(&base, build(&[package(0, TITLE)])).unwrap();
        assert_eq!(kind(&base), Some(BadDump::NoUpdate.words()));
        let (_dir, newer, _) = dump("newer", UPDATE + 1);
        assert_eq!(kind(&newer), Some(BadDump::NoUpdate.words()));

        let romfs = dir.join("romfs");
        fs::create_dir_all(&romfs).unwrap();
        assert_eq!(kind(&romfs), Some(BadDump::NotTheGame.words()));
        fs::create_dir_all(romfs.join("Pack")).unwrap();
        assert!(folder(&romfs, None, &Run::silent()).is_ok());
    }

    /// Another process extracting the same dump holds its lock: this one
    /// waits for it rather than clearing that one's partial folder.
    #[test]
    fn an_extraction_waits_for_another_process() {
        let (_dir, path, cache) = dump("wait", UPDATE);
        let out = cache.join(uuid(&open(&path).unwrap()));
        let held = crate::durable::hold(&out.with_extension("lock")).unwrap();
        std::thread::scope(|s| {
            let other = s.spawn(|| extracted(&path, None, &cache));
            std::thread::sleep(std::time::Duration::from_millis(500));
            assert!(
                !other.is_finished(),
                "extracted while another held the lock"
            );
            drop(held);
            assert_eq!(other.join().unwrap().unwrap(), out);
        });
    }

    #[test]
    fn what_another_process_extracted_during_the_wait_is_kept() {
        let (_dir, path, cache) = dump("waited", UPDATE);
        let out = cache.join(uuid(&open(&path).unwrap()));
        let held = crate::durable::hold(&out.with_extension("lock")).unwrap();
        std::thread::scope(|s| {
            let other = s.spawn(|| extracted(&path, None, &cache));
            std::thread::sleep(std::time::Duration::from_millis(500));
            for sub in SUBTREES {
                fs::create_dir_all(out.join(sub)).unwrap();
            }
            drop(held);
            assert_eq!(other.join().unwrap().unwrap(), out);
        });
        assert!(!out.join("Banc/new.bin").exists(), "extracted again");
    }

    #[test]
    fn a_finished_cache_is_read_without_the_lock() {
        let (_dir, path, cache) = dump("unlocked", UPDATE);
        let out = extracted(&path, None, &cache).unwrap();
        let lock = out.with_extension("lock");
        fs::remove_file(&lock).unwrap();
        assert_eq!(extracted(&path, None, &cache).unwrap(), out);
        assert!(!lock.exists(), "locked with nothing to extract");
    }

    #[test]
    fn reuses_a_finished_cache_and_rebuilds_a_partial_one() {
        let (_dir, path, cache) = dump("cache", UPDATE);
        let out = extracted(&path, None, &cache).unwrap();
        fs::write(out.join("Banc/new.bin"), b"edited").unwrap();
        assert_eq!(extracted(&path, None, &cache).unwrap(), out);
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"edited");

        fs::remove_dir_all(&out).unwrap();
        let part = out.with_extension("part");
        fs::create_dir_all(&part).unwrap();
        fs::write(part.join("junk"), b"").unwrap();
        extracted(&path, None, &cache).unwrap();
        assert!(!part.exists() && !out.join("junk").exists());
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"update");
    }

    /// A dump with a 1.0.0 base, its GameData list stamped `Product.100`,
    /// and with `update` an update too.
    fn base_dump(name: &str, update: bool) -> (scratch::Scratch, PathBuf, PathBuf) {
        let mut base = subtrees(b"base");
        base.push(("romfs/Banc/old.Product.100.bin".into(), b"base"));
        // The GameData list, which tells the build ([`Release::of`]).
        base.push((
            format!("romfs/{}", crate::gamedata::PATH.replace(".110.", ".100.")),
            b"list",
        ));
        let base: Vec<(&str, &[u8])> = base.iter().map(|(p, d)| (p.as_str(), *d)).collect();
        let newer: &[(&str, &[u8])] = &[("romfs/Banc/new.bin", b"update")];
        let mut packages = vec![Package {
            kind: 0,
            version: BASE,
            title_id: TITLE,
            files: &base,
        }];
        if update {
            packages.push(Package {
                kind: 1,
                version: UPDATE,
                title_id: TITLE | 0x800,
                files: newer,
            });
        }
        written(name, &packages)
    }

    #[test]
    fn a_dump_without_an_update_reads_the_base_under_its_own_stamps() {
        let (_dir, path, cache) = base_dump("base-only", false);
        let out = extracted(&path, None, &cache).unwrap();
        assert!(
            out.to_string_lossy().ends_with("-v65536"),
            "{}",
            out.display()
        );
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"base");
        assert!(
            out.join(crate::gamedata::PATH.replace(".110.", ".100."))
                .exists()
        );
        assert!(!out.join(crate::gamedata::PATH).exists());
        assert_eq!(Release::of(&out), Release::V100);
        // Every stamped file found under its own name: nothing to extract again.
        fs::write(out.join("Banc/new.bin"), b"edited").unwrap();
        assert_eq!(extracted(&path, None, &cache).unwrap(), out);
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"edited");
    }

    #[test]
    fn a_dump_with_both_reads_the_update_unless_asked_for_the_base() {
        let (_dir, path, cache) = base_dump("both", true);
        let base = extracted(&path, Some(Release::V100), &cache).unwrap();
        assert_eq!(fs::read(base.join("Banc/new.bin")).unwrap(), b"base");
        assert_eq!(Release::of(&base), Release::V100);
        let err = extracted(&path, None, &cache).unwrap_err();
        // The fixture's update holds one file, so the update is what it read.
        assert!(format!("{err:#}").contains("1.1.1 romfs has no"), "{err:#}");
        let (_dir, only, cache) = base_dump("base-asked", false);
        let err = extracted(&only, Some(Release::V111), &cache).unwrap_err();
        assert!(format!("{err:#}").contains("1.1.1"), "{err:#}");
    }

    #[test]
    fn fills_in_a_subtree_an_older_cache_lacks() {
        let (_dir, path, cache) = dump("stale", UPDATE);
        let out = extracted(&path, None, &cache).unwrap();
        fs::write(out.join("Banc/new.bin"), b"edited").unwrap();
        fs::remove_dir_all(out.join("Logic")).unwrap();
        assert_eq!(extracted(&path, None, &cache).unwrap(), out);
        assert_eq!(fs::read(out.join("Logic/new.bin")).unwrap(), b"update");
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"edited");
    }
}

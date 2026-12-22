//! The game dump: a `.nup`, extracted into a cache on first use, or an
//! already extracted romfs folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{Context, Result, anyhow, bail};
use nup_format::{Kind, Node, Nup};
use ounce_formats::murmur3;
use ounce_romfs::{Romfs, files_with_suffix};

use crate::plain::Plain;
use crate::platform::{Folder, user_dir};
use crate::progress::{Run, Step};

mod release;
pub mod version;
#[cfg(any(test, feature = "fixture"))]
pub use release::dumped_main;
pub use release::{Release, main_image, main_nso};

/// Ocarina of Time's base title. Its update is `TITLE | 0x800`.
pub const TITLE: u64 = 0x0400_4860_24DE_C000;
/// The 1.1.1 update, the only update zootr reads. Its romfs names its
/// resource size table `Product.111`.
pub const UPDATE: u32 = 131072;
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

/// Held while extracting, so a second caller waits and reuses the result.
static EXTRACTING: Mutex<()> = Mutex::new(());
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
    Missing,
    NotAPackage,
    NotTheGame,
    NoUpdate,
}

impl BadDump {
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
        let kind = if r == Release::V111 {
            Kind::Update
        } else {
            Kind::Base
        };
        (packages.iter())
            .find(|p| p.kind == kind && p.title_id == title && p.version == version)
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

/// An open `.nup`, with its romfs's files listed once a read walks them.
struct Dump {
    nup: Arc<Nup>,
    files: OnceLock<Vec<(String, nup_format::File)>>,
}

impl std::ops::Deref for Dump {
    type Target = Nup;

    fn deref(&self) -> &Nup {
        &self.nup
    }
}

impl Dump {
    /// Every file of its romfs by its path, in the order [`list`] meets
    /// them: a level reads a dozen files or more by a piece of their
    /// path, and walking the package's tree for each took 20 ms a file.
    fn files(&self) -> Result<&[(String, nup_format::File)]> {
        if self.files.get().is_none() {
            let mut found = vec![];
            list(&self.nup, romfs(&self.nup, None)?.0, "", &mut found);
            _ = self.files.set(found);
        }
        Ok(self.files.get().map_or(&[], Vec::as_slice))
    }
}

/// Every file under `dir`, whose path is `at`, onto `found`.
fn list(nup: &Nup, dir: nup_format::Dir, at: &str, found: &mut Vec<(String, nup_format::File)>) {
    for node in nup.children(dir) {
        let path = format!("{at}{}", nup.name(node));
        match node {
            Node::Dir(d) => list(nup, d, &format!("{path}/"), found),
            Node::File(file) => found.push((path, file)),
        }
    }
}

/// The `.nup` opened last, kept while its file stays as it was: opening
/// one reads and hashes its whole table of contents, 0.1 s for the game's,
/// and a level reads a dozen files or more, each by its own open.
static OPENED: Mutex<Option<(Opened, Arc<Dump>)>> = Mutex::new(None);

fn open(path: &Path) -> Result<Arc<Dump>> {
    let key = fs::metadata(path)
        .ok()
        .map(|m| (path.to_owned(), m.len(), m.modified().ok()));
    let kept = || OPENED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((opened, dump)) = &*kept()
        && Some(opened) == key.as_ref()
    {
        return Ok(dump.clone());
    }
    let dump = Arc::new(Dump {
        nup: Arc::new(open_anew(path)?),
        files: OnceLock::new(),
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

/// The romfs folder for `path`: a folder as is, a `.nup` extracted into the
/// cache first, `release`'s or the dump's build's (see [`romfs`]).
pub fn folder(path: &Path, release: Option<Release>, run: &Run) -> Result<PathBuf> {
    if path.is_dir() {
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
/// [`Release::of`] the romfs.
pub fn prepare(path: &Path, release: Option<Release>, run: &Run) -> Result<Romfs> {
    run.step(Step::Dump)?;
    let romfs = match path.is_dir() {
        true => Romfs::open(folder(path, release, run)?)?,
        false => {
            let (out, nup, dir) = extract(path, release, &cache()?.join("romfs"), run)?;
            Romfs::open(out)?.over(nup, dir)
        }
    };
    crate::known::found(&romfs);
    Ok(romfs)
}

/// Extract into `<cache>/<uuid>` (`<uuid>-v65536` for 1.0.0) each subtree
/// an earlier run didn't finish, so a cache from before a subtree was
/// added gains it. Builds in `<uuid>.part` so an interrupted run never
/// looks finished, and a stop lands between subtrees. Gives the folder, and
/// the package and romfs it came from.
fn extract(
    path: &Path,
    release: Option<Release>,
    cache: &Path,
    run: &Run,
) -> Result<(PathBuf, Arc<Nup>, nup_format::Dir)> {
    let nup = open(path)?;
    let (romfs, release) = romfs(&nup, release)?;
    let uuid: String = nup.uuid().iter().map(|b| format!("{b:02x}")).collect();
    let out = match release {
        Release::V111 => cache.join(&uuid),
        Release::V100 => cache.join(format!("{uuid}-v{BASE}")),
    };
    let _lock = EXTRACTING.lock().unwrap_or_else(|e| e.into_inner());
    let missing: Vec<&str> = (SUBTREES.into_iter())
        .filter(|sub| !out.join(sub).exists())
        .collect();
    if missing.is_empty() {
        run.detail("cached");
    } else {
        extract_missing(&nup, romfs, release, &out, &missing, run)?;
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
        fs::rename(part.join(sub), dest)?;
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
    Ok(match path.is_dir() {
        true => format!("{:08x}", murmur3(path.to_string_lossy().as_bytes())),
        false => (open(path)?.uuid().iter())
            .map(|b| format!("{b:02x}"))
            .collect(),
    })
}

/// Every file in the dump's romfs whose path contains `pattern`, read
/// straight from the `.nup`, so files outside [`SUBTREES`] are reachable.
pub fn search(path: &Path, pattern: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let mut found = Vec::new();
    each(path, pattern, |rel, data| {
        found.push((rel, data));
        Ok(())
    })?;
    Ok(found)
}

/// The one file in the dump whose path contains `path`, decompressed, or
/// `None` without one.
pub fn dump_file(romfs: &Romfs, game: &Path, path: &str) -> Result<Option<Vec<u8>>> {
    match &search(game, path)?[..] {
        [] => Ok(None),
        [(path, data)] => romfs.dicts().decompress(path, data).map(Some),
        found => bail!("{} files match {path}", found.len()),
    }
}

/// [`search`], handing each file to `f` as it's read instead of keeping
/// them all.
pub fn each(
    path: &Path,
    pattern: &str,
    f: impl FnMut(String, Vec<u8>) -> Result<()>,
) -> Result<()> {
    // The pattern is made ready once for every path it's looked for in.
    let pattern = memchr::memmem::Finder::new(pattern);
    each_where(path, |p| pattern.find(p.as_bytes()).is_some(), f)
}

/// [`each_where`], opening archives: a SARC hands over each member as
/// `ARCHIVE/MEMBER` with `true`, any other file itself with `false`.
pub fn unpacked_where(
    romfs: &Romfs,
    path: &Path,
    keep: impl Fn(&str) -> bool,
    mut f: impl FnMut(&str, &[u8], bool) -> Result<()>,
) -> Result<()> {
    each_where(path, keep, |rel, data| {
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
    path: &Path,
    keep: impl Fn(&str) -> bool,
    mut f: impl FnMut(String, Vec<u8>) -> Result<()>,
) -> Result<()> {
    if path.is_dir() {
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
    for (rel, file) in dump.files()? {
        if keep(rel) {
            f(rel.clone(), dump.read(*file)?)?;
        }
    }
    Ok(())
}

/// Where tests find the dev dump.
#[cfg(any(test, feature = "fixture"))]
pub const DEV_DUMP: &str = "../../dump/oot.nup";

/// The dev dump's 1.1.1 romfs, or `None` without the dump so tests that
/// need it pass vacuously.
#[cfg(any(test, feature = "fixture"))]
pub fn dev_dump() -> Option<Romfs> {
    dev_dump_of(Release::V111)
}

/// The dev dump's romfs of `release`, or `None` without the dump. Opened
/// once a process: each test gets a clone, which shares it.
#[cfg(any(test, feature = "fixture"))]
pub fn dev_dump_of(release: Release) -> Option<Romfs> {
    use std::sync::OnceLock;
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
#[cfg(any(test, feature = "fixture"))]
pub fn after_merge() -> bool {
    std::env::var_os("ZOOTR_AFTER_MERGE").is_some()
}

/// The file at `rel` a test's [`ModBuilder`](ounce_romfs::ModBuilder)
/// wrote under `dir`, decompressed.
#[cfg(any(test, feature = "fixture"))]
pub fn read_built(romfs: &Romfs, dir: &Path, rel: &str) -> Vec<u8> {
    let raw = std::fs::read(dir.join("romfs").join(rel)).unwrap();
    romfs.dicts().decompress(rel, &raw).unwrap()
}

/// Whether tests run without the dev dump, and so without the game's
/// names. A test that reads a name returns early then, as the dump-backed
/// tests do: the names never live in the repo.
#[cfg(any(test, feature = "fixture"))]
pub fn no_names() -> bool {
    !Path::new(DEV_DUMP).exists()
}

/// Every actor pack holding `file`, sorted by name.
#[cfg(any(test, feature = "fixture"))]
pub fn packs_holding(romfs: &Romfs, file: &str) -> Vec<String> {
    let mut found = crate::flags::pack_actors(romfs).unwrap();
    found.retain(|pack| {
        ounce_romfs::ActorPack::load(romfs, pack).is_ok_and(|p| p.raw(file).is_some())
    });
    found
}

#[cfg(test)]
mod tests {
    use nup_format::fixture::{Package, build};

    use super::*;

    fn scratch(name: &str) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-game-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The folder [`extract`] gives.
    fn extracted(path: &Path, release: Option<Release>, cache: &Path) -> Result<PathBuf> {
        Ok(extract(path, release, cache, &Run::silent())?.0)
    }

    /// A dump with a base and an update, in a fresh folder.
    fn dump(name: &str, version: u32) -> (scratch::Scratch, PathBuf, PathBuf) {
        let mut update: Vec<(String, &[u8])> = SUBTREES
            .iter()
            .map(|s| (format!("romfs/{s}/new.bin"), &b"update"[..]))
            .collect();
        update.push(("romfs/Movie/skip.bin".into(), b"not read"));
        let update: Vec<(&str, &[u8])> = update.iter().map(|(p, d)| (p.as_str(), *d)).collect();
        let base: &[(&str, &[u8])] = &[
            ("romfs/Banc/new.bin", b"base"),
            ("romfs/Banc/old.Product.100.bin", b"base"),
        ];
        let bytes = build(&[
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
        ]);
        let dir = scratch(name);
        let path = dir.join("oot.nup");
        fs::write(&path, bytes).unwrap();
        {
            let cache = dir.join("cache");
            (dir, path, cache)
        }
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
        let mut base: Vec<(String, &[u8])> = SUBTREES
            .iter()
            .map(|s| (format!("romfs/{s}/new.bin"), &b"base"[..]))
            .collect();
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
        let dir = scratch(name);
        let path = dir.join("oot.nup");
        fs::write(&path, build(&packages)).unwrap();
        {
            let cache = dir.join("cache");
            (dir, path, cache)
        }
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

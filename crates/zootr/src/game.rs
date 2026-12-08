//! The game dump: a `.nup`, extracted into a cache on first use, or an
//! already extracted romfs folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{Context, Result, anyhow, bail};
use nup_format::nso::Nso;
use nup_format::{Kind, Node, Nup};
use ounce_formats::{Romfs, files_with_suffix, murmur3, stamped_among};
use serde::{Deserialize, Serialize};

use crate::plain::Plain;
use crate::platform::{Folder, user_dir};
use crate::progress::{Run, Step};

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

/// The single files zootr reads, under the romfs root: what the custom
/// models are made from, the pause menu's table, the effect file the
/// ice traps' look fits to child Link, the animation archives items for
/// both ages lends each Link, and the child's model boots for both ages
/// names, the textures Colors paints, the music table and the layout
/// archives' list. Each once, though features share some.
pub fn files() -> impl Iterator<Item = &'static str> {
    let mut seen = std::collections::HashSet::new();
    crate::medallions::FILES
        .into_iter()
        .chain(crate::key_tints::FILES)
        .chain(crate::bombchu_bags::FILES)
        .chain(crate::magic::meter::FILES)
        .chain([crate::sprites::KOKIRI_WALLET_ICON])
        .chain(crate::power_bracelet::FILES)
        .chain(crate::bronze_scale::FILES)
        .chain(crate::rocs_feather::FILES)
        .chain(crate::silver::items::FILES)
        .chain(crate::foreign::FILES)
        .chain([POUCH_TABLE])
        .chain(crate::ice_traps::FILES)
        .chain(crate::ageless_items::FILES)
        .chain(crate::ageless::files::FILES)
        .chain(crate::marks::FILES)
        .chain(crate::chest_looks::FILES)
        .chain(crate::colors::files())
        .chain([crate::audio::TABLE])
        .chain(crate::znx_menu::FILES)
        .chain(crate::audio::VOICE_FILES.iter().map(String::as_str))
        .filter(move |f| seen.insert(*f))
}

/// What zootr reads, under the romfs root, besides [`files`].
pub const SUBTREES: [&str; 12] = [
    "Banc",                                 // actor placement: chests, pots, freestanding items
    "GameData",                             // save flag table
    "Pack",                                 // actor packs and the zstd dictionaries
    "System/Resource",                      // RESTBL
    "Mals",                                 // message text
    "Event/EventFlow",                      // cutscenes and NPC gifts
    "Logic",                                // logic graphs: what makes a chest appear or unlock
    "RSDB",                                 // per-actor tables, for the actors shopsanity adds
    "Sequence",                 // menu graphs: the flags a menu reads, like the tapestry's
    crate::adult_jabu::FOLIAGE, // the fountain's moss and plants, stripped under adult Jabu
    crate::carpenters::valley::SCHEDULES, // NPC schedules: the carpenters' rescue past the card
    crate::carpenters::valley::CAPTURE_DIR, // map pictures: the valley bridge's
];

/// Overrides where extracted dumps are cached.
const ENV: &str = "ZOOTR_CACHE";

/// Held while extracting, so a second caller waits and reuses the result.
static EXTRACTING: Mutex<()> = Mutex::new(());
/// Each extracted romfs's dump and build, by the folder it went to: how a
/// later step reaches a file the cache left out ([`listing`], [`read_any`]).
static SOURCES: Mutex<std::collections::BTreeMap<PathBuf, (PathBuf, Release)>> =
    Mutex::new(std::collections::BTreeMap::new());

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

/// `rel` as the romfs `dir` in `nup` names it, its version stamp looked up
/// as [`ounce_formats::stamped`] does in a folder.
fn stamped_in(nup: &Nup, dir: nup_format::Dir, rel: &str) -> String {
    if nup.find(dir, rel).is_some() {
        return rel.into();
    }
    let (parent, file) = rel.rsplit_once('/').unwrap_or(("", rel));
    let parent = match parent {
        "" => Some(dir),
        p => match nup.find(dir, p) {
            Some(Node::Dir(d)) => Some(d),
            _ => None,
        },
    };
    let found = parent.and_then(|d| stamped_among(nup.children(d).map(|n| nup.name(n)), file));
    match (found, rel.rsplit_once('/')) {
        (Some(f), Some((p, _))) => format!("{p}/{f}"),
        (Some(f), None) => f.into(),
        (None, _) => rel.into(),
    }
}

/// A `.nup` as it was opened: its path, size and when it was written.
type Opened = (PathBuf, u64, Option<std::time::SystemTime>);

/// An open `.nup`, with its romfs's files listed once a read walks them.
struct Dump {
    nup: Nup,
    files: OnceLock<Vec<(String, nup_format::File)>>,
}

impl std::ops::Deref for Dump {
    type Target = Nup;

    fn deref(&self) -> &Nup {
        &self.nup
    }
}

impl Dump {
    /// Every file of its romfs by its path, in the order [`walk`] meets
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

/// Every file under `dir`, whose path is `at`, onto `found`, as [`walk`]
/// goes.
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
        nup: open_anew(path)?,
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

/// A build of the game: the base package (1.0.0) or the update (1.1.1),
/// each with its own `main` and romfs. Seeds from before a seed kept its
/// build were all made for 1.1.1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Release {
    #[value(name = "1.0.0")]
    #[serde(rename = "1.0.0")]
    V100,
    #[default]
    #[value(name = "1.1.1")]
    #[serde(rename = "1.1.1")]
    V111,
}

impl Release {
    /// The build of the romfs at `root`: 1.0.0's stamps its GameData list
    /// `Product.100`, where 1.1.1's has its own.
    pub fn of(root: &Path) -> Self {
        let list = ounce_formats::stamped(root, crate::gamedata::PATH);
        match list.contains(".Product.100.") {
            true => Self::V100,
            false => Self::V111,
        }
    }

    /// Whether this build's romfs has `file`, one of [`files`]: 1.0.0's
    /// lacks what came with the update.
    pub fn has(self, file: &str) -> bool {
        self == Self::V111 || !crate::colors::UPDATE_ONLY.contains(&file)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::V100 => "1.0.0",
            Self::V111 => "1.1.1",
        }
    }

    /// What a seed made for it should say about it, if anything.
    pub const fn notice(self) -> Option<&'static str> {
        match self {
            Self::V100 => {
                Some("Base game (1.0.0) support is experimental and not verified in game")
            }
            Self::V111 => None,
        }
    }

    /// The package that holds it: title and version.
    pub(crate) const fn package(self) -> (u64, u32) {
        match self {
            Self::V100 => (TITLE, BASE),
            Self::V111 => (TITLE | 0x800, UPDATE),
        }
    }
}

/// `release`'s `exefs/main` as the `.nup` at `path` holds it: an NSO file.
pub fn main_nso(path: &Path, release: Release) -> Result<Vec<u8>> {
    let nup = open(path)?;
    let (title, version) = release.package();
    let name = release.name();
    let exefs = (nup.packages().iter())
        .find(|p| p.title_id == title && p.version == version)
        .and_then(|p| p.exefs)
        .with_context(|| {
            format!("this dump has no {name} exefs (title {title:016X}, version {version})")
        })?;
    match nup.find(exefs, "main") {
        Some(Node::File(main)) => Ok(nup.read(main)?),
        _ => bail!("{name}'s exefs has no main"),
    }
}

/// `release`'s `main` as it lies in memory, and its NSO header.
pub fn main_image(path: &Path, release: Release) -> Result<(Nso, Vec<u8>)> {
    let file = main_nso(path, release)?;
    let nso = Nso::parse(&file)?;
    let image =
        (nso.image(&file)).with_context(|| format!("decoding {}'s main", release.name()))?;
    Ok((nso, image))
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
    extract(path, release, &cache()?.join("romfs"), run)
}

/// The dump at `path` opened, as [`folder`] finds it. Its build is
/// [`Release::of`] the romfs.
pub fn prepare(path: &Path, release: Option<Release>, run: &Run) -> Result<Romfs> {
    run.step(Step::Dump)?;
    let romfs = Romfs::open(folder(path, release, run)?)?;
    crate::known::found(romfs.root());
    Ok(romfs)
}

/// Extract into `<cache>/<uuid>` (`<uuid>-v65536` for 1.0.0) each subtree
/// an earlier run didn't finish, so a cache from before a subtree was
/// added gains it. Builds in `<uuid>.part` so an interrupted run never
/// looks finished, and a stop lands between subtrees. A single file goes
/// under the name the package stamps it with.
fn extract(path: &Path, release: Option<Release>, cache: &Path, run: &Run) -> Result<PathBuf> {
    let nup = open(path)?;
    let (romfs, release) = romfs(&nup, release)?;
    let uuid: String = nup.uuid().iter().map(|b| format!("{b:02x}")).collect();
    let out = match release {
        Release::V111 => cache.join(&uuid),
        Release::V100 => cache.join(format!("{uuid}-v{BASE}")),
    };
    (SOURCES.lock().unwrap_or_else(|e| e.into_inner())).insert(out.clone(), (path.into(), release));
    let _lock = EXTRACTING.lock().unwrap_or_else(|e| e.into_inner());
    let wanted = wanted(&nup, romfs, release);
    let missing: Vec<&str> = (wanted.iter())
        .map(String::as_str)
        .filter(|sub| !out.join(sub).exists())
        .collect();
    let marker = out.join(hashed_marker());
    if missing.is_empty() && marker.exists() {
        run.detail("cached");
        return Ok(out);
    }
    if !missing.is_empty() {
        extract_missing(&nup, romfs, release, &out, &missing, run)?;
    }
    if !marker.exists() {
        run.detail("extracting the files listed by hash");
        extract_hashed(&nup, romfs, &out)?;
        fs::write(&marker, [])?;
    }
    Ok(out)
}

/// Every subtree and single file [`extract`] takes from `release`'s
/// `romfs`, each under the name its package stamps it with.
fn wanted(nup: &Nup, romfs: nup_format::Dir, release: Release) -> Vec<String> {
    (SUBTREES
        .into_iter()
        .chain(files().filter(|f| release.has(f))))
    .map(|sub| stamped_in(nup, romfs, sub))
    .collect()
}

/// The folders holding the files [`hashed`] finds.
const HASHED_UNDER: [&str; 2] = ["Model", "Tex"];

/// The files zootr reads that are listed by their path's
/// [`crate::known::hash`], not by name: lists too long to keep as known
/// consts, which would write game names as text.
fn hashed() -> std::collections::HashSet<u64> {
    crate::fish::FILES.into_iter().collect()
}

/// The file marking a cache that holds every file [`hashed`] lists, named
/// by the list, so a cache from before it changed extracts again.
fn hashed_marker() -> String {
    let mut list: Vec<u64> = hashed().into_iter().collect();
    list.sort_unstable();
    let text: String = list.iter().map(|h| format!("{h:x},")).collect();
    format!(".hashed-{:016x}", crate::known::hash(&text))
}

/// Write each file [`hashed`] lists into `out`, under the name the package
/// gives it, in one walk of [`HASHED_UNDER`]. A walk cut short leaves no
/// marker, so the next one writes every file again.
fn extract_hashed(nup: &Nup, romfs: nup_format::Dir, out: &Path) -> Result<()> {
    let want = hashed();
    for under in HASHED_UNDER {
        let Some(Node::Dir(dir)) = nup.find(romfs, under) else {
            bail!("the romfs has no {under}");
        };
        let keep = |p: &str| want.contains(&crate::known::hash(p));
        walk(nup, dir, &format!("{under}/"), &keep, &mut |rel, data| {
            let dest = out.join(&rel);
            fs::create_dir_all(dest.parent().context("no parent")?)?;
            Ok(fs::write(&dest, data)?)
        })?;
    }
    Ok(())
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
        match nup.find(romfs, sub) {
            Some(Node::Dir(dir)) => {
                nup.extract(dir, &dest).with_context(extracting)?;
            }
            Some(Node::File(file)) => {
                fs::create_dir_all(dest.parent().context("no parent")?)?;
                fs::write(&dest, nup.read(file).with_context(extracting)?)?;
            }
            None => bail!("the {} romfs has no {sub}", release.name()),
        }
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
/// different dump gets its own: the `.nup`'s uuid, or a folder's path.
pub fn cached(path: &Path, what: &str) -> Result<PathBuf> {
    let id = match path.is_dir() {
        true => format!("{:08x}", murmur3(path.to_string_lossy().as_bytes())),
        false => open(path)?
            .uuid()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    };
    Ok(cache()?.join(what).join(id))
}

/// The dump `romfs` was extracted from, opened, with its romfs folder.
/// `None` for a folder dump, which holds every file itself.
fn source(romfs: &Romfs) -> Result<Option<(Arc<Dump>, nup_format::Dir)>> {
    let sources = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
    let Some((path, release)) = sources.get(romfs.root()).cloned() else {
        return Ok(None);
    };
    drop(sources);
    let nup = open(&path)?;
    let (dir, _) = self::romfs(&nup, Some(release))?;
    Ok(Some((nup, dir)))
}

/// The names of the files in the game's `folder`, cached or not.
pub fn listing(romfs: &Romfs, folder: &str) -> Result<Vec<String>> {
    let no_folder = || anyhow!("the game has no folder {folder}");
    let Some((nup, dir)) = source(romfs)? else {
        let names = fs::read_dir(romfs.root().join(folder)).map_err(|_| no_folder())?;
        return Ok(names
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect());
    };
    let Some(Node::Dir(d)) = nup.find(dir, folder) else {
        return Err(no_folder());
    };
    Ok((nup.children(d))
        .filter(|n| matches!(n, Node::File(_)))
        .map(|n| nup.name(n).to_string())
        .collect())
}

/// The game's `rel`, decompressed: from the cache, else from the dump.
pub fn read_any(romfs: &Romfs, rel: &str) -> Result<Vec<u8>> {
    if romfs.root().join(romfs.resolve(rel).as_ref()).exists() {
        return romfs.read(rel);
    }
    let Some((nup, dir)) = source(romfs)? else {
        return romfs.read(rel);
    };
    let Some(Node::File(file)) = nup.find(dir, rel) else {
        bail!("the game has no {rel}");
    };
    romfs.dicts().decompress(rel, &nup.read(file)?)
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

fn walk(
    nup: &Nup,
    dir: nup_format::Dir,
    at: &str,
    keep: &impl Fn(&str) -> bool,
    f: &mut impl FnMut(String, Vec<u8>) -> Result<()>,
) -> Result<()> {
    for node in nup.children(dir) {
        let path = format!("{at}{}", nup.name(node));
        match node {
            Node::Dir(d) => walk(nup, d, &format!("{path}/"), keep, f)?,
            Node::File(file) if keep(&path) => f(path, nup.read(file)?)?,
            Node::File(_) => {}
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
            path.exists()
                .then(|| prepare(path, Some(release), &Run::silent()).unwrap())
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

/// The file at `rel` a test's [`ModBuilder`](ounce_formats::ModBuilder)
/// wrote under `dir`, decompressed.
#[cfg(test)]
pub(crate) fn read_built(romfs: &Romfs, dir: &Path, rel: &str) -> Vec<u8> {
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

/// `release`'s `main` from the dev dump as it lies in memory, decoded
/// once a test run, or `None` without the dump.
#[cfg(test)]
pub(crate) fn dumped_main(release: Release) -> Option<&'static (Nso, Vec<u8>)> {
    use std::sync::OnceLock;
    static MAINS: [OnceLock<(Nso, Vec<u8>)>; 2] = [OnceLock::new(), OnceLock::new()];
    let path = Path::new(DEV_DUMP);
    let read = || main_image(path, release).unwrap();
    path.exists()
        .then(|| MAINS[release as usize].get_or_init(read))
}

/// Every actor pack holding `file`, sorted by name.
#[cfg(test)]
pub(crate) fn packs_holding(romfs: &Romfs, file: &str) -> Vec<String> {
    let mut found = crate::flags::pack_actors(romfs).unwrap();
    found.retain(|pack| {
        ounce_formats::ActorPack::load(romfs, pack).is_ok_and(|p| p.raw(file).is_some())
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

    /// A dump with a base and an update, in a fresh folder.
    fn dump(name: &str, version: u32) -> (scratch::Scratch, PathBuf, PathBuf) {
        let mut update: Vec<(String, &[u8])> = SUBTREES
            .iter()
            .map(|s| (format!("romfs/{s}/new.bin"), &b"update"[..]))
            .chain(files().map(|f| (format!("romfs/{f}"), &b"file"[..])))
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

    /// The dev dump's romfs of each release holds every subtree and file a
    /// seed for it reads: one missing stops every seed for that release.
    #[test]
    fn each_release_holds_every_file_a_seed_reads() {
        let path = Path::new(DEV_DUMP);
        if !path.exists() {
            return;
        }
        let nup = open(path).unwrap();
        for release in [Release::V100, Release::V111] {
            let (romfs, _) = romfs(&nup, Some(release)).unwrap();
            let missing: Vec<String> = (wanted(&nup, romfs, release).into_iter())
                .filter(|sub| nup.find(romfs, sub).is_none())
                .collect();
            assert!(missing.is_empty(), "{} lacks {missing:?}", release.name());
        }
    }

    #[test]
    fn extracts_the_update_subtrees_only() {
        let (_dir, path, cache) = dump("update", UPDATE);
        let out = extract(&path, None, &cache, &Run::silent()).unwrap();
        for sub in SUBTREES {
            assert_eq!(fs::read(out.join(sub).join("new.bin")).unwrap(), b"update");
        }
        for file in files() {
            assert_eq!(fs::read(out.join(file)).unwrap(), b"file");
        }
        assert!(!out.join("Banc/old.Product.100.bin").exists());
        assert!(!out.join("Movie").exists());
        assert_eq!(Release::of(&out), Release::V111);
    }

    #[test]
    fn refuses_other_versions() {
        let (_dir, path, cache) = dump("version", UPDATE + 1);
        let err = extract(&path, None, &cache, &Run::silent())
            .unwrap_err()
            .to_string();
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
        let out = extract(&path, None, &cache, &Run::silent()).unwrap();
        fs::write(out.join("Banc/new.bin"), b"edited").unwrap();
        assert_eq!(extract(&path, None, &cache, &Run::silent()).unwrap(), out);
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"edited");

        fs::remove_dir_all(&out).unwrap();
        let part = out.with_extension("part");
        fs::create_dir_all(&part).unwrap();
        fs::write(part.join("junk"), b"").unwrap();
        extract(&path, None, &cache, &Run::silent()).unwrap();
        assert!(!part.exists() && !out.join("junk").exists());
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"update");
    }

    /// A dump with a 1.0.0 base, its single files stamped `Product.100`,
    /// and with `update` an update too.
    fn base_dump(name: &str, update: bool) -> (scratch::Scratch, PathBuf, PathBuf) {
        let stamp = |f: &str| {
            f.replace(".Product.110.", ".Product.100.")
                .replace(".Product.111.", ".Product.100.")
        };
        let mut base: Vec<(String, &[u8])> = SUBTREES
            .iter()
            .map(|s| (format!("romfs/{s}/new.bin"), &b"base"[..]))
            .chain(files().map(|f| (format!("romfs/{}", stamp(f)), &b"file"[..])))
            .collect();
        base.push(("romfs/Banc/old.Product.100.bin".into(), b"base"));
        // The GameData list, which tells the build ([`Release::of`]).
        base.push((format!("romfs/{}", stamp(crate::gamedata::PATH)), b"list"));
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
        let out = extract(&path, None, &cache, &Run::silent()).unwrap();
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
        assert_eq!(extract(&path, None, &cache, &Run::silent()).unwrap(), out);
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"edited");
    }

    #[test]
    fn a_dump_with_both_reads_the_update_unless_asked_for_the_base() {
        let (_dir, path, cache) = base_dump("both", true);
        let base = extract(&path, Some(Release::V100), &cache, &Run::silent()).unwrap();
        assert_eq!(fs::read(base.join("Banc/new.bin")).unwrap(), b"base");
        assert_eq!(Release::of(&base), Release::V100);
        let err = extract(&path, None, &cache, &Run::silent()).unwrap_err();
        // The fixture's update holds one file, so the update is what it read.
        assert!(format!("{err:#}").contains("1.1.1 romfs has no"), "{err:#}");
        let (_dir, only, cache) = base_dump("base-asked", false);
        let err = extract(&only, Some(Release::V111), &cache, &Run::silent()).unwrap_err();
        assert!(format!("{err:#}").contains("1.1.1"), "{err:#}");
    }

    #[test]
    fn fills_in_a_subtree_an_older_cache_lacks() {
        let (_dir, path, cache) = dump("stale", UPDATE);
        let out = extract(&path, None, &cache, &Run::silent()).unwrap();
        fs::write(out.join("Banc/new.bin"), b"edited").unwrap();
        fs::remove_dir_all(out.join("Logic")).unwrap();
        assert_eq!(extract(&path, None, &cache, &Run::silent()).unwrap(), out);
        assert_eq!(fs::read(out.join("Logic/new.bin")).unwrap(), b"update");
        assert_eq!(fs::read(out.join("Banc/new.bin")).unwrap(), b"edited");
    }

    /// The GNU build ID note's header: name size 4, ID size 20, type 3,
    /// "GNU". The linker puts the ID the NSO header names after it.
    const NOTE: [u8; 16] = [4, 0, 0, 0, 20, 0, 0, 0, 3, 0, 0, 0, b'G', b'N', b'U', 0];

    #[test]
    fn each_release_names_its_build_id_and_carries_it() {
        for release in [Release::V100, Release::V111] {
            let id = &crate::patch::Hook::of(release).id[..20];
            let Some((nso, image)) = dumped_main(release) else {
                return;
            };
            assert_eq!(nso.build_id[..20], *id, "{}", release.name());
            assert!(nso.build_id[20..].iter().all(|&b| b == 0));
            let note = image.windows(16).position(|w| w == NOTE).unwrap() + 16;
            assert_eq!(image[note..note + 20], *id, "{}", release.name());
        }
    }

    #[test]
    fn the_item_add_starts_with_a_pacibsp_in_each_release() {
        // 1.0.0's is sloperinaGZ's, from its per-build table.
        let adds = [
            (Release::V111, zootr_hook::OFFSETS.entries.granted),
            (Release::V100, 0x113_78f0),
        ];
        for (release, at) in adds {
            let Some((_, image)) = dumped_main(release) else {
                return;
            };
            let word = u32::from_le_bytes(image[at as usize..][..4].try_into().unwrap());
            assert_eq!(word, 0xd503_237f, "{}", release.name());
        }
    }

    #[test]
    fn mod0_and_bss_lie_where_each_release_puts_them() {
        // 1.1.1's from our notes on `main`, 1.0.0's MOD0 from sloperinaGZ.
        for (release, at) in [(Release::V111, 0x3c4_705c), (Release::V100, 0x3be_705c)] {
            let Some((nso, image)) = dumped_main(release) else {
                return;
            };
            assert_eq!(nso.mod0(image).unwrap(), at, "{}", release.name());
        }
        let Some((nso, image)) = dumped_main(Release::V111) else {
            return;
        };
        // MOD0's fourth word: how far past it bss ends.
        let mod0 = nso.mod0(image).unwrap() as usize;
        let to_end = i32::from_le_bytes(image[mod0 + 12..][..4].try_into().unwrap());
        assert_eq!(mod0 as i64 + i64::from(to_end), 0x4e9_a4c8);
    }
}

//! The game's names, kept out of our source. Each is written as its hash,
//! `n!(0x…)`, and read back from the user's dump the first time a name is
//! asked for. [`crate::game::prepare`] says which dump.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::Result;
use ounce_formats::{Romfs, files_with_suffix};

use crate::door_keys::doors::COUNT;
use crate::joined::joined;

/// The pack holding the rooms' environment files, which say the rooms a
/// dungeon heats.
pub const ENV_PACK: &str = "Pack/DungeonRoomEnvParam.pack.zs";
/// The pack holding the collision filter's config, by the stem of its
/// file (named for its platform).
pub const BOOTUP: &str = "Pack/Bootup.";

/// The dump folders and files that hold the names we use, in two tiers.
/// The first holds almost all of them, the save flags among them, and
/// reads in a few seconds on a debug build. The second (actor packs,
/// layouts, labels) is read only when a name isn't in the first. Each is
/// cached once read (see [`load`]).
const SOURCES: [&[&str]; 2] = [
    &["Event/EventFlow", "RSDB", "Banc", "Logic", "GameData"],
    &[
        "Pack/Actor",
        "UI",
        "Mals/USen.Product.110.sarc.zs",
        // The AI graphs no actor carries itself, like the drop graph.
        crate::pickups::GLOBAL_AI,
        "Model",
        "Sequence",
        // The sound calls and banks the child's Hammer sounds name.
        crate::ageless_items::SOUNDS,
        crate::ageless_items::BANKS,
        // The textures extracted for the marks, named by their files.
        "Tex",
        // What Link is short of, and what makes it so.
        "GameParameter/DropGlobalParam",
        // The leaf types the foliage system draws, a marked shrub's among them.
        "Pack/Foliage.pack.zs",
        // The rooms' environments: which a dungeon's data heats.
        ENV_PACK,
        // The collision filter's layers, masks and material presets.
        BOOTUP,
    ],
];

/// A game name by its [`hash`]. Derefs to the name read from the dump.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Name(pub u64);

/// A game name written as its hash: `n!(0x…)`. Works in `const` items.
#[macro_export]
macro_rules! n {
    ($hash:literal) => {
        $crate::known::Name($hash)
    };
}

pub mod actor;
pub mod field;
pub mod flag;
pub mod flow;
pub mod item;
pub mod map;
pub mod melody;
pub mod menu;
pub mod pane;
pub mod scene;
pub mod texture;

/// FNV-1a over the name's bytes. `const`, so a test can hash a name it
/// spells out for itself.
pub const fn hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    h
}

static ROOT: OnceLock<PathBuf> = OnceLock::new();
static TABLES: [OnceLock<HashMap<u64, &'static str>>; 2] = [OnceLock::new(), OnceLock::new()];

/// Names come from the romfs at `root`, once it has opened. The first
/// call wins: one dump per process.
pub fn found(root: &Path) {
    let _ = ROOT.set(root.into());
}

/// Names of our own actors, which no dump holds.
const OURS: [&str; 19 + COUNT] = joined(&SINGLE, &crate::door_keys::NAMES);

const SINGLE: [&str; 19] = [
    crate::beans::PACK_ACTOR,
    crate::bombchu_bags::BAGS[0],
    crate::bombchu_bags::BAGS[1],
    crate::bombchu_bags::BAGS[2],
    crate::magic::meter::NAME,
    crate::starter_bags::WALLET_NAME,
    crate::power_bracelet::NAME,
    crate::bronze_scale::NAME,
    crate::rocs_feather::NAME,
    crate::hunt::piece::NAME,
    crate::souls::SOULS[0].name,
    crate::souls::SOULS[1].name,
    crate::souls::SOULS[2].name,
    crate::souls::SOULS[3].name,
    crate::souls::SOULS[4].name,
    crate::souls::SOULS[5].name,
    crate::souls::SOULS[6].name,
    crate::souls::SOULS[7].name,
    crate::souls::SOULS[8].name,
];

/// [`OURS`] by [`hash`], hashed as the crate compiles: [`lookup`] asks
/// them before any name it reads, and hashing them all each time cost
/// more than the table lookup after it.
const OURS_HASHES: [u64; OURS.len()] = {
    let mut hashes = [0; OURS.len()];
    let mut i = 0;
    while i < OURS.len() {
        hashes[i] = hash(OURS[i]);
        i += 1;
    }
    hashes
};

/// Whether `name` is an item of our own, which no dump holds: its pack,
/// rows and save entries are written with the seed.
pub fn is_ours(name: &str) -> bool {
    OURS.contains(&name)
}

/// Every item of our own.
pub fn ours() -> impl Iterator<Item = &'static str> {
    OURS.into_iter()
}

/// The name hashed `hash`, reading each tier of [`SOURCES`] on first use
/// until one has it. Our own actors ([`OURS`]) answer without a dump.
/// `None` before any dump is found, or when none has it.
fn lookup(hash: u64) -> Option<&'static str> {
    const EMPTY: u64 = self::hash("");
    if hash == EMPTY {
        return Some("");
    }
    if let Some(ours) = OURS_HASHES.iter().position(|h| *h == hash) {
        return Some(OURS[ours]);
    }
    #[cfg(any(test, feature = "fixture"))]
    if ROOT.get().is_none() {
        // Tests read names whichever runs first: open the dev dump if there is one.
        let _ = crate::game::dev_dump();
    }
    let root = ROOT.get()?;
    TABLES.iter().enumerate().find_map(|(tier, table)| {
        let table = table.get_or_init(|| {
            load(root, tier)
                .inspect_err(|e| log::warn!("reading the game's names: {e:#}"))
                .unwrap_or_default()
        });
        table.get(&hash).copied()
    })
}

/// Whether `text` is, exactly, a name in the dump. `false` without a dump.
pub fn is_dump_name(text: &str) -> bool {
    !OURS.contains(&text) && lookup(hash(text)) == Some(text)
}

/// Whether the open dump's names can be read. [`is_dump_name`] says `false`
/// to every word when they can't, which a guard must not take for clean.
pub fn names_loaded() -> bool {
    lookup(item::BOMB.0).is_some()
}

/// Tier `tier`'s names by hash. Read from the dump the first time, which
/// takes seconds for the actor packs, then from a copy in the cache. The
/// copy is named for the tier's sources and the single files extracted
/// into them, so adding either reads them again.
fn load(root: &Path, tier: usize) -> Result<HashMap<u64, &'static str>> {
    // Bump `STEMS` when what `read` takes from a file changes.
    const STEMS: &str = "|parts|heads|tails|labels";
    let files: Vec<&str> = crate::game::files().collect();
    let sources = hash(&[SOURCES[tier].join("|"), STEMS.into(), files.join("|")].concat());
    let file = crate::game::cached(root, "names")?.join(format!("tier{tier}-{sources:016x}.txt"));
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(_) => {
            let text = read(&Romfs::open(root)?, SOURCES[tier])?;
            if let Err(e) = keep(&file, &text) {
                log::warn!("caching the game's names: {e:#}");
            }
            text
        }
    };
    Ok(text.leak().lines().map(|name| (hash(name), name)).collect())
}

/// Writes `text` to `file` through a temporary, so a reader never sees half
/// and a power cut never leaves it empty ([`crate::durable`]).
/// Each call has its own temporary, so two saves at once never share one.
pub(crate) fn keep(file: &Path, text: impl AsRef<[u8]>) -> Result<()> {
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let part = file.with_extension(format!("{}-{call}.part", std::process::id()));
    std::fs::create_dir_all(file.parent().unwrap_or(file))?;
    let kept = crate::durable::write(&part, text.as_ref())
        .and_then(|()| crate::durable::rename(&part, file));
    if kept.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    Ok(kept?)
}

/// The files whose path from the romfs starts with `rel`, a stem ending
/// in a dot like `Pack/Bootup.`: a file named for its platform, which
/// isn't written out here.
pub fn starting(romfs: &Romfs, rel: &str) -> Result<Vec<PathBuf>> {
    let at = romfs.root().join(rel);
    let (Some(dir), Some(stem)) = (at.parent(), at.file_name().and_then(|f| f.to_str())) else {
        return Ok(vec![]);
    };
    if !dir.is_dir() {
        return Ok(vec![]);
    }
    let mut out: Vec<PathBuf> = (std::fs::read_dir(dir)?.flatten())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|f| f.to_str())
                .is_some_and(|f| f.starts_with(stem))
        })
        .collect();
    out.sort();
    Ok(out)
}

/// Every name in `sources`, one a line, each hash once.
fn read(romfs: &Romfs, sources: &[&str]) -> Result<String> {
    let (mut seen, mut names) = (HashSet::new(), String::new());
    for source in sources {
        // A stamped file under this build's stamp.
        let source = &*romfs.resolve(source);
        let at = romfs.root().join(source);
        // An older extract lacks some folders: read what it has.
        let files = if at.is_file() {
            vec![at]
        } else if at.is_dir() {
            files_with_suffix(&at, "")?
        } else {
            starting(romfs, source)?
        };
        for path in files {
            let rel = path.strip_prefix(romfs.root())?.to_string_lossy();
            let raw = std::fs::read(&path)?;
            let data = romfs.dicts().decompress(&rel, &raw).unwrap_or(raw);
            // A file's own name counts, each part between its dots: maps,
            // graphs and layouts are named by their files more than inside them.
            let file = path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or_default();
            let mine = file.split('.').filter(|s| s.len() >= 4);
            let labels = labels(&data);
            let all = (mine.chain(words(&data)).chain(tailed(&data)))
                .chain(labels.iter().map(String::as_str));
            for word in all.filter(|w| seen.insert(hash(w))) {
                names += word;
                names.push('\n');
            }
        }
    }
    Ok(names)
}

/// The message labels of each message file in `data`, if it's an archive.
/// A label runs on into the next bytes of its table, its line's index,
/// which [`words`] reads as part of it when the first byte is a letter or
/// a digit: a line shown in game, like Anju's `Talk_21_1`, went unnamed.
fn labels(data: &[u8]) -> Vec<String> {
    let Ok(sarc) = roead::sarc::Sarc::new(data) else {
        return Vec::new();
    };
    let msbts = (sarc.files()).filter(|f| f.name().is_some_and(|n| n.ends_with(".msbt")));
    let parsed = msbts.filter_map(|f| ounce_formats::Msbt::parse(f.data()).ok());
    let labels = parsed.filter_map(|m| {
        Some(
            m.labels()
                .ok()?
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>(),
        )
    });
    labels.flatten().collect()
}

/// The runs of name characters in `data` that could be a name, each also
/// up to its first dot: a file named in a pack (`X.engine__actor__ActorParam.gyml`)
/// names `X`.
fn words(data: &[u8]) -> impl Iterator<Item = &str> {
    data.split(|b| !(b.is_ascii_alphanumeric() || b"._:".contains(b)))
        .filter(|s| s.len() >= 4 && s[0].is_ascii_alphabetic())
        .filter_map(|s| std::str::from_utf8(s).ok())
        .flat_map(|w| [Some(w), w.split_once('.').map(|(head, _)| head)])
        .flatten()
        .filter(|w| w.len() >= 4)
}

/// The runs that start as a name and go on in other scripts, kept whole:
/// the sound calls named for items in Japanese (`Equip_` and the item).
/// Each is valid UTF-8 up to its end; [`words`] still gives its ASCII
/// head on its own.
fn tailed(data: &[u8]) -> impl Iterator<Item = &str> {
    data.split(|&b| !(b.is_ascii_alphanumeric() || b >= 0x80 || b == b'_'))
        .filter(|s| s.len() >= 4 && s[0].is_ascii_alphabetic() && !s.is_ascii())
        .filter_map(|s| match std::str::from_utf8(s) {
            Ok(w) => Some(w),
            Err(e) => std::str::from_utf8(&s[..e.valid_up_to()]).ok(),
        })
        .filter(|w| !w.is_ascii())
}

impl Name {
    /// The name up to and including its last `_`, for matching a family of
    /// names: the bag stem `X_Y_` from `X_Y_Large`. Empty without one.
    pub fn stem(self) -> &'static str {
        let name = self.get();
        &name[..name.rfind('_').map_or(0, |i| i + 1)]
    }

    /// The name, or `None` when the dump lacks it: a name only one
    /// version's files hold.
    pub fn find(self) -> Option<&'static str> {
        lookup(self.0)
    }

    /// The name. In tests, its hash in hex when there's no dump or the dump
    /// lacks it. Outside tests either is a bug, and panics: the name would
    /// reach the game as its hash.
    pub fn get(self) -> &'static str {
        static MISSING: OnceLock<std::sync::Mutex<HashMap<u64, &'static str>>> = OnceLock::new();
        if let Some(name) = lookup(self.0) {
            return name;
        }
        if !cfg!(any(test, feature = "fixture")) {
            let at = ROOT.get().map_or(" (none open yet)".into(), |r| {
                format!(" at {}", r.display())
            });
            panic!("game name #{:016x} is not in the dump{at}", self.0);
        }
        let missing = MISSING.get_or_init(Default::default);
        let mut missing = missing.lock().unwrap_or_else(|e| e.into_inner());
        missing
            .entry(self.0)
            .or_insert_with(|| format!("#{:016x}", self.0).leak())
    }
}

impl Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        self.get()
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        self.get()
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.get())
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.get())
    }
}

// `==` with strings both ways. std's `&A == &B` covers the references,
// and `String == &Name` reads a field against a constant.
impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        hash(other) == self.0
    }
}

impl PartialEq<String> for Name {
    fn eq(&self, other: &String) -> bool {
        *self == **other
    }
}

impl PartialEq<Name> for str {
    fn eq(&self, other: &Name) -> bool {
        *other == *self
    }
}

impl PartialEq<Name> for String {
    fn eq(&self, other: &Name) -> bool {
        *other == **self
    }
}

impl PartialEq<&Name> for String {
    fn eq(&self, other: &&Name) -> bool {
        **other == **self
    }
}

impl PartialEq<Name> for &str {
    fn eq(&self, other: &Name) -> bool {
        *other == **self
    }
}

impl PartialEq<&Name> for str {
    fn eq(&self, other: &&Name) -> bool {
        **other == *self
    }
}

pub mod guard;

#[cfg(test)]
mod tests {
    use super::*;

    // The two tests below spell names out on purpose: they check the hash and
    // the reader themselves, which a constant would only repeat.
    #[test]
    fn a_name_compares_by_hash_with_or_without_the_dump() {
        let navi = Name(hash("Npc_N"));
        let owned = "Npc_N".to_owned();
        assert!(navi == *"Npc_N" && "Npc_N" == navi && owned == navi);
        assert!(navi != *"Npc_S");
    }

    #[test]
    fn a_name_going_on_in_another_script_is_read_whole_beside_its_head() {
        let data = "\0Fake_ナイフ\0FakeA_01\0Ok\0".as_bytes();
        let mut cut = data.to_vec();
        cut.extend("FakeB_ナ".as_bytes());
        cut.extend(b"\xe5\xb7\0");
        assert_eq!(tailed(data).collect::<Vec<_>>(), ["Fake_ナイフ"]);
        assert_eq!(
            tailed(&cut).last(),
            Some("FakeB_ナ"),
            "a broken tail is cut"
        );
        assert!(words(data).any(|w| w == "Fake_"), "its head still counts");
    }

    #[test]
    fn saves_at_once_each_land_whole() {
        let dir = scratch::dir("zootr-known-keep");
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("kept.json");
        let texts: Vec<String> = (0..16).map(|i| i.to_string().repeat(4096)).collect();
        std::thread::scope(|s| {
            for text in &texts {
                let file = &file;
                s.spawn(move || keep(file, text).unwrap());
            }
        });
        assert!(texts.contains(&std::fs::read_to_string(&file).unwrap()));
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            1,
            "no temporary left"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_dump_names_what_we_use() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for sources in SOURCES {
            read(&romfs, sources).unwrap();
        }
        assert_ne!(item::BOMB.get(), "");
        assert!(!item::BOMB.get().starts_with('#'));
        assert_eq!(
            Name(hash("OcarinaMelodyIcon_01")).get(),
            "OcarinaMelodyIcon_01"
        );
    }

    #[test]
    fn a_name_stops_at_its_last_underscore() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let stem = item::BOMB_BAG_LARGE.stem();
        assert_eq!(stem, item::BOMB_BAG_SMALL.stem());
        assert!(stem.ends_with('_') && item::BOMB_BAG_LARGE.starts_with(stem));
        assert_eq!(Name(hash("Navi")).stem(), "");
    }

    #[test]
    fn the_dump_has_every_name_in_the_catalog() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let kinds = [
            ("actor", include_str!("actor.rs")),
            ("field", include_str!("field.rs")),
            ("flag", include_str!("flag.rs")),
            ("flow", include_str!("flow.rs")),
            ("item", include_str!("item.rs")),
            ("map", include_str!("map.rs")),
            ("menu", include_str!("menu.rs")),
            ("scene", include_str!("scene.rs")),
            ("texture", include_str!("texture.rs")),
        ];
        // Names the tables can't hold. Animation names, read by `probe
        // heights` from model archives that stay in the .nup: the extracted
        // romfs never holds them. And keys under the loader's 4-byte floor,
        // like a boss parameter file's `Die`, a shape's `Max`, `Min`, `X`, `Y`, `Z`
        // and the fountains' `Pay`.
        // And GameData names the dump spells only in parts, a struct and its
        // member: look one up in the GameData, which learns them joined.
        let unseen = [
            "field::POSE_COMMON",
            "field::POSE_SHOP",
            "field::DIE",
            "field::MAX",
            "field::MIN",
            "field::X",
            "field::Y",
            "field::Z",
            "flow::PAY",
            "flag::HAVE_PLAYED_EVENT_GANON_CASTLE_ADULT_FIELD_RAINBOW",
            "flag::PLAYER_STATUS_MAX_LIFE",
        ];
        let mut lost = Vec::new();
        for (kind, text) in kinds {
            for item in text.split("pub const ").skip(1) {
                let (ident, rest) = item.split_once(':').unwrap();
                let hex = rest
                    .split("n!(0x")
                    .nth(1)
                    .unwrap()
                    .split(')')
                    .next()
                    .unwrap();
                let name = format!("{kind}::{ident}");
                let missing = lookup(u64::from_str_radix(hex, 16).unwrap()).is_none();
                if missing && !unseen.contains(&name.as_str()) {
                    lost.push(name);
                }
            }
        }
        assert!(lost.is_empty(), "not in the dump: {lost:?}");
    }
}

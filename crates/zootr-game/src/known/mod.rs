//! The game's names, kept out of our source. Each is written as its hash,
//! `n!(0x…)`, and read back from the user's dump the first time a name is
//! asked for. [`crate::game::prepare`] says which dump.

use ounce_formats::paths;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Deref;
use std::path::Path;
use std::sync::OnceLock;

use anyhow::Result;
use ounce_romfs::Romfs;

/// The pack holding the rooms' environment files, which say the rooms a
/// dungeon heats.
pub const ENV_PACK: &str = "Pack/DungeonRoomEnvParam.pack.zs";
/// The pack holding the collision filter's config, by the stem of its
/// file (named for its platform).
pub const BOOTUP: &str = "Pack/Bootup.";
/// The pack of AI graphs no actor carries itself, like the drop graph.
pub const GLOBAL_AI: &str = "Pack/AI.Global.Product.111.pack.zs";
/// Every actor's sounds, by sound user.
pub const SOUNDS: &str = "SLink2/slink2.Product.111.bslnk.zs";
/// The sound banks each actor loads.
pub const BANKS: &str = "Sound/ResourceListPack/BarslistPack.Product.111.byml.zs";

/// The folders and files that hold the names we use, in two tiers. The
/// first holds almost all of them, the save flags among them, and reads in
/// a few seconds on a debug build. The second (actor packs, layouts,
/// labels) is read only when a name isn't in the first. Each is cached once
/// read (see [`load`]).
const SOURCES: [&[&str]; 2] = [
    &["Event/EventFlow", "RSDB", "Banc", "Logic", "GameData"],
    &[
        "Pack/Actor",
        "Mals/USen.Product.110.sarc.zs",
        // The AI graphs no actor carries itself, like the drop graph.
        GLOBAL_AI,
        "Sequence",
        // The sound calls and banks the child's Hammer sounds name.
        SOUNDS,
        BANKS,
        // What Link is short of, and what makes it so.
        "GameParameter/DropGlobalParam",
        // The leaf types the foliage system draws, a marked shrub's among them.
        "Pack/Foliage.pack.zs",
        // The rooms' environments: which a dungeon's data heats.
        ENV_PACK,
        // The collision filter's layers, masks and material presets.
        BOOTUP,
        // The panes and pictures of the menus and the HUD, and their list.
        "UI/Layout2Archive/Common.Product.100.",
        "UI/LayoutArchiveCategory.Product.100.byml.zs",
        "UI/Pouch/PouchTable",
    ],
];

/// The folders whose files' own names the second tier takes, with none of
/// them read: a map, a model or a layout is named by its file.
const NAMED: [&str; 3] = ["Model", "Tex", "UI"];
/// The models the second tier reads as well, for their materials, their
/// bones and their clips.
const MODELS: [&Name; 9] = [
    actor::PLAYER_CHILD,
    field::PLAYER_ADULT_02_ANIMATION,
    item::HOOKSHOT,
    // The Hookshot's clips.
    &Name(0x0bbaec72e3086989),
    item::BOTTLE_FAIRY,
    item::MEDAL_FOREST,
    actor::OBJ_DUNGEON_SMALL_KEY,
    actor::OBJ_HEART_PIECE,
    actor::OBJ_T_BOX_A,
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
pub mod drop_table;
pub mod field;
pub mod flag;
pub mod flow;
pub mod item;
pub mod map;
pub mod melody;
pub mod menu;
pub mod ours;
pub mod pane;
pub mod scene;
pub mod texture;

pub use ours::{is_ours, ours};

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

static ROMFS: OnceLock<Romfs> = OnceLock::new();
static TABLES: [OnceLock<HashMap<u64, &'static str>>; 2] = [OnceLock::new(), OnceLock::new()];

/// Names come from `romfs`, once it has opened. The first call wins: one
/// dump per process.
pub fn found(romfs: &Romfs) {
    let _ = ROMFS.set(romfs.clone());
}

/// The name hashed `hash`, reading each tier of [`SOURCES`] on first use
/// until one has it. Our own items ([`ours`]) answer without a dump.
/// `None` before any dump is found, or when none has it.
fn lookup(hash: u64) -> Option<&'static str> {
    const EMPTY: u64 = self::hash("");
    if hash == EMPTY {
        return Some("");
    }
    if let Some(ours) = ours::hashed(hash) {
        return Some(ours);
    }
    #[cfg(any(test, feature = "fixture"))]
    if ROMFS.get().is_none() {
        // Tests read names whichever runs first: open the dev dump if there is one.
        let _ = crate::game::dev_dump();
    }
    let romfs = ROMFS.get()?;
    TABLES.iter().enumerate().find_map(|(tier, table)| {
        let table = table.get_or_init(|| {
            load(romfs, tier)
                .inspect_err(|e| log::warn!("reading the game's names: {e:#}"))
                .unwrap_or_default()
        });
        table.get(&hash).copied()
    })
}

/// Whether `text` is, exactly, a name in the dump. `false` without a dump.
pub fn is_dump_name(text: &str) -> bool {
    !is_ours(text) && lookup(hash(text)) == Some(text)
}

/// Whether the open dump's names can be read. [`is_dump_name`] says `false`
/// to every word when they can't, which a guard must not take for clean.
pub fn names_loaded() -> bool {
    lookup(item::BOMB.0).is_some()
}

/// Tier `tier`'s names by hash. Read from the dump the first time, which
/// takes seconds for the actor packs, then from a copy in the cache. The
/// copy is named for the tier's sources, so adding one reads them again.
fn load(romfs: &Romfs, tier: usize) -> Result<HashMap<u64, &'static str>> {
    // Bump `STEMS` when what `read` takes from a file changes.
    const STEMS: &str = "|parts|stems|heads|tails|labels";
    let named: &[&str] = if tier == 1 { &NAMED } else { &[] };
    let models = MODELS.map(|m| format!("{:x}", m.0)).join("|");
    let sources = [&SOURCES[tier].join("|"), STEMS, &named.join("|"), &models].concat();
    let sources = hash(&sources);
    let file =
        crate::game::cached(romfs.root(), "names")?.join(format!("tier{tier}-{sources:016x}.txt"));
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(_) => {
            let text = read(romfs, SOURCES[tier], named)?;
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
pub fn keep(file: &Path, text: impl AsRef<[u8]>) -> Result<()> {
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

/// Every name in `sources`, in the names of the files under `named`, and in
/// those of [`MODELS`] among them, one a line, each hash once.
fn read(romfs: &Romfs, sources: &[&str], named: &[&str]) -> Result<String> {
    let (mut seen, mut names) = (HashSet::new(), String::new());
    let mut add = |word: &str| {
        if seen.insert(hash(word)) {
            names += word;
            names.push('\n');
        }
    };
    let mut inside = Vec::new();
    for source in sources {
        // A stamped file under this build's stamp. One this build lacks
        // gives none.
        inside.extend(romfs.files(&romfs.resolve(source))?);
    }
    for folder in named {
        for rel in romfs.files(folder)? {
            parts(&rel).for_each(&mut add);
            if parts(&rel)
                .next()
                .is_some_and(|m| MODELS.iter().any(|n| **n == *m))
            {
                inside.push(rel);
            }
        }
    }
    for rel in inside {
        let data = romfs.read(&rel)?;
        parts(&rel).chain(words(&data)).for_each(&mut add);
        tailed(&data).for_each(&mut add);
        labels(&data).iter().for_each(|l| add(l));
    }
    Ok(names)
}

/// The names in the file name of `rel`, each part between its dots and all
/// of it up to each dot: maps, graphs and layouts are named by their files
/// more than inside them, and a model's shape by both (`X.Y`).
fn parts(rel: &str) -> impl Iterator<Item = &str> {
    let file = paths::file_name(rel);
    let stems = file.match_indices('.').map(|(dot, _)| &file[..dot]);
    file.split('.').chain(stems).filter(|s| s.len() >= 4)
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
            let at = ROMFS.get().map_or(" (none open yet)".into(), |r| {
                format!(" at {}", r.root().display())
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

/// As the bytes `murmur3` hashes.
impl AsRef<[u8]> for Name {
    fn as_ref(&self) -> &[u8] {
        self.get().as_bytes()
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
    fn a_file_is_named_by_its_parts_and_its_stems() {
        let named: Vec<&str> = parts("Model/FakeA.FakeB_01.zs").collect();
        assert_eq!(named, ["FakeA", "FakeB_01", "FakeA", "FakeA.FakeB_01"]);
    }

    #[test]
    fn the_dump_names_what_we_use() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for sources in SOURCES {
            read(&romfs, sources, &NAMED).unwrap();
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
            ("drop_table", include_str!("drop_table.rs")),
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

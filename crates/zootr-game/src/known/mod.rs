//! The game's names, kept out of our source. Each is written as its hash,
//! `n!(0x…)`, and read back from the user's dump the first time a name is
//! asked for. [`crate::game::prepare`] says which dump.

use std::collections::HashMap;
use std::fmt;
use std::ops::Deref;
use std::sync::OnceLock;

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
mod dump;
pub mod field;
pub mod flag;
pub mod flow;
pub mod guard;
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

/// The dump the names come from.
static ROMFS: OnceLock<Romfs> = OnceLock::new();
/// Each tier's names by hash, once read.
static TABLES: [OnceLock<HashMap<u64, &'static str>>; dump::TIERS] =
    [const { OnceLock::new() }; dump::TIERS];

/// Names come from `romfs`, once it has opened. The first call wins: one
/// dump per process.
pub fn found(romfs: &Romfs) {
    let _ = ROMFS.set(romfs.clone());
}

/// The name hashed `hash`, reading each tier of the dump on first use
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
            dump::load(romfs, tier)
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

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
    fn the_dump_names_what_we_use() {
        if crate::game::dev_dump().is_none() {
            return;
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
        let mut kinds = BTreeSet::new();
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/known");
        for file in std::fs::read_dir(folder).unwrap() {
            let file = file.unwrap().path();
            let kind = file.file_stem().unwrap().to_str().unwrap();
            // This test's own text looks like a name.
            if kind == "mod" {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            for item in text.split("pub const ").skip(1) {
                let item = item.split(';').next().unwrap();
                let Some((_, hex)) = item.split_once("n!(0x") else {
                    continue;
                };
                let ident = item.split(':').next().unwrap();
                let hash = u64::from_str_radix(hex.trim_end().trim_end_matches(')'), 16).unwrap();
                let name = format!("{kind}::{ident}");
                if lookup(hash).is_none() && !unseen.contains(&name.as_str()) {
                    lost.push(name);
                }
                kinds.insert(kind.to_owned());
            }
        }
        for kind in ["actor", "field", "pane"] {
            assert!(kinds.contains(kind), "no names read in {kind}.rs");
        }
        assert!(lost.is_empty(), "not in the dump: {lost:?}");
    }
}

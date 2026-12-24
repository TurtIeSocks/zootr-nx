//! The game's names, kept out of our source. Each is written as its hash,
//! `n!(0x…)`, and read back from the user's dump the first time a name is
//! asked for. [`crate::game::prepare`] says which dump.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::OnceLock;

use ounce_formats::{Byml, BymlMap};
use ounce_romfs::Romfs;
pub use zootr_raw::filter::BOOTUP;
pub use zootr_raw::heat::ENV_PACK;
use zootr_raw::key::Field;
pub use zootr_raw::key::hash;

/// The pack of AI graphs no actor carries itself, like the drop graph.
pub const GLOBAL_AI: &str = "Pack/AI.Global.Product.111.pack.zs";
/// Every actor's sounds, by sound user.
pub const SOUNDS: &str = "SLink2/slink2.Product.111.bslnk.zs";
/// How each map looks at each hour: its sky, its light, its fog.
pub const SKY_PACK: &str = "Pack/EnvPalette.pack.zs";
/// The leaf types the foliage system draws, and the grass and far trees.
pub const FOLIAGE_PACK: &str = "Pack/Foliage.pack.zs";
/// Every actor's effects, by effect user.
pub const EFFECTS: &str = "ELink2/elink2.Product.110.belnk.zs";
/// The sound banks each actor loads.
pub const BANKS: &str = "Sound/ResourceListPack/BarslistPack.Product.111.byml.zs";

/// A game name by its [`hash`]. Derefs to the name read from the dump. One
/// that could be taken for another kind has a type saying its own:
/// [`ActorName`], [`AreaName`], [`EntryName`], [`FlagName`], [`FlowName`],
/// [`ItemName`], [`MapName`] or [`ModuleName`].
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Name(pub u64);

/// A game name written as its hash: `n!(0x…)`. Works in `const` items.
#[macro_export]
macro_rules! n {
    ($hash:literal) => {
        $crate::known::Name($hash)
    };
}

pub mod actor;
pub mod area;
pub mod drop_table;
mod dump;
pub mod entry;
pub mod field;
pub mod flag;
pub mod flow;
pub mod guard;
pub mod item;
mod kinds;
mod made;
pub mod map;
pub mod menu;
pub mod module;
pub mod ours;
pub mod pane;
pub mod scene;
pub mod texture;

pub use kinds::{
    ActorName, AreaName, EntryName, FlagName, FlowName, ItemName, MapName, ModuleName,
};
pub use ours::{is_ours, ours};

/// The dump the names come from.
static ROMFS: OnceLock<Romfs> = OnceLock::new();
/// Each tier's names, once read.
static TABLES: [OnceLock<Table>; dump::TIERS] = [const { OnceLock::new() }; dump::TIERS];

/// A tier's names by hash, else why they couldn't be read.
type Table = std::result::Result<HashMap<u64, &'static str>, String>;

#[cfg(any(test, feature = "fixture"))]
thread_local! {
    /// Whether this thread is in [`unopened`].
    static UNOPENED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` as a real build runs before a dump is open: a name read in it
/// panics, where a test elsewhere gets its hash.
#[cfg(any(test, feature = "fixture"))]
pub fn unopened<T>(f: impl FnOnce() -> T) -> T {
    /// Lets names be read again, also when `f` panics.
    struct Reopen;
    impl Drop for Reopen {
        fn drop(&mut self) {
            UNOPENED.set(false);
        }
    }
    UNOPENED.set(true);
    let _reopen = Reopen;
    f()
}

/// Names come from `romfs`, once it has opened. The first call wins: one
/// dump per process.
pub fn names_from(romfs: &Romfs) {
    let _ = ROMFS.set(romfs.clone());
}

/// The names we use that the dump's tables skip, each under the 4 letters
/// [`dump`] takes a name from: a boss parameter file's, a shape's and the
/// fountains'.
const SHORT: [&str; 7] = ["Die", "Max", "Min", "Pay", "X", "Y", "Z"];

/// The name hashed `hash`: one kept as it was read or made up ([`made`]),
/// one of [`SHORT`], else [`listed`].
fn lookup(hash: u64) -> Option<&'static str> {
    #[cfg(any(test, feature = "fixture"))]
    if UNOPENED.get() {
        return listed(hash);
    }
    let short = || SHORT.into_iter().find(|s| self::hash(s) == hash);
    seen(hash, || {
        made::hashed(hash).or_else(short).or_else(|| listed(hash))
    })
}

/// The name hashed `hash` as this thread read it before, else `read`'s,
/// kept for next time. Names are read all the time and on every core:
/// asking [`made`]'s lock each time left the cores waiting on each other.
fn seen(hash: u64, read: impl FnOnce() -> Option<&'static str>) -> Option<&'static str> {
    thread_local! {
        static SEEN: RefCell<HashMap<u64, &'static str>> = RefCell::default();
    }
    if let Some(name) = SEEN.with_borrow(|seen| seen.get(&hash).copied()) {
        return Some(name);
    }
    let name = read()?;
    SEEN.with_borrow_mut(|seen| seen.insert(hash, name));
    Some(name)
}

/// The dump the names come from, once one is found.
fn romfs() -> Option<&'static Romfs> {
    #[cfg(any(test, feature = "fixture"))]
    if ROMFS.get().is_none() {
        // Tests read names whichever runs first: open the dev dump if there is one.
        let _ = crate::game::dev_dump();
    }
    ROMFS.get()
}

/// `cell`'s names, read by `read` the first time. A failure is kept too: it
/// is told again, never read again, and never taken for a tier of no names.
fn kept(
    cell: &OnceLock<Table>,
    read: impl FnOnce() -> anyhow::Result<HashMap<u64, &'static str>>,
) -> std::result::Result<&HashMap<u64, &'static str>, &str> {
    let table = cell.get_or_init(|| {
        read()
            .map_err(|e| format!("{e:#}"))
            .inspect_err(|e| log::warn!("reading the game's names: {e}"))
    });
    table.as_ref().map_err(String::as_str)
}

/// The name hashed `hash`, reading each tier of the dump on first use
/// until one has it. Our own items ([`ours`]) answer without a dump.
/// `None` before any dump is found, or when none has it. Panics on a tier
/// that can't be read, which may hold it.
fn listed(hash: u64) -> Option<&'static str> {
    const EMPTY: u64 = self::hash("");
    if hash == EMPTY {
        return Some("");
    }
    if let Some(ours) = ours::hashed(hash) {
        return Some(ours);
    }
    #[cfg(any(test, feature = "fixture"))]
    if UNOPENED.get() {
        return None;
    }
    let romfs = romfs()?;
    TABLES.iter().enumerate().find_map(|(tier, cell)| {
        let table = kept(cell, || dump::load(romfs, tier))
            .unwrap_or_else(|e| panic!("reading the game's names: {e}"));
        table.get(&hash).copied()
    })
}

/// Whether `text` is, exactly, a name in the dump. `false` without a dump.
pub fn is_dump_name(text: &str) -> bool {
    ours::hashed(hash(text)).is_none() && listed(hash(text)) == Some(text)
}

/// Whether every tier of the open dump's names can be read. A guard must
/// not take a dump it can't read for a clean checkout.
pub fn names_loaded() -> bool {
    let read = romfs().is_some_and(|romfs| {
        let mut tiers = TABLES.iter().enumerate();
        tiers.all(|(tier, cell)| kept(cell, || dump::load(romfs, tier)).is_ok())
    });
    read && listed(item::BOMB.0.0).is_some()
}

impl Name {
    /// Whether `text` is this name, which needs no dump. In tests, what
    /// [`Name::get`] makes up without one is the name too.
    fn is(self, text: &str) -> bool {
        #[cfg(any(test, feature = "fixture"))]
        if text.starts_with('#') && text == self.placeholder() {
            return true;
        }
        hash(text) == self.0
    }

    /// What a test reads for a name the dump lacks: its hash in hex.
    #[cfg(any(test, feature = "fixture"))]
    fn placeholder(self) -> String {
        format!("#{:016x}", self.0)
    }

    /// The name `text` is the [`placeholder`](Self::placeholder) of.
    #[cfg(any(test, feature = "fixture"))]
    fn placed_by(text: &str) -> Option<Self> {
        let hash = u64::from_str_radix(text.strip_prefix('#')?, 16).ok()?;
        Some(Self(hash)).filter(|name| name.placeholder() == text)
    }

    /// The name up to and including its last `_`, for matching a family of
    /// names: the bag stem `X_Y_` from `X_Y_Large`. Empty without one.
    pub fn stem(self) -> &'static str {
        let name = self.get();
        &name[..name.rfind('_').map_or(0, |i| i + 1)]
    }

    /// The name, or `None` when the dump lacks it: a name only one
    /// version's files hold.
    pub fn find(self) -> Option<&'static str> {
        listed(self.0)
    }

    /// The name. A name the dump lacks is a bug, and panics: it would reach
    /// the game as its hash. So does reading one with no dump open, but in
    /// tests, where it reads as its hash in hex ([`unopened`] aside).
    pub fn get(self) -> &'static str {
        #[cfg(any(test, feature = "fixture"))]
        static MISSING: OnceLock<std::sync::Mutex<HashMap<u64, &'static str>>> = OnceLock::new();
        if let Some(name) = lookup(self.0) {
            return name;
        }
        #[cfg(any(test, feature = "fixture"))]
        if !UNOPENED.get() && romfs().is_none() {
            let missing = MISSING.get_or_init(Default::default);
            let mut missing = crate::lock(missing);
            return missing
                .entry(self.0)
                .or_insert_with(|| self.placeholder().leak());
        }
        let at = ROMFS.get().map_or(" (none open yet)".into(), |r| {
            format!(" at {}", r.root().display())
        });
        panic!("game name #{:016x} is not in the dump{at}", self.0);
    }
}

impl Field for &Name {
    fn find(self, map: &BymlMap) -> Option<&Byml> {
        map.get(self.get())
    }
}

impl Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        self.get()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::*;
    use ounce_formats::paths;

    /// The names of `kind`'s list, each with its hash.
    fn list_of(kind: &str) -> Vec<(String, u64)> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/known");
        let text = std::fs::read_to_string(folder.join(format!("{kind}.rs"))).unwrap();
        (text.split("pub const ").skip(1))
            .filter_map(|item| {
                let item = item.split(';').next().unwrap();
                let (_, hex) = item.split_once("n!(0x")?;
                let ident = item.split(':').next().unwrap().to_owned();
                let hash = u64::from_str_radix(hex.trim_end().trim_end_matches(')'), 16);
                Some((ident, hash.unwrap()))
            })
            .collect()
    }

    /// The lists that sort names by what the game has them for.
    const SORTED: [&str; 9] = [
        "actor", "area", "entry", "flag", "flow", "item", "map", "module", "scene",
    ];

    /// What `lists` hold, each as its list, its const and its hash.
    fn all_of(
        lists: impl IntoIterator<Item = &'static str>,
    ) -> impl Iterator<Item = (&'static str, String, u64)> {
        (lists.into_iter()).flat_map(|kind| {
            (list_of(kind).into_iter()).map(move |(ident, hash)| (kind, ident, hash))
        })
    }

    /// Whether a name can be in both `a` and `b`: a dungeon is one map and one
    /// area, by one name.
    fn may_share(a: &str, b: &str) -> bool {
        matches!((a, b), ("area", "map") | ("map", "area"))
    }

    /// Fails on a name of `kind` (`is`) in another of the lists, and on one
    /// in its own list that is `other` than its kind.
    fn sorted_right(kind: &str, is: impl Fn(u64) -> bool, other: impl Fn(u64) -> bool) {
        // `field` takes what fits no kind, so what does fit one isn't its.
        let wrong: Vec<_> = all_of(SORTED.into_iter().chain(["field"]))
            .filter(|&(list, _, hash)| match list == kind {
                true => other(hash),
                false => is(hash) && !may_share(list, kind),
            })
            .map(|(list, ident, _)| format!("{list}::{ident}"))
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// An ice trap's short name wasn't in the tables. Its tests read the hash
    /// in its place and passed, and the first seed to deal one stopped.
    #[test]
    fn a_name_the_dump_lacks_stops_a_test_as_it_stops_a_seed() {
        let name = Name(hash("FakeNameNoDumpHolds"));
        let read = std::panic::catch_unwind(|| name.get());
        assert_eq!(read.is_err(), romfs().is_some());
    }

    /// A tier that can't be read says so, and isn't read again, rather
    /// than standing as a dump with no names.
    #[test]
    fn a_tier_that_fails_to_load_is_told_not_kept_empty() {
        let cell = OnceLock::new();
        let first = kept(&cell, || anyhow::bail!("FakeFile is cut short")).map(|t| t.len());
        assert_eq!(first, Err("FakeFile is cut short"));
        let again = kept(&cell, || panic!("read twice")).map(|t| t.len());
        assert_eq!(again, Err("FakeFile is cut short"));
    }

    #[test]
    fn a_name_sits_in_one_list() {
        // A drop table named for its actor is that actor's name too.
        const OWN: &str = "drop_table::OBJ_GERUDO_COW_BONE_DECORATION_A_01";
        let others = ["field", "drop_table", "menu", "pane", "texture"];
        let mut lists: HashMap<u64, Vec<(&str, String)>> = HashMap::new();
        for (list, ident, hash) in all_of(SORTED.into_iter().chain(others)) {
            if format!("{list}::{ident}") != OWN {
                lists.entry(hash).or_default().push((list, ident));
            }
        }
        lists.retain(|_, at| match &at[..] {
            // Under one constant too, so neither list can call it another way.
            [(a, one), (b, other)] => !may_share(a, b) || one != other,
            at => at.len() > 1,
        });
        assert!(lists.is_empty(), "{lists:#?}");
    }

    /// Each area's hash: `Banc/<area>/<map>_<Static or Dynamic>.bcett.byml.zs`.
    fn areas(banc: &[String]) -> BTreeSet<u64> {
        let areas = banc.iter().map(|rel| crate::checks::area_of(rel));
        areas.map(hash).collect()
    }

    #[test]
    fn an_area_is_in_the_area_list() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let areas = areas(&crate::checks::banc_files(&romfs).unwrap());
        let area = |hash| areas.contains(&hash);
        sorted_right("area", area, |hash| !area(hash));
    }

    #[test]
    fn a_map_is_in_the_map_list() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let files = crate::checks::banc_files(&romfs).unwrap();
        let maps: BTreeSet<u64> = (files.iter())
            .map(|rel| hash(crate::placed::map_of(rel)))
            .collect();
        let map = |hash| maps.contains(&hash);
        // One map's settings file spells its name another way.
        let settings = |hash| hash == map::GRUMBLING_GANON_CASTLE.0.0;
        sorted_right("map", map, |hash| !map(hash) && !settings(hash));
    }

    #[test]
    fn a_module_is_in_the_module_list() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // `Logic/<module>.logic.module.ainb`.
        let modules: BTreeSet<u64> = (romfs.files("Logic").unwrap().iter())
            .filter_map(|rel| paths::file_name(rel).strip_suffix(".logic.module.ainb"))
            .map(hash)
            .collect();
        let module = |hash| modules.contains(&hash);
        sorted_right("module", module, |hash| !module(hash));
    }

    #[test]
    fn a_flag_is_in_the_flag_list() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        let flag = |hash| lookup(hash).is_some_and(|n| gd.kind_of(n).is_some());
        // Two are spelled in the dump only in parts, so nothing reads them here.
        sorted_right("flag", flag, |hash| lookup(hash).is_some() && !flag(hash));
    }

    /// Every actor's hash, by its pack. Listed, since a Mac finds a file asked
    /// for in the wrong case, and a model can differ from its actor by that.
    fn actors(romfs: &Romfs) -> BTreeSet<u64> {
        let packs = romfs.files("Pack/Actor").unwrap();
        let name = |rel: &String| hash(paths::file_name(rel).strip_suffix(".pack.zs")?).into();
        packs.iter().filter_map(name).collect()
    }

    /// Every item's hash: the rows of the game's own item table.
    fn items(romfs: &Romfs) -> BTreeSet<u64> {
        let table = romfs.read(crate::actors::POUCH_ACTOR_INFO).unwrap();
        let doc = ounce_formats::BymlDoc::parse(&table).unwrap();
        (doc.root.as_array().unwrap().iter())
            .map(|row| hash(crate::actors::row_id(row)))
            .collect()
    }

    #[test]
    fn an_item_is_in_the_item_list() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let items = items(&romfs);
        let item = |hash| items.contains(&hash);
        sorted_right("item", item, |hash| !item(hash));
    }

    #[test]
    fn an_actor_is_in_the_actor_list() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (actors, items) = (actors(&romfs), items(&romfs));
        // Most items are actors too, and those sit with the items.
        let actor = |hash| actors.contains(&hash) && !items.contains(&hash);
        sorted_right("actor", actor, |hash| !actor(hash));
    }

    /// What the game starts by name: a flow by its file, or a row of the event
    /// table, which most cutscenes have beside their file.
    fn started(romfs: &Romfs) -> BTreeSet<u64> {
        let files = crate::flows::names(romfs).unwrap().into_iter();
        let rows = crate::rsdb::events(romfs).unwrap().into_keys();
        files.chain(rows).map(|name| hash(&name)).collect()
    }

    #[test]
    fn a_flow_is_in_a_flow_list() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let started = started(&romfs);
        // An actor's flow and a map's are theirs, and say `.flow()`. A flag's
        // event and the wind's menu row are only spelled the same.
        let wrong: Vec<_> = all_of(["entry", "field", "flow", "scene"])
            .filter(|(list, ident, hash)| {
                let flow = ["flow", "scene"].contains(list);
                flow != started.contains(hash) && ident != "FARORE_WIND"
            })
            .map(|(list, ident, _)| format!("{list}::{ident}"))
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn an_entry_is_in_the_entry_list() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (mut points, mut events) = (BTreeSet::new(), BTreeSet::new());
        for name in crate::flows::names(&romfs).unwrap() {
            let Some(flow) = crate::flows::load(&romfs, &name).unwrap() else {
                continue;
            };
            points.extend(flow.entry_points.iter().map(|e| hash(&e.name)));
            let does = (flow.actors.iter()).flat_map(|a| a.actions.iter().chain(&a.queries));
            events.extend(does.map(|name| hash(name)));
        }
        // Two of what an event can do are only ever asked for by our own flows.
        let event = |h| events.contains(&h) || lookup(h).is_some_and(|n| n.starts_with("Event"));
        // A field can be spelled like an entry point, as a boss is: only the
        // events are told apart.
        let wrong: Vec<_> = all_of(["entry", "field"])
            .filter(|&(list, _, hash)| match list {
                "entry" => !points.contains(&hash) && !event(hash),
                _ => events.contains(&hash),
            })
            .map(|(list, ident, _)| format!("{list}::{ident}"))
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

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

    /// The dump's tables skip words this short, so with ice traps on, a
    /// seed's trap shape crashed the generator on its `Max`.
    #[test]
    fn a_name_too_short_for_the_tables_reads_as_its_text() {
        let short = [field::MAX, field::MIN, field::X, field::Y, field::Z];
        assert_eq!(short.map(|n| n.get()), ["Max", "Min", "X", "Y", "Z"]);
        assert_eq!((field::DIE.get(), entry::PAY.get()), ("Die", "Pay"));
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

    /// The names of the catalog neither `has` nor [`UNSEEN`] holds.
    fn lost(has: impl Fn(u64) -> bool) -> Vec<String> {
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
            for (ident, hash) in list_of(kind) {
                let name = format!("{kind}::{ident}");
                if !has(hash) && !UNSEEN.contains(&name.as_str()) {
                    lost.push(name);
                }
                kinds.insert(kind.to_owned());
            }
        }
        for kind in ["actor", "field", "pane"] {
            assert!(kinds.contains(kind), "no names read in {kind}.rs");
        }
        lost
    }

    /// Names the tables can't hold. Animation names, read by `probe heights`
    /// from model archives that stay in the .nup: the extracted romfs never
    /// holds them. And GameData names the dump spells only in parts, a struct
    /// and its member: look one up in the GameData, which learns them joined.
    const UNSEEN: [&str; 4] = [
        "field::POSE_COMMON",
        "field::POSE_SHOP",
        "flag::HAVE_PLAYED_EVENT_GANON_CASTLE_ADULT_FIELD_RAINBOW",
        "flag::PLAYER_STATUS_MAX_LIFE",
    ];

    #[test]
    fn the_dump_has_every_name_in_the_catalog() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let lost = lost(|hash| lookup(hash).is_some());
        assert!(lost.is_empty(), "not in the dump: {lost:?}");
    }

    /// Making a seed for 1.0.0 stops at a name only 1.1.1 has. Ask one listed
    /// here by [`ActorName::within`], and do without where it's `None`.
    #[test]
    fn the_first_build_lacks_only_these_names() {
        let Some(romfs) = crate::game::dev_dump_of(crate::game::Release::V100) else {
            return;
        };
        let tiers = [0, 1].map(|tier| dump::load(&romfs, tier).unwrap());
        let lost = lost(|h| {
            let short = SHORT.iter().any(|s| hash(s) == h);
            short || tiers.iter().any(|t| t.contains_key(&h))
        });
        let only = ["actor::FLD_OBJ_AIR_WALL_PLAYER_GENERATE_NAV_MESH_DYNAMIC"];
        assert_eq!(lost, only);
    }
}

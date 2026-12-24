//! GameData: every save flag, keyed by the murmur3 of its name. Names only
//! come back by hashing strings found elsewhere (flows, Banc, enum values).

use std::collections::HashMap;
use std::fmt::Display;
use std::num::ParseIntError;
use std::sync::RwLock;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap, KEYED, murmur3};
use ounce_romfs::Romfs;
use serde::Serialize;

pub use zootr_raw::gamedata::{PATH, document, int, raw_values};

use crate::known::{ItemName, Name, field};
use crate::value;
pub use crate::value::Input;

mod edit;
mod exps;
pub use exps::op;
pub mod heap;

pub use edit::*;

/// The Struct holding whether Link has each item, `IsGet.ITEM`.
const IS_GET: &str = "IsGet";

const POUCH: &str = "PouchData";

const STOCK: &Name = field::STOCK_NUM;

/// A GameData name's hash, or a hash as given: `0x612320f9`, or
/// `#612320f9` as `probe data` and the live log print it.
pub fn hash(name: &str) -> Result<u32> {
    Ok(written_hash(name).unwrap_or_else(|| Ok(murmur3(name)))?)
}

/// The hash `text` spells out after `0x` or `#`, `None` when it has neither.
pub fn written_hash(text: &str) -> Option<Result<u32, ParseIntError>> {
    let hex = text.strip_prefix("0x").or_else(|| text.strip_prefix('#'))?;
    Some(u32::from_str_radix(hex, 16))
}

/// The table of derived flags.
const BOOL_EXP: &Name = field::BOOL_EXP;
/// The ResetType of a flag that never resets (`NoRespawn`): Gold
/// Skulltulas, heart pieces, placed rupees. `docs/research/tokens-freestanding-pots.md`.
const NO_RESPAWN: i64 = 24;

/// Every save flag, and what's known of its name.
#[derive(Default)]
pub struct GameData {
    /// Table (`Bool`, `BoolExp`, `Enum`...) and entry, by hash.
    entries: HashMap<u32, (String, Byml)>,
    names: HashMap<u32, String>,
    /// Each per-placement flag's (Bool64bitKey's) reset type, by placement
    /// hash.
    keys: HashMap<u64, i64>,
    /// From [`labels`](crate::labels), changeable while shared.
    labels: RwLock<HashMap<u32, String>>,
}

/// What GameData says about one value.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Info {
    /// The table: `Bool`, `Enum`, `Int`...
    pub kind: String,
    /// How a value of it is edited.
    pub input: Input,
    /// `true` and `false` for a Bool, an Enum's value names in the
    /// definition's order, else empty.
    pub choices: Vec<String>,
    /// What a new game starts with, for a scalar.
    pub default: Option<String>,
}

impl Info {
    /// Refuses `value` for `name` when it isn't one of the choices, or
    /// doesn't read as the value's type.
    pub fn check(&self, name: &str, value: &str) -> Result<()> {
        ensure!(
            self.choices.is_empty() || self.choices.iter().any(|c| c == value),
            "{value} isn't a value of {name}, which takes one of: {}",
            self.choices.join(", ")
        );
        value::readable(&self.kind, value)
            .with_context(|| format!("{value} isn't a value of {name} ({})", self.kind))
    }
}

impl GameData {
    pub fn load(romfs: &Romfs) -> Result<Self> {
        Self::from_doc(&document(romfs)?)
    }

    /// [`GameData::load`], with the names the game's maps and flows spell
    /// for its entries. They take a while to gather.
    pub fn named(romfs: &Romfs) -> Result<Self> {
        let flows = crate::events::Flows::load(romfs)?;
        Ok(crate::flags::Survey::load(romfs, &flows)?.gamedata)
    }

    /// GameData from its decompressed file.
    pub fn parse(data: &[u8]) -> Result<Self> {
        Self::from_doc(&BymlDoc::parse(data).context(PATH)?)
    }

    /// The game's own GameData with `edit` made to it, as a seed makes its
    /// edits.
    pub fn edited(romfs: &Romfs, edit: impl FnOnce(&mut Byml) -> Result<()>) -> Result<Self> {
        let mut doc = document(romfs)?;
        edit(&mut doc.root)?;
        Self::from_doc(&doc)
    }

    fn from_doc(doc: &BymlDoc) -> Result<Self> {
        let mut entries = HashMap::new();
        let mut names = HashMap::new();
        let mut keys = HashMap::new();
        for (table, list) in doc
            .root
            .as_map()?
            .get("Data")
            .context("no Data")?
            .as_map()?
        {
            for e in list.as_array()? {
                let hash = int_of(e.as_map()?, "Hash").context(PATH)?;
                if table == KEYED {
                    let reset = e.as_map()?.get(&**field::RESET_TYPE_VALUE);
                    keys.insert(hash as u64, reset.map(int).transpose()?.unwrap_or(0));
                    continue;
                }
                let Ok(hash) = u32::try_from(hash) else {
                    continue;
                };
                if let Some(raw) = e.as_map()?.get(&**field::RAW_VALUES) {
                    for v in raw.as_array()? {
                        let v = v.as_string()?;
                        names.insert(murmur3(v), v.to_string());
                    }
                }
                entries.insert(hash, (table.to_string(), e.clone()));
            }
        }
        let labels = crate::labels::load(&crate::labels::path().unwrap_or_default());
        Ok(Self {
            entries,
            names,
            keys,
            labels: labels.into(),
        })
    }

    /// Each entry's table and `ResetTypeValue`: a mask of the
    /// `ResetGameData` types that clear it (bit `n` for type `n`).
    /// Placements' own flags are [`GameData::key_resets`].
    pub fn resets(&self) -> impl Iterator<Item = (u32, &str, i64)> {
        self.entries.iter().map(|(&h, (table, e))| {
            let reset = e.as_map().ok().and_then(reset_type);
            (h, table.as_str(), reset.unwrap_or(0))
        })
    }

    /// Each per-placement flag's (Bool64bitKey's) placement hash and
    /// `ResetTypeValue`.
    pub fn key_resets(&self) -> impl Iterator<Item = (u64, i64)> + '_ {
        self.keys.iter().map(|(&h, &r)| (h, r))
    }

    /// Whether placement `hash` has a per-placement flag that never resets.
    /// A pot's resets with its area, and it sets on the break, not when
    /// Link picks up the drop, so it can't say the check is done.
    pub fn has_key(&self, hash: u64) -> bool {
        self.keys.get(&hash) == Some(&NO_RESPAWN)
    }

    /// It with a key for placement `hash`, as a seed adds one.
    #[cfg(any(test, feature = "fixture"))]
    pub fn with_key(mut self, hash: u64) -> Self {
        self.keys.insert(hash, NO_RESPAWN);
        self
    }

    /// It with an entry `name` in table `kind` that holds only `field`, for a
    /// fake game.
    #[cfg(any(test, feature = "fixture"))]
    fn with_entry(mut self, kind: &str, name: &str, field: &Name, value: Byml) -> Self {
        let entry = [((&**field).into(), value)].into_iter().collect();
        let hash = murmur3(name);
        self.entries.insert(hash, (kind.into(), Byml::Map(entry)));
        self.names.insert(hash, name.into());
        self
    }

    /// It with a Bool `name`, false by default, for a fake game.
    #[cfg(any(test, feature = "fixture"))]
    pub fn with_bool(self, name: &str) -> Self {
        self.with_entry("Bool", name, field::DEFAULT_VALUE, Byml::Bool(false))
    }

    /// It with an Enum `name` of `values`, in order, for a fake game.
    #[cfg(any(test, feature = "fixture"))]
    pub fn with_enum(self, name: &str, values: &[&str]) -> Self {
        let raw = values.iter().map(|v| Byml::String((*v).into()));
        self.with_entry("Enum", name, field::RAW_VALUES, Byml::Array(raw.collect()))
    }

    /// It with a Struct `name` whose members, named `members`, are values
    /// it has no entry for, for a fake game.
    #[cfg(any(test, feature = "fixture"))]
    pub fn with_struct(mut self, name: &str, members: &[&str]) -> Self {
        let member = |m: &&str| {
            let hash = Byml::U32(murmur3(m));
            let fields = [("Hash".into(), hash.clone()), ("Value".into(), hash)];
            Byml::Map(fields.into_iter().collect())
        };
        for m in members {
            self.names.insert(murmur3(m), (*m).into());
        }
        let members = Byml::Array(members.iter().map(member).collect());
        self.with_entry("Struct", name, field::DEFAULT_VALUE, members)
    }

    /// Remember `name` if it hashes to an entry or enum value.
    pub fn learn(&mut self, name: &str) {
        let h = murmur3(name);
        if self.entries.contains_key(&h) {
            self.names.entry(h).or_insert_with(|| name.to_owned());
        }
    }

    /// The name, else the hash with any label.
    pub fn name(&self, hash: u32) -> String {
        let bare = self.bare(hash);
        match self.label(hash) {
            Some(label) => format!("{bare} ({label})"),
            None => bare,
        }
    }

    /// Every entry the game names, in no order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names
            .iter()
            .filter(|(h, _)| self.entries.contains_key(h))
            .map(|(_, n)| n.as_str())
    }

    /// The name, else the hash.
    pub fn bare(&self, hash: u32) -> String {
        self.names
            .get(&hash)
            .cloned()
            .unwrap_or_else(|| format!("#{hash:08x}"))
    }

    /// Whether `name` starts as [`GameData::bare`] writes a hash: a value
    /// the game doesn't name. A change's line starts with its name.
    pub fn unnamed(name: &str) -> bool {
        let hex = name.strip_prefix('#').and_then(|h| h.get(..8));
        hex.is_some_and(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    /// Our label for a value the game doesn't name.
    pub fn label(&self, hash: u32) -> Option<String> {
        if self.names.contains_key(&hash) {
            return None;
        }
        self.labels.read().unwrap().get(&hash).cloned()
    }

    /// Label `hash` for this session, or drop its label for empty `text`.
    /// [`labels::set`](crate::labels::set) keeps it.
    pub fn set_label(&self, hash: u32, text: &str) {
        let mut labels = self.labels.write().unwrap();
        match text.trim() {
            "" => labels.remove(&hash),
            text => labels.insert(hash, text.into()),
        };
    }

    /// Whether `hash` has a name or a label, rather than a bare hash.
    pub fn known(&self, hash: u32) -> bool {
        self.names.contains_key(&hash) || self.labels.read().unwrap().contains_key(&hash)
    }

    /// [`Self::kind`] of the entry `name`.
    pub fn kind_of(&self, name: &str) -> Option<&str> {
        self.kind(murmur3(name))
    }

    /// The table an entry sits in: `Bool`, `Struct`, `Enum`...
    pub fn kind(&self, hash: u32) -> Option<&str> {
        self.entries.get(&hash).map(|(t, _)| t.as_str())
    }

    /// Every entry in one table.
    pub fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = u32> + 'a {
        self.entries
            .iter()
            .filter(move |(_, (t, _))| t == kind)
            .map(|(h, _)| *h)
    }

    /// The value names of the Enum entry `name`, in order.
    pub fn enum_values(&self, name: &str) -> Option<Vec<String>> {
        raw_values(self.entry(murmur3(name))?)
    }

    /// The type, choices and default of `name`, a GameData name or a `0x`
    /// hash. Refuses one with no entry, a name offered the names nearest it.
    pub fn info(&self, name: &str) -> Result<Info> {
        let hash = hash(name)?;
        let (kind, entry) = self.entries.get(&hash).with_context(|| {
            let hashed = hash != murmur3(name);
            let near = match hashed {
                true => String::new(),
                false => crate::nearest::offer(name, self.names()),
            };
            format!(
                "{} has no entry named or hashed {name}{near}",
                field::GAME_DATA
            )
        })?;
        let map = entry.as_map()?;
        let choices = match kind.as_str() {
            "Bool" => vec!["true".into(), "false".into()],
            "Enum" => raw_values(entry).unwrap_or_default(),
            _ => Vec::new(),
        };
        // A whole array isn't one field; its elements each are.
        let input = match kind.ends_with("Array") {
            true => Input::Read,
            false => value::input(kind),
        };
        let default = map
            .get(&**field::DEFAULT_VALUE)
            .and_then(|d| match (kind.as_str(), d) {
                ("Enum", _) => {
                    let want = i64::from(u32::try_from(int(d).ok()?).ok()?);
                    let at = (map.get("Values")?.as_array().ok()?.iter())
                        .position(|v| int(v).ok().is_some_and(|v| v & 0xffff_ffff == want))?;
                    choices.get(at).cloned()
                }
                (_, value) => crate::items::plain(value),
            });
        Ok(Info {
            kind: kind.clone(),
            input,
            choices,
            default: default.filter(|_| !kind.ends_with("Array") && kind != "Binary"),
        })
    }

    /// The entry for `hash`, if GameData has one.
    pub fn entry(&self, hash: u32) -> Option<&Byml> {
        self.entries.get(&hash).map(|(_, e)| e)
    }

    /// The save slot an entry keeps its value in: -1 for one the save
    /// never holds, which the game clears on every map load.
    pub fn save_slot(&self, hash: u32) -> Option<i64> {
        let entry = self.entry(hash)?.as_map().ok()?;
        int(entry.get(&**field::SAVE_FILE_INDEX)?).ok()
    }

    /// A Struct entry's members, as (name hash, value hash) pairs.
    pub fn members(&self, hash: u32) -> Result<Vec<(u32, u32)>> {
        let e = self
            .entry(hash)
            .with_context(|| format!("no struct {hash:08x}"))?;
        (e.as_map()?.get(&**field::DEFAULT_VALUE))
            .context("a Struct with no members")?
            .as_array()?
            .iter()
            .map(|m| {
                let m = m.as_map()?;
                Ok((int_of(m, "Hash")? as u32, int_of(m, "Value")? as u32))
            })
            .collect()
    }

    /// Every entry's hash, in no order.
    pub fn hashes(&self) -> impl Iterator<Item = u32> + '_ {
        self.entries.keys().copied()
    }
}

/// The integer in map `m`'s field `key`, which a damaged file may lack.
fn int_of(m: &BymlMap, key: &str) -> Result<i64> {
    int(m.get(key).with_context(|| format!("no {key}"))?)
}

/// Entry `e`'s `ResetTypeValue`, when it has one that's a number.
fn reset_type(e: &BymlMap) -> Option<i64> {
    int(e.get(&**field::RESET_TYPE_VALUE)?).ok()
}

/// The value that says Link holds an actor: its pouch's `StockNum`, or
/// `IsGet` for what the pouch doesn't keep.
pub fn held_key(gd: &GameData) -> Result<impl Fn(&str) -> u32 + use<>> {
    let stock: HashMap<u32, u32> = stock_keys(gd)?.into_iter().collect();
    Ok(move |actor: &str| held_in(&stock, actor))
}

/// [`held_key`]'s value for `actor`, from [`stock_keys`] already read.
pub fn held_in(stock: &HashMap<u32, u32>, actor: &str) -> u32 {
    let count = stock.get(&murmur3(actor)).copied();
    count.unwrap_or_else(|| got_key(actor))
}

/// Each pouch actor's hash and the hash of its `StockNum` Int.
pub fn stock_keys(gd: &GameData) -> Result<Vec<(u32, u32)>> {
    (gd.members(murmur3(POUCH))?.into_iter())
        .map(|(actor, entry)| Ok((actor, stock_num(gd, actor, entry)?)))
        .collect()
}

/// The hash of the `StockNum` in `actor`'s pouch struct `entry`.
fn stock_num(gd: &GameData, actor: u32, entry: u32) -> Result<u32> {
    let stock = murmur3(STOCK);
    let found = gd.members(entry)?.into_iter().find(|&(m, _)| m == stock);
    let (_, value) = found.with_context(|| format!("{actor:08x} has no {STOCK}"))?;
    Ok(value)
}

/// The hash of `item`'s pouch count, when it has one. Songs and the like
/// are owned by their `IsGet` alone.
pub fn stock(gd: &GameData, item: &ItemName) -> Result<Option<u32>> {
    let hash = murmur3(item);
    let mut pouch = gd.members(murmur3(POUCH))?.into_iter();
    let found = pouch.find(|&(actor, _)| actor == hash);
    found
        .map(|(actor, entry)| stock_num(gd, actor, entry))
        .transpose()
}

/// The name of `item`'s `IsGet`, which says Link has had one.
pub fn got_flag(item: impl Display) -> String {
    format!("{IS_GET}.{item}")
}

/// The name of `item`'s pouch count, its `StockNum`.
pub fn stock_flag(item: impl Display) -> String {
    format!("{POUCH}.{item}.{STOCK}")
}

/// The hash of `item`'s [`got_flag`].
pub fn got_key(item: impl Display) -> u32 {
    murmur3(got_flag(item))
}

/// The item whose [`got_flag`] `name` is, `None` for any other entry.
pub fn got_item(name: &str) -> Option<&str> {
    name.strip_prefix(IS_GET)?.strip_prefix('.')
}

/// Whether the game has an `IsGet` flag for `item`.
pub fn has_got_flag(gd: &GameData, item: &ItemName) -> bool {
    gd.kind(got_key(item)).is_some()
}

/// `gd` with a pouch of no stocks and an `IsGet` flag for each of
/// `items`, so a give takes each, for a fake game.
#[cfg(any(test, feature = "fixture"))]
pub fn givable(gd: GameData, items: &[&ItemName]) -> GameData {
    let pouched = gd.with_struct(POUCH, &[]);
    (items.iter()).fold(pouched, |gd, item| gd.with_bool(&got_flag(item)))
}

/// Each chest's opened flag, a Bool known only by its hash, by the chest's
/// placement hash.
pub fn chest_flags(gd: &GameData) -> Result<impl Fn(u64) -> Option<u32>> {
    let chests: HashMap<u32, u32> = gd
        .members(crate::saved::OPENED_CHESTS.id())?
        .into_iter()
        .collect();
    Ok(move |hash: u64| chests.get(&murmur3(hash.to_string())).copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::flag;
    use oot_api::{Check, GotoHyruleCastle, Step};

    #[test]
    fn a_hash_is_taken_as_printed() {
        let h = 0x612320f9;
        assert_eq!(hash("0x612320f9").unwrap(), h);
        assert_eq!(hash("#612320f9").unwrap(), h);
        assert_eq!(
            hash("IsGet.Item_Fake").unwrap(),
            murmur3(b"IsGet.Item_Fake")
        );
        assert!(hash("#nothex").is_err());
    }

    #[test]
    fn a_bare_hash_is_unnamed_whatever_follows_it() {
        let gd = GameData::default().with_bool("FakeFlag_Done");
        let bare = gd.bare(0x612320f9);
        assert!(GameData::unnamed(&bare));
        assert!(GameData::unnamed(&format!("{bare}[3] 0 -> 1")));
        assert!(!GameData::unnamed(&gd.bare(murmur3(b"FakeFlag_Done"))));
        assert!(!GameData::unnamed("#FakeLabel"));
        assert!(!GameData::unnamed("FakeRupees 0 -> 20"));
    }

    #[test]
    fn knows_each_placements_own_flag() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        // A rock's key resets with its area, and a chest's opened flag is no
        // key.
        assert!(gd.has_key(Check::KFGSHouseOfTwins.hash()));
        assert!(gd.has_key(Check::ZFIcebergFreestandingPoH.hash()));
        assert!(!gd.has_key(Check::KFRockCircleChildRock4.hash()));
        assert!(!gd.has_key(0x316d8a20));
    }

    #[test]
    fn a_label_shows_next_to_the_hash() {
        let gd = GameData {
            labels: crate::labels::built_in().into(),
            ..Default::default()
        };
        assert!(gd.name(0xc66e58f2).starts_with("#c66e58f2 (rupees"));
        assert!(gd.known(0xc66e58f2));
        assert_eq!(gd.name(1), "#00000001");
        assert!(!gd.known(1));
        gd.set_label(1, "one");
        assert_eq!(gd.name(1), "#00000001 (one)");
        gd.set_label(1, " ");
        assert!(!gd.known(1));
    }

    /// A damaged file is an error that says what it lacks, not a panic.
    #[test]
    fn an_entry_missing_a_field_is_an_error() {
        needs_names!();
        let map = |fields: &[(&str, Byml)]| {
            let fields = fields.iter().map(|(k, v)| ((*k).into(), v.clone()));
            Byml::Map(fields.collect())
        };
        let data = map(&[("Bool", Byml::Array(vec![map(&[])]))]);
        let doc = BymlDoc {
            root: map(&[("Data", data)]),
            endian: roead::Endian::Little,
            version: 7,
        };
        let said = GameData::parse(&doc.to_binary()).err().unwrap();
        assert!(format!("{said:#}").contains("no Hash"), "{said:#}");
        for member in [map(&[]), map(&[("Hash", Byml::U32(1))])] {
            let members = Byml::Array(vec![member]);
            let gd = GameData::default().with_entry(
                "Struct",
                "FakeStruct",
                field::DEFAULT_VALUE,
                members,
            );
            assert!(gd.members(murmur3(b"FakeStruct")).is_err());
        }
    }

    fn dump() -> Option<GameData> {
        Some(GameData::load(&crate::game::dev_dump()?).unwrap())
    }

    #[test]
    fn a_bool_offers_true_and_false() {
        let Some(gd) = dump() else { return };
        let info = gd.info(flag::HYRULE_FIELD_ARRIVE_ENTRANCE).unwrap();
        assert_eq!(info.kind, "Bool");
        assert_eq!(info.input, Input::Choice);
        assert_eq!(info.choices, ["true", "false"]);
        assert_eq!(info.default.as_deref(), Some("false"));
    }

    /// Where the castle's quest step is saved.
    fn castle() -> String {
        let castle = crate::known::flow::GOTO_HYRULE_CASTLE;
        format!("{}{castle}", crate::game::SAVED)
    }

    #[test]
    fn an_enum_offers_its_values_in_order() {
        let Some(gd) = dump() else { return };
        let info = gd.info(&castle()).unwrap();
        assert_eq!(info.kind, "Enum");
        assert_eq!(info.input, Input::Choice);
        let first = [
            GotoHyruleCastle::NotReady,
            GotoHyruleCastle::Ready,
            GotoHyruleCastle::Step01,
            GotoHyruleCastle::Step02,
        ];
        assert_eq!(info.choices[..4], first.map(Step::name));
        let last = info.choices.last().map(String::as_str);
        assert_eq!(last, Some(GotoHyruleCastle::Complete.name()));
        assert_eq!(
            info.default.as_deref(),
            Some(GotoHyruleCastle::NotReady.name())
        );
        // The same entry by its hash.
        assert_eq!(gd.info("0xdb89c1a9").unwrap(), info);
    }

    #[test]
    fn an_int_has_no_choices_but_a_default() {
        let Some(gd) = dump() else { return };
        let info = gd.info(flag::PLAYER_STATUS_CURRENT_RUPEE).unwrap();
        assert_eq!(info.kind, "Int");
        assert_eq!(info.input, Input::Number);
        assert!(info.choices.is_empty());
        assert_eq!(info.default.as_deref(), Some("0"));
        info.check(flag::PLAYER_STATUS_CURRENT_RUPEE, "17").unwrap();
    }

    #[test]
    fn a_value_outside_the_choices_is_refused_naming_them() {
        let Some(gd) = dump() else { return };
        let enums = gd.info(&castle()).unwrap();
        enums
            .check(&castle(), GotoHyruleCastle::Step01.name())
            .unwrap();
        let said = enums.check(&castle(), "Step1").unwrap_err().to_string();
        assert!(
            said.starts_with(&format!("Step1 isn't a value of {}", castle())),
            "{said}"
        );
        let first = [
            GotoHyruleCastle::NotReady,
            GotoHyruleCastle::Ready,
            GotoHyruleCastle::Step01,
        ];
        assert!(said.contains(&first.map(Step::name).join(", ")), "{said}");
        let bools = gd.info(flag::HYRULE_FIELD_ARRIVE_ENTRANCE).unwrap();
        let said = bools
            .check(flag::HYRULE_FIELD_ARRIVE_ENTRANCE, "yes")
            .unwrap_err()
            .to_string();
        assert!(said.ends_with("one of: true, false"), "{said}");
        assert!(gd.info("NoSuchName").is_err());
    }

    #[test]
    fn a_name_with_no_entry_is_offered_the_nearest() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // The names come with the survey of the maps and flows.
        let gd = GameData::named(&romfs).unwrap();
        let name = flag::PLAYER_STATUS_CURRENT_RUPEE.get();
        let typo = &name[..name.len() - 1];
        let said = gd.info(typo).unwrap_err().to_string();
        let words = format!("has no entry named or hashed {typo}. Nearest: ");
        assert!(said.contains(&words) && said.contains(name), "{said}");
    }
}

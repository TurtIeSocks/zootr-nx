//! Room files, under `areas/<place>/` (logic layout spec, [`tree`]): a
//! dungeon's rooms, `room-NN-<name>/`, and an overworld area's maps, one
//! room each. Each leaf holds the files `zootr logic derive` writes,
//! `<kind>.derived.toml`, and yours, `<kind>.toml`, written from playtests,
//! beside it or in a folder above. Only NN keys a room: the name is for
//! people. An entry of yours replaces the derived entry with its key, and
//! one whose key no leaf below it derives is an error (room reach spec).
//! One without evidence is a guess.
//!
//! An entry of yours that names a spot on the floor (`from`, `to` or
//! `at`) isn't laid over anything here: derive reads it, checks it
//! against the level and writes what it makes into the derived files
//! (puzzle links spec).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};
use oot_api::Ability;
use schemars::JsonSchema;
use serde::Deserialize;

use super::Expr;
use super::data::{Origin, debug_but_origin};
use super::files::always;

pub mod areas;
pub mod draw;
pub mod edit;
pub mod gated;
pub(crate) mod heat;
pub mod key_rules;
pub(in crate::rules) mod labels;
mod layer;
pub(in crate::rules) mod load;
mod locks;
mod named;
mod parse;
mod pins;
pub(in crate::rules) mod spots;
pub mod tree;
pub mod write;
pub(super) use layer::overlay;
pub(super) use load::load;
pub(in crate::rules) use locks::says_small_key;
pub(super) use named::check_book_water;
pub use named::names_water;
pub(super) use parse::{rule, unique};
pub use spots::{FloorClaim, Grotto, Part, PartName, Point, SpotLink, Spots, UNDER, Wall};
pub use tree::{Place, Water, place_of};

/// The part of a room a file means when it names none: its largest
/// (room parts spec).
pub const MAIN: Key = Key(0);

/// A part's key, by area, largest first: `a` to `z`, then `aa`, `ab` on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(pub u16);

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (mut n, mut out) = (usize::from(self.0) + 1, vec![]);
        while n > 0 {
            n -= 1;
            out.push(b'a' + (n % 26) as u8);
            n /= 26;
        }
        out.reverse();
        f.write_str(std::str::from_utf8(&out).map_err(|_| std::fmt::Error)?)
    }
}

impl std::str::FromStr for Key {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_lowercase()) {
            bail!("`{s}` is no part key (a, b, ..., z, aa, ab)");
        }
        let n = (s.bytes()).try_fold(0usize, |n, b| {
            n.checked_mul(26)?.checked_add(usize::from(b - b'a') + 1)
        });
        let n = n.and_then(|n| u16::try_from(n - 1).ok());
        n.map(Key)
            .with_context(|| format!("no room has a part `{s}`"))
    }
}

impl JsonSchema for Key {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Key".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string", "pattern": "^[a-z]+$" })
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Whether the data file at `path` is a room file, a kinds file or the
/// holders' labels.
pub fn claims(path: &str) -> bool {
    path.starts_with(tree::AREAS) || super::kinds::claims(path) || path == labels::FILE
}

/// A room file. It reads through `spots::RawFile`, which holds the
/// defaults and refuses unknown fields.
#[derive(Debug, Deserialize)]
#[serde(try_from = "spots::RawFile")]
pub struct RoomFile {
    /// The game's own `DungeonRoom` number.
    pub room: u32,
    /// Its name in words, from its leaf's folder ([`tree::room_name`]).
    pub name: String,
    /// Scorching in the game's data: each way in from another room asks
    /// the Goron Tunic (`heat`).
    pub hot: bool,
    pub link: Vec<Link>,
    pub check: Vec<Check>,
    pub flag: Vec<Flag>,
    pub knowledge: Vec<Knowledge>,
    /// The exits placed in the room.
    pub exit: Vec<Spot>,
    /// The spots Link lands on in the room.
    pub arrival: Vec<Spot>,
    /// Links between two spots: a puzzle, a floor that gives way.
    pub spot_link: Vec<SpotLink>,
    /// Floor no room had, claimed for this one.
    pub floor: Vec<FloorClaim>,
    /// Its parts, when it has more than one (room parts spec).
    pub part: Vec<Part>,
    /// Its parts' names in words, yours.
    pub part_name: Vec<PartName>,
    /// Walls the collision misses (confirmed walls spec).
    pub wall: Vec<Wall>,
    /// The soils the child plants a bean in here.
    pub bean: Vec<Bean>,
    /// The silver rupees Link takes from here.
    pub rupee: Vec<Rupee>,
    /// The markers that set the water's level here.
    pub level: Vec<Level>,
    /// What Link pushes or pulls here, recorded by hand.
    pub pushable: Vec<Pushable>,
    /// The grottos under its holes, derived alone.
    pub grotto: Vec<Grotto>,
}

impl RoomFile {
    /// The part `name` names: the one standing at its spot, if it has one
    /// and a part still stands there, else its key.
    pub fn part_named(&self, name: &PartName) -> Option<Key> {
        match name.at {
            None => Some(name.part),
            Some(at) => (self.part.iter()).find(|p| p.at == at).map(|p| p.key),
        }
    }

    /// Each part's name in words, by key. A name pinned to a spot no part
    /// stands at now names nothing: a derive moved its part.
    pub fn part_names(&self) -> BTreeMap<Key, &str> {
        (self.part_name.iter())
            .filter_map(|n| Some((self.part_named(n)?, n.name.as_str())))
            .collect()
    }

    /// Every rule in it, with its entry's key and where that's written.
    pub fn rules(&self) -> impl Iterator<Item = (&Expr, String, &Origin)> {
        fn of<T: Entry>(entries: &[T]) -> impl Iterator<Item = (&Expr, String, &Origin)> {
            (entries.iter()).filter_map(|e| Some((e.rule()?.1, e.key(), e.origin())))
        }
        (of(&self.link).chain(of(&self.spot_link)))
            .chain(of(&self.check))
            .chain(of(&self.flag))
            .chain(of(&self.bean))
            .chain(of(&self.rupee))
            .chain(of(&self.level))
    }

    /// The keys of its parts: [`MAIN`] alone for a room of one part.
    pub fn parts(&self) -> BTreeSet<Key> {
        std::iter::once(MAIN)
            .chain(self.part.iter().map(|p| p.key))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Via {
    Walk,
    Door,
    Drop,
    Step,
    Climb,
    Crawl,
    Jump,
    Hover,
    Hookshot,
    Longshot,
    Swim,
    Dive,
    Sink,
    /// One way: the floor gives way under Link.
    Fall,
    /// A scene moves Link.
    Event,
    /// A moving floor carries Link along its rail.
    Ride,
}

impl Via {
    /// As a room file writes it.
    pub fn word(self) -> &'static str {
        match self {
            Via::Walk => "walk",
            Via::Door => "door",
            Via::Drop => "drop",
            Via::Step => "step",
            Via::Climb => "climb",
            Via::Crawl => "crawl",
            Via::Jump => "jump",
            Via::Hover => "hover",
            Via::Hookshot => "hookshot",
            Via::Longshot => "longshot",
            Via::Swim => "swim",
            Via::Dive => "dive",
            Via::Sink => "sink",
            Via::Fall => "fall",
            Via::Event => "event",
            Via::Ride => "ride",
        }
    }

    /// The ability word going this way takes on top of what stands on
    /// it: a crawl is a child's, a pull the hookshot's.
    pub fn tool(self) -> Option<&'static str> {
        match self {
            Via::Crawl => Some("child"),
            Via::Hover => Some(Ability::HoverBoots.word()),
            Via::Hookshot => Some(Ability::Hookshot.word()),
            Via::Longshot => Some(Ability::Longshot.word()),
            Via::Swim => Some(Ability::Swim.word()),
            Via::Sink => Some(Ability::IronBoots.word()),
            Via::Jump => Some(Ability::Jump.word()),
            _ => None,
        }
    }
}

impl std::str::FromStr for Via {
    type Err = anyhow::Error;

    /// A way by the word a room file writes ([`Via::word`]).
    fn from_str(s: &str) -> Result<Self> {
        Via::deserialize(serde::de::IntoDeserializer::into_deserializer(s))
            .map_err(|e: serde::de::value::Error| anyhow::anyhow!("{e}"))
    }
}

/// One part of this room to a part of another, or of this one.
#[derive(Clone)]
pub struct Link {
    /// The part of this room it leaves from.
    pub from: Key,
    pub to: u32,
    pub to_part: Key,
    /// The spots of yours that pin `from` and `to_part` (`pins`).
    pub from_at: Option<Point>,
    pub to_at: Option<Point>,
    pub needs: String,
    pub via: Via,
    pub why: String,
    /// Nothing measured settles it yet.
    pub guess: bool,
    /// Switched off: `expr` is `never`, and `needs` the rule it had.
    pub off: bool,
    pub evidence: Vec<String>,
    pub expr: Expr,
    pub origin: Origin,
}

debug_but_origin!(Link {
    from,
    to,
    to_part,
    from_at,
    to_at,
    needs,
    via,
    why,
    guess,
    off,
    evidence,
    expr
});

#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub hash: u64,
    /// Its name for players (`check_names`), filled in at load. A file
    /// writes one only for a check players have no name for.
    #[serde(default)]
    pub name: String,
    /// Its own rule. Empty only in a moved place's drawn file, with `why`:
    /// then it takes its kind's need (hand-owned places spec, A1).
    #[serde(default)]
    pub needs: String,
    #[serde(default)]
    pub why: String,
    /// The superset of the tools there, since nothing settled it.
    #[serde(default)]
    pub guess: bool,
    #[serde(default)]
    pub evidence: Vec<String>,
    /// Why a quest step gate the rule names no word for is always met
    /// by the time Link reaches it (`zootr logic quest-gates`).
    #[serde(rename = "quest-gate-ok")]
    pub quest_gate_ok: Option<String>,
    /// The part of the room it stands in, when not [`MAIN`].
    pub part: Option<Key>,
    /// The spot derive wrote for `part` (`pins`): yours names it beside
    /// the letter, which a rederive may give another part.
    #[serde(rename = "part-at")]
    pub part_at: Option<Point>,
    /// One of yours, laid over the derived entry.
    #[serde(skip)]
    pub confirmed: bool,
    /// The derived entry one of yours replaced, for dev mode's card.
    #[serde(skip)]
    pub replaced: Option<Box<Check>>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

// Its name is what players see (`check_names`), not what the entry says.
debug_but_origin!(Check {
    hash,
    needs,
    why,
    guess,
    evidence,
    quest_gate_ok,
    part,
    part_at,
    confirmed,
    expr
} but { name, replaced });

/// A GameData flag Link sets once he reaches the room and meets `needs`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Flag {
    pub hash: u32,
    pub name: String,
    pub needs: String,
    pub why: String,
    #[serde(default)]
    pub guess: bool,
    #[serde(default)]
    pub evidence: Vec<String>,
    /// Where it's set, for one derive can't trace (an event): derive
    /// checks the spot and writes the flag into the baseline.
    pub at: Option<Point>,
    /// The part of the room it's set in, when not [`MAIN`].
    pub part: Option<Key>,
    /// The spot derive wrote for `part` (`pins`): yours names it beside
    /// the letter, which a rederive may give another part.
    #[serde(rename = "part-at")]
    pub part_at: Option<Point>,
    /// The enemies among its setters whose kind the seed may draw anew,
    /// by placement: what its rule's `defeat` asks to beat.
    #[serde(default)]
    pub defeats: Vec<u64>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Flag {
    hash,
    name,
    needs,
    why,
    guess,
    evidence,
    at,
    part,
    part_at,
    defeats,
    expr
});

impl Check {
    /// Whether it has a rule of its own, not its kind's.
    pub fn own(&self) -> bool {
        !self.needs.is_empty()
    }
}

impl Flag {
    /// How rules name it: `flag:#1a2b3c4d`.
    pub fn word(&self) -> String {
        format!("#{:08x}", self.hash)
    }
}

/// A block, statue, grave or other thing Link grabs to push or pull, as
/// a confirmed file records it (blocks and webs spec, revision 1):
/// `moved` when a route moves it and a rule asks `push` for that, not
/// when it only stands in the way.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pushable {
    pub hash: u64,
    pub moved: bool,
    /// For people and the shuffle audit: nothing reads it back.
    pub why: String,
    pub evidence: Vec<String>,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Pushable {
    hash,
    moved,
    why,
    evidence
});

/// A soft soil the child plants a bean in, once he reaches it and meets
/// `needs`: what `bean:<name>` names, the adult's ride from that soil
/// (overworld reach spec, decision 5).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bean {
    /// The soil's placement, the same in both age maps.
    pub soil: u64,
    /// What rules call it, `bean:<name>`: its area as check names shorten
    /// it, and where in the area when it has two (`dmc`, `lw-bridge`). A
    /// soil with no name yet goes by its placement.
    pub name: Option<String>,
    pub needs: String,
    /// For people: logic reads its needs.
    pub why: String,
    #[serde(default)]
    pub guess: bool,
    #[serde(default)]
    pub evidence: Vec<String>,
    /// The part of the room it's in, when not [`MAIN`].
    pub part: Option<Key>,
    /// The spot derive wrote for `part` (`pins`): yours names it beside
    /// the letter, which a rederive may give another part.
    #[serde(rename = "part-at")]
    pub part_at: Option<Point>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Bean {
    soil,
    name,
    needs,
    why,
    guess,
    evidence,
    part,
    part_at,
    expr
});

impl Bean {
    /// Its name, or its soil's placement while it has none.
    pub fn id(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.soil.to_string())
    }

    /// How rules name its ride: `bean:<name>`.
    pub fn word(&self) -> String {
        format!("{BEAN}{}", self.id())
    }

    /// Where its soil is, as the app says it: `lw-bridge` is "LW Bridge".
    pub fn place(&self) -> String {
        let part = |p: &str| match p.len() {
            0..=3 => p.to_uppercase(),
            _ => p[..1].to_uppercase() + &p[1..],
        };
        self.id().split('-').map(part).collect::<Vec<_>>().join(" ")
    }
}

/// The prefix of a bean's word.
pub const BEAN: &str = "bean:";

/// The prefix of a small-key door's word: `lock:` and its id, the lower
/// hash of its door's chain locks (`keys::doors`).
pub const LOCK: &str = "lock:";

/// A silver rupee a counter links, taken once Link reaches its part and
/// meets `needs`: what `rupee:<hash>` names, and with vanilla rupees its
/// puzzle's `silver:<slug>` is its five (silver rupee counters spec).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rupee {
    /// The rupee's placement.
    pub rupee: u64,
    /// Its puzzle's slug, as `silver:<slug>` names it.
    pub puzzle: String,
    pub needs: String,
    /// For people: logic reads its needs.
    pub why: String,
    #[serde(default)]
    pub guess: bool,
    #[serde(default)]
    pub evidence: Vec<String>,
    /// The part of the room it's taken from, when not [`MAIN`].
    pub part: Option<Key>,
    /// The spot derive wrote for `part` (`pins`): yours names it beside
    /// the letter, which a rederive may give another part.
    #[serde(rename = "part-at")]
    pub part_at: Option<Point>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Rupee {
    rupee,
    puzzle,
    needs,
    why,
    guess,
    evidence,
    part,
    part_at,
    expr
});

impl Rupee {
    /// How rules name it: `rupee:<hash>`.
    pub fn word(&self) -> String {
        format!("{RUPEE}{}", self.rupee)
    }
}

/// The prefix of a silver rupee's word.
pub const RUPEE: &str = "rupee:";

/// A marker that sets its dungeon's water to `level` once Link reaches
/// its part and meets `needs`, like a tablet the Lullaby is played at
/// (Water Temple levels spec). Logic reads it as the way from each other
/// level's copy of its part to this level's: the only way between them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Level {
    /// The level it sets: one of its place's `[water]` levels.
    pub level: String,
    /// The marker's placement.
    pub marker: u64,
    pub needs: String,
    /// For people: logic reads its needs.
    pub why: String,
    #[serde(default)]
    pub evidence: Vec<String>,
    /// The part of the room it's in, when not [`MAIN`].
    pub part: Option<Key>,
    /// The spot derive wrote for `part` (`pins`): yours names it beside
    /// the letter, which a rederive may give another part.
    #[serde(rename = "part-at")]
    pub part_at: Option<Point>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Level {
    level,
    marker,
    needs,
    why,
    evidence,
    part,
    part_at,
    expr
});

/// The prefix of a water level's word.
pub const WATER: &str = "water:";

/// A way past the margin, for a later logic tier: a route to a room
/// (`to` and `via`), or another way to get a check (`check`). Logic
/// ignores it.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Knowledge {
    pub to: Option<u32>,
    pub via: Option<Via>,
    pub check: Option<u64>,
    pub why: String,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Knowledge {
    to,
    via,
    check,
    why,
    evidence
});

impl Knowledge {
    /// What it leads to, as the audit says it.
    pub fn what(&self) -> String {
        match (self.to, self.via, self.check) {
            (Some(to), Some(via), None) => format!("to {to} ({})", via.word()),
            (None, None, Some(check)) => format!("check {check}"),
            _ => "a route (to, via) or a check, not both".into(),
        }
    }

    fn shaped(&self) -> Result<()> {
        let route = self.to.is_some() && self.via.is_some() && self.check.is_none();
        let check = self.to.is_none() && self.via.is_none() && self.check.is_some();
        ensure!(route || check, "knowledge needs `to` and `via`, or `check`");
        Ok(())
    }
}

/// An exit or a spot Link lands on, keyed by [`spot`].
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub hash: u32,
    /// For people: logic keys a spot by its hash.
    pub name: String,
    /// The part of the room it's in, when not [`MAIN`].
    pub part: Option<Key>,
    /// The spot derive wrote for `part` (`pins`): yours names it beside
    /// the letter, which a rederive may give another part.
    #[serde(rename = "part-at")]
    pub part_at: Option<Point>,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Spot {
    hash,
    name,
    part,
    part_at,
    evidence
});

/// The key of a spot in a map, an exit's by where it leads: the same for
/// an exit and the spot it lands on.
pub fn spot(map: &str, spot: &str) -> u32 {
    ounce_formats::murmur3(format!("{map}/{spot}"))
}

/// A part named by an entry, or [`MAIN`].
pub fn part_of(part: Option<Key>) -> Key {
    part.unwrap_or(MAIN)
}

/// A room and part as a file writes it: `12`, or `12b` past the main part.
pub fn room_part(room: u32, part: Key) -> String {
    match part {
        MAIN => room.to_string(),
        p => format!("{room}{p}"),
    }
}

/// An entry one of yours can replace, by its key.
pub trait Entry {
    fn key(&self) -> String;
    fn evidence(&self) -> &[String];
    /// Where it's written.
    fn origin(&self) -> &Origin;
    /// The key it also answers to when a confirmed entry names no part:
    /// a confirmed file names parts by spot, never by letter.
    fn loose(&self) -> Option<String> {
        None
    }
    /// What it keeps of the baseline entry it replaces: the parts the
    /// confirmed entry left unnamed.
    fn adopt(&mut self, _base: &Self) {}
    /// A copy, for an entry that replaces each of several baseline
    /// entries: a confirmed room link over each part's link to that room.
    fn copy(&self) -> Option<Self>
    where
        Self: Sized,
    {
        None
    }
    /// Its rule, as written and parsed, where it has one.
    fn rule(&self) -> Option<(&str, &Expr)> {
        None
    }
    /// A confirmed entry with no evidence: a guess where it can be one.
    fn unproven(&mut self) -> Result<()> {
        bail!(
            "{}: confirmed {} has no evidence",
            self.origin(),
            self.key()
        )
    }
    /// A confirmed entry as it counts: unproven when it has no evidence.
    fn settle(&mut self) -> Result<()> {
        match self.evidence().is_empty() {
            true => self.unproven(),
            false => Ok(()),
        }
    }
}

impl Entry for Link {
    fn unproven(&mut self) -> Result<()> {
        self.guess = true;
        Ok(())
    }
    fn rule(&self) -> Option<(&str, &Expr)> {
        Some((&self.needs, &self.expr))
    }
    fn key(&self) -> String {
        let to = room_part(self.to, self.to_part);
        match self.from {
            MAIN => format!("link to {to} by {:?}", self.via),
            f => format!("link from {f} to {to} by {:?}", self.via),
        }
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
    fn loose(&self) -> Option<String> {
        Some(format!("link to {} by {:?}", self.to, self.via))
    }
    fn adopt(&mut self, base: &Self) {
        (self.from, self.to_part) = (base.from, base.to_part);
    }
    fn copy(&self) -> Option<Self> {
        Some(self.clone())
    }
}

impl Entry for Check {
    fn unproven(&mut self) -> Result<()> {
        self.guess = true;
        Ok(())
    }
    fn rule(&self) -> Option<(&str, &Expr)> {
        Some((&self.needs, &self.expr))
    }
    fn key(&self) -> String {
        format!("check {}", self.hash)
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
    /// A check stands in each part of its map it's taken from: a
    /// confirmed entry stands for each.
    fn loose(&self) -> Option<String> {
        Some(self.key())
    }
    fn adopt(&mut self, base: &Self) {
        self.part = self.part.or(base.part);
        if self.name.is_empty() {
            self.name.clone_from(&base.name);
        }
        self.replaced = match base.confirmed {
            true => base.replaced.clone(),
            false => Some(Box::new(base.clone())),
        };
    }
    fn copy(&self) -> Option<Self> {
        Some(self.clone())
    }
}

impl Entry for Flag {
    fn unproven(&mut self) -> Result<()> {
        self.guess = true;
        Ok(())
    }
    fn rule(&self) -> Option<(&str, &Expr)> {
        Some((&self.needs, &self.expr))
    }
    fn key(&self) -> String {
        format!("flag {}", self.word())
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
    fn adopt(&mut self, base: &Self) {
        self.part = self.part.or(base.part);
        // Confirmed files name no placement: a confirmed `defeat` beats
        // the enemies derive found setting the flag.
        if self.defeats.is_empty() && crate::rules::defeat::asks(&self.expr) {
            self.defeats = base.defeats.clone();
        }
    }
}

impl Entry for Bean {
    fn rule(&self) -> Option<(&str, &Expr)> {
        Some((&self.needs, &self.expr))
    }
    fn unproven(&mut self) -> Result<()> {
        self.guess = true;
        Ok(())
    }
    fn key(&self) -> String {
        format!("bean {}", self.soil)
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
    fn adopt(&mut self, base: &Self) {
        self.name = self.name.take().or_else(|| base.name.clone());
        self.part = self.part.or(base.part);
    }
}

impl Entry for Rupee {
    fn unproven(&mut self) -> Result<()> {
        self.guess = true;
        Ok(())
    }
    fn rule(&self) -> Option<(&str, &Expr)> {
        Some((&self.needs, &self.expr))
    }
    fn key(&self) -> String {
        format!("rupee {}", self.rupee)
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
    fn adopt(&mut self, base: &Self) {
        self.part = self.part.or(base.part);
    }
}

impl Entry for Level {
    fn rule(&self) -> Option<(&str, &Expr)> {
        Some((&self.needs, &self.expr))
    }
    fn key(&self) -> String {
        format!("level {}", self.marker)
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
    fn adopt(&mut self, base: &Self) {
        self.part = self.part.or(base.part);
    }
}

impl Entry for Spot {
    fn key(&self) -> String {
        format!("spot #{:08x}", self.hash)
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
    fn adopt(&mut self, base: &Self) {
        self.part = self.part.or(base.part);
    }
}

impl Entry for Knowledge {
    fn key(&self) -> String {
        format!("knowledge {}", self.what())
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
}

/// A derived link, check or flag rule one of yours replaced at a leaf:
/// what the derive benchmark sets against yours.
#[derive(Debug)]
pub struct Overruled {
    /// Its key at the leaf.
    pub key: String,
    /// Yours, as written and parsed.
    pub needs: String,
    pub expr: Expr,
    pub evidence: Vec<String>,
    pub origin: Origin,
    /// The derived rule it replaced, as written and parsed.
    pub derived: (String, Expr),
}

/// One room, your entries laid over its derived ones.
#[derive(Debug)]
pub struct Room {
    /// Its node in the world graph: the dungeon's, or the area map's.
    pub node: String,
    /// Its derive scope's folder, the game's spelling: the dungeon's map
    /// in kebab case ([`folder`]), or the area's ([`areas::area`]).
    pub folder: String,
    /// Its leaf's folder under the data root:
    /// `areas/dodongos-cavern/room-08-dodongo-torch-room`.
    pub leaf: String,
    pub file: RoomFile,
    /// Whether its place's derived files drive logic (`derived` in its
    /// `place.toml`).
    pub live: bool,
    /// Whether its place is hand-owned (`drawn` in its `place.toml`).
    pub drawn: bool,
    /// Its entries of yours that name a spot, for derive.
    pub spots: Spots,
    /// Each derived rule one of yours replaced here.
    pub overruled: Vec<Overruled>,
}

/// A dungeon's folder name: its map's name in kebab case.
pub fn folder(node: &str) -> String {
    let mut out = String::new();
    for c in node.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        match c {
            '_' if !out.ends_with('-') => out.push('-'),
            '_' => {}
            c => out.push(c.to_ascii_lowercase()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::map;

    #[test]
    fn a_folder_is_the_map_name_in_kebab_case() {
        assert_eq!(folder("FakeTemple"), "fake-temple");
        assert_eq!(folder("Fake_Cave"), "fake-cave");
        needs_names!();
        assert!(folder(map::INSIDE_THE_DEKU_TREE.get()).contains("deku"));
    }
}

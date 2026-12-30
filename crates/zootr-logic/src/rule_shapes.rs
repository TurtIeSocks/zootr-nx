//! The rule files as written: what each may hold, read into plain values.
//! [`crate::rules`] resolves them into its book. A rule's `era` is a
//! plain word here (`child` or `adult`); the rules read it into its age.

use schemars::JsonSchema;
use serde::Deserialize;

use toml::Spanned;

use crate::data::Origin;
use crate::debug_but_origin;
use crate::lang::Expr;

/// The need that costs nothing, as the language parses and prints it.
pub const ALWAYS: &str = "always";

/// The need nothing meets.
pub const NEVER: &str = "never";
/// Met in a randomizer, not in a Vanilla+ game
/// ([`crate::settings::NewGame::randomized`]).
pub const RANDOMIZER: &str = "randomizer";
/// The game's own moat scene, brought by beaten bosses: met or not by the
/// seed ([`crate::settings::NewGame::boss_moat`]).
pub const BOSS_MOAT: &str = "boss-moat";
/// The randomizer's, brought by the Spiritual Stones: [`BOSS_MOAT`]'s other.
pub const STONE_MOAT: &str = "stone-moat";

pub fn always() -> Expr {
    Expr::Word(ALWAYS.into())
}

/// An ability word in `abilities.toml`: its rule alone, or a table that
/// marks it a root.
#[derive(Deserialize, JsonSchema)]
#[serde(from = "AbilityEntry")]
pub struct Ability {
    pub needs: String,
    /// Whether a player reads the word itself. A word that isn't a root
    /// reads as the item its rule names, else as its rule.
    pub root: bool,
}

/// An [`Ability`] as written.
#[derive(Deserialize, JsonSchema)]
#[serde(
    untagged,
    expecting = "expected a rule, or `{ needs = \"a rule\", root = true }`"
)]
enum AbilityEntry {
    Rule(String),
    Table(AbilityTable),
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AbilityTable {
    needs: String,
    /// Whether a player reads the word itself, not what its rule names.
    #[serde(default)]
    root: bool,
}

impl From<AbilityEntry> for Ability {
    fn from(entry: AbilityEntry) -> Self {
        let (needs, root) = match entry {
            AbilityEntry::Rule(needs) => (needs, false),
            AbilityEntry::Table(t) => (t.needs, t.root),
        };
        Self { needs, root }
    }
}

/// Any rule file but `abilities.toml`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleFile {
    #[serde(default)]
    #[schemars(with = "Vec<CheckRule>")]
    pub check: Vec<Spanned<CheckRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<ExitRule>")]
    pub exit: Vec<Spanned<ExitRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<SourceRule>")]
    pub source: Vec<Spanned<SourceRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<PlaceRule>")]
    pub alternative: Vec<Spanned<PlaceRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<PlaceRule>")]
    pub inside: Vec<Spanned<PlaceRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<KeeperRule>")]
    pub keeper: Vec<Spanned<KeeperRule>>,
    #[serde(default)]
    #[schemars(with = "Vec<RawRegion>")]
    pub region: Vec<Spanned<RawRegion>>,
    #[serde(default)]
    #[schemars(with = "Vec<RideRule>")]
    pub ride: Vec<Spanned<RideRule>>,
}

/// What a shopkeeper there only by a flag needs, by the flag's GameData
/// hash, in his place's `flags.toml`: logic can't read the game's flag, so
/// his shelf's checks ask this instead. A keeper's flag with no rule fails
/// the world's build.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeeperRule {
    pub flag: String,
    pub needs: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckRule {
    pub hash: u64,
    /// Its name for players, written once (`check_names`).
    #[serde(default)]
    pub name: String,
    /// None in an entry that only names the check, or says why it's
    /// impossible or a gap, which leaves its rule to the room layer or
    /// another entry.
    pub needs: Option<String>,
    /// Where a check with no placement is, like a gift, or one whose
    /// placement isn't where Link gets it. A map's word without its age
    /// (`kakariko-village`) is every copy of the map, and leaves out `era`.
    pub place: Option<String>,
    /// Its age's map, `child` or `adult`; the rules read it into its age.
    #[schemars(extend("enum" = ["child", "adult"]))]
    pub era: Option<String>,
    /// The region of its map it stands in, past the map's own.
    pub region: Option<String>,
    /// The setting that deals the check, so it may not be dealt.
    pub setting: Option<String>,
    /// Why a quest step gate the rule names no word for is always met
    /// by the time Link reaches it (`zootr logic quest-gates`).
    #[serde(rename = "quest-gate-ok")]
    pub quest_gate_ok: Option<String>,
    /// Why no age can ever get it, read by `impossible`.
    pub impossible: Option<String>,
    /// What logic lacks to reach it, read by `impossible`'s test.
    pub gap: Option<String>,
}

/// What an exit between two maps needs, in the `links.toml` of the place
/// it leads to. The game's exits are area sensors that need nothing, so
/// each rule is an NPC, a door or a hazard on the way, written from the
/// original game and on the playtest list. A rule covers the exit in every
/// era it exists in. One the game's data doesn't have, like a boss door,
/// says it's `added`. A `from` that names a folder above a place's leaves
/// (`kakariko-village/map-adult`) leaves every map below it.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExitRule {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub added: bool,
    pub needs: String,
    /// Why a quest step gate the rule names no word for is always met
    /// by the time Link reaches it (`zootr logic quest-gates`).
    #[serde(rename = "quest-gate-ok")]
    pub quest_gate_ok: Option<String>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(ExitRule {
    from,
    to,
    added,
    needs,
    quest_gate_ok,
    expr
});

/// A way between two maps that no exit in the game's data takes, like an
/// owl's flight: from a map, or a region of it, to one of another map's
/// arrival points.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RideRule {
    pub from: String,
    /// The region of `from`'s map it leaves from, past the map's own.
    pub region: Option<String>,
    /// The arrival point of `from`'s map whose floor it leaves from, for a
    /// map that's live: a bed beside the spot Link wakes on.
    #[serde(default)]
    pub leaves: Option<String>,
    pub to: String,
    /// The start position it lands on, spelled as a region's arrivals are.
    pub lands: String,
    /// The owl that flies it (`summit`, `lake`): where Shuffle Owl Drops
    /// rolls that owl's landing, the ride lands there instead.
    #[serde(default)]
    pub owl: Option<String>,
    pub needs: String,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(RideRule {
    from,
    region,
    leaves,
    to,
    lands,
    owl,
    needs,
    expr
});

/// A rule about one place: what makes the game load its `_Alternative`
/// copy (the game's own gate is a flag logic can't evaluate), or what a
/// dungeon needs inside.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceRule {
    pub place: String,
    pub needs: String,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(PlaceRule { place, needs, expr });

/// A part of an overworld map an obstacle cuts off from another of its
/// arrival points (total entrance shuffle spec, "Overworld regions"). The
/// rest of the map is its own region, named after the map: a `[[region]]`
/// with the map's name gives it links, and it lands every arrival no other
/// region claims. The world reads neither arrivals nor links: a room
/// file's part stands for the region, and the room links join the parts.
#[derive(Clone)]
pub struct RegionRule {
    pub name: String,
    /// The map's place word without its era, like `gerudo-valley`: the
    /// region is in each era's copy of it.
    pub map: String,
    /// The start positions that land here, spelled in kebab case like
    /// `gerudo-valley-from-gerudo-fortress`. An exit placed beside one
    /// leaves from here too: the data names each arrival after the exit
    /// beside it.
    pub arrivals: Vec<String>,
    pub link: Vec<RegionLink>,
    pub origin: Origin,
}

debug_but_origin!(RegionRule {
    name,
    map,
    arrivals,
    link
});

/// A `[[region]]` as written, its links spanned.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RawRegion {
    pub name: String,
    pub map: String,
    #[serde(default)]
    pub arrivals: Vec<String>,
    #[serde(default)]
    #[schemars(with = "Vec<RegionLink>")]
    pub link: Vec<Spanned<RegionLink>>,
}

/// A way from a region to another of its map's, or to the map's own.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegionLink {
    pub to: String,
    pub needs: String,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(RegionLink { to, needs, expr });

/// Where Link gets an item that isn't shuffled yet, so logic knows, in
/// its place's `flags.toml`. An entry goes the day its source joins the
/// pool. Rules follow the original game and are on the playtest list.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceRule {
    pub name: String,
    pub place: String,
    /// Its age's map, `child` or `adult`; the rules read it into its age.
    #[schemars(extend("enum" = ["child", "adult"]))]
    pub era: String,
    /// The region of its map it stands in, past the map's own.
    pub region: Option<String>,
    /// An `item:`, `beat:` or `event:` word, or a `flag:#1a2b3c4d` a place
    /// with no room files sets (Lake Hylia's soil).
    pub item: String,
    /// Whether `item` is a flag, which the source sets.
    #[serde(skip)]
    pub flag: bool,
    pub needs: String,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(SourceRule {
    name,
    place,
    era,
    region,
    item,
    flag,
    needs,
    expr
});

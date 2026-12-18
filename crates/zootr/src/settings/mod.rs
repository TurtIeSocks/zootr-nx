//! The randomizer's options, described once so any UI can render them.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use clap::ValueEnum;
use clap::builder::{PossibleValue, PossibleValuesParser};
use serde::Serialize;
use serde_json::Value;

use crate::cutscenes::{AREAS, Skips};
use crate::entrances::Entrances;
use crate::keys;
use crate::known::Name;
use crate::presets::{self, PRESETS};
use crate::starting;

mod archipelago;
mod asked;
mod choices;
mod difficulty;
pub mod favorites;
mod fit;
mod ids;
mod layout;
mod new_game;
mod schema;
mod upgrade;
mod words;
pub use archipelago::Archipelago;
pub use asked::{Asked, favorite, list_names, option_names, read_options, setting};
pub use choices::{
    AdultJabu, Beans, Bombchus, BossEntrances, BossKeys, Bridge, ChestSize, DoorOfTime,
    DungeonEntrances, DungeonKeys, Enemies, EnemyOdds, FortressKeys, Frogs, GerudoFortress,
    IceTrapNames, IceTraps, Keys, Logic, MapsCompasses, Scrubs, ShopSlots, SilverRupees,
    StartingAge, StoneHints, Trials, part,
};
pub use difficulty::{Difficulty, Percent};
pub use fit::{barred, fit_bottles, fit_start};
pub use ids::*;
pub use layout::{GROUPS, Place, group, place};
pub use new_game::NewGame;
pub use schema::schema;
pub use upgrade::SettingsVersion;
#[cfg(any(test, feature = "fixture"))]
pub use upgrade::before_vanilla;
pub(crate) use upgrade::{OLD_PRESETS, dropped, frogs_with_gifts};
pub use upgrade::{OLD_TOGGLES, renamed, renamed_as, upgrade};
pub(crate) use words::{is_on, value_word};
pub(crate) use words::{toggles, toggles_on, valued};

/// Setting values by id. A missing id takes its default.
pub type Settings = BTreeMap<String, Value>;

/// What a setting needs of another to do anything: toggle `id` on; with
/// `not`, choice `id` at any pick but that one; with `is`, at that one;
/// with `holds`, the starting inventory `id` holding that word.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Requires {
    pub id: &'static str,
    pub not: Option<&'static str>,
    pub is: Option<&'static str>,
    pub holds: Option<&'static str>,
}

impl Requires {
    /// Toggle `id` on.
    pub const fn on(id: &'static str) -> Self {
        Self {
            id,
            not: None,
            is: None,
            holds: None,
        }
    }

    /// Choice `id` at any pick but `pick`.
    pub const fn not(id: &'static str, pick: &'static str) -> Self {
        Self {
            not: Some(pick),
            ..Self::on(id)
        }
    }

    /// Choice `id` at `pick`.
    pub const fn is(id: &'static str, pick: &'static str) -> Self {
        Self {
            is: Some(pick),
            ..Self::on(id)
        }
    }

    /// The starting inventory holding `word`.
    pub const fn holds(word: &'static str) -> Self {
        Self {
            holds: Some(word),
            ..Self::on(starting::SETTING)
        }
    }

    /// The value `id` must hold, when it's one: a toggle on, or a choice
    /// at the pick `is` names.
    pub fn value(self) -> Option<(&'static str, Value)> {
        match (self.not, self.is, self.holds) {
            (None, None, None) => Some((self.id, true.into())),
            (None, Some(pick), None) => Some((self.id, pick.into())),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SettingDef {
    pub id: String,
    pub group: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub kind: Kind,
    /// When the parent is on, this one is too, whatever its own value.
    pub parent: Option<&'static str>,
    /// What other settings must be for this one to do anything, any one
    /// of them met, or nothing when empty. While none is, the app greys
    /// this one out.
    pub requires: Vec<Requires>,
    /// The section of its panel it sits in.
    pub section: &'static str,
    /// The line under that section's title: see [`Place::about`].
    pub section_about: &'static str,
    /// Its section is a checklist: see [`Place::list`].
    pub list: bool,
    /// What its values give outside the start inventory. The grid shows
    /// them locked: see [`GIVES`].
    pub gives: Vec<Given>,
    /// Changing it makes the game a randomizer, not a Vanilla+ one, unless
    /// it waits on another: see [`randomized`].
    pub randomizes: bool,
    /// On in every randomizer, whatever its own value.
    pub always: bool,
    /// Whether the Archipelago world offers it: the app marks the rest.
    pub archipelago: Archipelago,
    /// Unfinished: the app shows it only with developer tools on, marked
    /// Experimental. The command line takes it either way.
    pub experimental: bool,
}

impl SettingDef {
    /// A setting's value that meets what this one requires, if one does.
    pub fn needed(&self) -> Option<(&'static str, Value)> {
        self.requires.iter().find_map(|r| r.value())
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Kind {
    Toggle {
        default: bool,
    },
    /// One of `options`, saved by id.
    Choice {
        default: String,
        options: Vec<Choice>,
        /// The pick that is the base game, or the setting off, when one is.
        /// The app reads it for a choice of two or three: with two, a
        /// switch; with three, never side by side.
        off: Option<String>,
        /// Picks the command line takes beside `options`, offered nowhere
        /// else but where the world lists them: a test's pick, like every
        /// chest big for the sweep.
        #[serde(skip)]
        #[cfg_attr(feature = "specta", specta(skip))]
        hidden: Vec<Choice>,
    },
    /// What a new game starts holding, the save editor's grid: a
    /// [`starting::Start`].
    Inventory {
        default: starting::Start,
    },
    /// A whole number from `min` to `max` in steps of `step`, saved as a
    /// JSON number. One off its step snaps to the nearest ([`snap`]).
    Number {
        default: i32,
        min: i32,
        max: i32,
        step: i32,
    },
}

impl Kind {
    /// The value a setting of this kind holds when unset.
    pub fn default_value(&self) -> Value {
        match self {
            Kind::Toggle { default } => (*default).into(),
            Kind::Choice { default, .. } => default.as_str().into(),
            Kind::Inventory { default } => {
                serde_json::to_value(default).expect("a start is plain words and counts")
            }
            Kind::Number { default, .. } => (*default).into(),
        }
    }
}

/// `value` on its number setting's steps: the nearest one from `min`, or
/// `None` outside `min..=max`.
pub fn snap(value: i64, min: i32, max: i32, step: i32) -> Option<i32> {
    let (min, max, step) = (i64::from(min), i64::from(max), i64::from(step));
    if !(min..=max).contains(&value) {
        return None;
    }
    let steps = (value - min + step / 2) / step;
    i32::try_from((min + steps * step).min(max)).ok()
}

/// Number setting `id`'s value in `settings`, on its steps, or its default
/// when unset or out of range. Zero for an id that isn't a number setting.
pub(crate) fn number_of(schema: &[SettingDef], settings: &Settings, id: &str) -> i32 {
    let Some(Kind::Number {
        default,
        min,
        max,
        step,
    }) = schema.iter().find(|d| d.id == id).map(|d| &d.kind)
    else {
        return 0;
    };
    (settings.get(id).and_then(Value::as_i64))
        .and_then(|v| snap(v, *min, *max, *step))
        .unwrap_or(*default)
}

/// Choice `id`'s pick in `settings`, else its default in `schema`: for a
/// choice whose default isn't its type's, like each seller's price mode.
pub(crate) fn pick_of<T: ValueEnum + Default>(
    schema: &[SettingDef],
    settings: &Settings,
    id: &str,
) -> T {
    let default = schema
        .iter()
        .find(|d| d.id == id)
        .map(|d| d.kind.default_value());
    (settings.get(id).or(default.as_ref()))
        .and_then(Value::as_str)
        .and_then(|v| T::from_str(v, false).ok())
        .unwrap_or_default()
}

/// The start inventory words a setting's value gives by its own path.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Given {
    /// A toggle's `on` or `off`, else an option's id.
    pub value: String,
    pub words: Vec<&'static str>,
    /// The toggle that shuffles them instead: on, the value gives nothing.
    pub unless: Option<&'static str>,
    /// Only a randomizer gives them: see [`randomized`].
    pub randomizer: bool,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Choice {
    pub id: String,
    pub label: &'static str,
    /// Toggles this pick turns on, and other choices' picks it makes as
    /// `id=option`, shown locked.
    pub forces: Vec<&'static str>,
    /// Start inventory words this pick gives, shown held.
    pub starts: Vec<&'static str>,
    /// Whether the Archipelago world offers this pick.
    pub archipelago: Archipelago,
}

/// The id a choice is saved as, its clap name.
pub fn choice_id(value: impl ValueEnum) -> String {
    value
        .to_possible_value()
        .map(|v| v.get_name().to_owned())
        .unwrap_or_default()
}

fn choice<T: ValueEnum + Copy + Default>(
    id: impl Into<String>,
    place: Place,
    label: &'static str,
    description: &'static str,
    labels: fn(T) -> &'static str,
) -> SettingDef {
    let hidden = |v: &T| v.to_possible_value().is_some_and(|p| p.is_hide_set());
    let (hidden, offered): (Vec<T>, Vec<T>) = T::value_variants().iter().partition(|v| hidden(v));
    let rows = |picks: Vec<T>| {
        (picks.into_iter())
            .map(|v| Choice {
                id: choice_id(v),
                label: labels(v),
                forces: Vec::new(),
                starts: Vec::new(),
                archipelago: Archipelago::Offered,
            })
            .collect()
    };
    SettingDef {
        kind: Kind::Choice {
            default: choice_id(T::default()),
            options: rows(offered),
            off: None,
            hidden: rows(hidden),
        },
        ..toggle(id, place, label, description)
    }
}

/// A number setting from `min` to `max` in steps of `step`.
fn number(
    id: impl Into<String>,
    place: Place,
    label: &'static str,
    description: &'static str,
    (min, max, step): (i32, i32, i32),
    default: i32,
) -> SettingDef {
    debug_assert!(snap(default.into(), min, max, step) == Some(default));
    SettingDef {
        kind: Kind::Number {
            default,
            min,
            max,
            step,
        },
        ..toggle(id, place, label, description)
    }
}

/// `def`, a choice of `T`, with what each pick `forces` on.
fn forcing<T: ValueEnum>(mut def: SettingDef, forces: fn(T) -> choices::Forces) -> SettingDef {
    if let Kind::Choice { options, .. } = &mut def.kind {
        for o in options {
            let (toggles, starts) = forces(T::from_str(&o.id, false).expect("its own id"));
            o.forces = toggles.to_vec();
            o.starts = starts.to_vec();
        }
    }
    def
}

/// What the picks in `settings` force on: toggle ids, then start words.
pub(crate) fn forced(
    schema: &[SettingDef],
    settings: &Settings,
) -> (Vec<&'static str>, Vec<&'static str>) {
    let picks = schema.iter().filter_map(|d| match &d.kind {
        Kind::Choice {
            default, options, ..
        } => {
            let id = settings
                .get(&d.id)
                .and_then(Value::as_str)
                .unwrap_or(default);
            options
                .iter()
                .find(|o| o.id == id)
                .or_else(|| options.iter().find(|o| &o.id == default))
        }
        _ => None,
    });
    let (mut toggles, mut starts) = (Vec::new(), Vec::new());
    for pick in picks {
        toggles.extend(&pick.forces);
        starts.extend(&pick.starts);
    }
    (toggles, starts)
}

/// `settings` with what the picks force written in: each forced choice
/// set to its option, each forced toggle on.
pub(crate) fn with_picks(schema: &[SettingDef], settings: &Settings) -> Settings {
    let mut out = settings.clone();
    for word in forced(schema, settings).0 {
        match word.split_once('=') {
            Some((id, option)) => out.insert(id.into(), option.into()),
            None => out.insert(word.into(), true.into()),
        };
    }
    out
}

/// `settings` with a random starting age rolled from `seed`, and whether
/// it was. The rolled age forces what it would picked by hand: an adult
/// roll opens the door and the forest, a child roll nothing.
pub fn roll_age(settings: &Settings, seed: u64) -> (Settings, bool) {
    let age = chosen::<StartingAge>(settings, STARTING_AGE);
    if age != StartingAge::Random {
        return (settings.clone(), false);
    }
    let mut rolled = with_picks(&schema(), settings);
    let id = choice_id(age.resolve(seed));
    rolled.insert(STARTING_AGE.into(), Value::String(id));
    (rolled, true)
}

/// A choice's value, or its default when unset or unknown.
fn chosen<T: ValueEnum + Default>(settings: &Settings, id: &str) -> T {
    settings
        .get(id)
        .and_then(Value::as_str)
        .and_then(|v| T::from_str(v, false).ok())
        .unwrap_or_default()
}

/// The setting `--skip <name>` turns on: `all`, a named one or an area.
pub fn skip_id(name: &str) -> String {
    match name {
        "all" => SKIP_ALL.into(),
        _ => format!("skip-{name}"),
    }
}

pub fn skip_parser() -> PossibleValuesParser {
    let named = [
        ("all", "Every cutscene below"),
        ("intro", "The opening movie and Navi's wake-up"),
        ("saria", "Saria outside Link's house"),
        ("owl", "Kaepora Gaebora, rides included"),
        (
            "great-deku",
            "The Great Deku Tree's talk and his mouth opening",
        ),
        (
            "arrivals",
            "The camera pan the first time Link reaches an area",
        ),
    ];
    PossibleValuesParser::new(
        named
            .into_iter()
            .chain(AREAS.iter().map(|a| (a.0, a.1)))
            .map(|(name, help)| PossibleValue::new(name).help(help)),
    )
}

fn toggle(
    id: impl Into<String>,
    place: Place,
    label: &'static str,
    description: &'static str,
) -> SettingDef {
    SettingDef {
        id: id.into(),
        group: place.group,
        label,
        description,
        kind: Kind::Toggle { default: false },
        parent: None,
        requires: Vec::new(),
        section: place.section,
        section_about: place.about,
        list: place.list,
        gives: Vec::new(),
        randomizes: [group::LOGIC, group::SHUFFLES].contains(&place.group)
            && place.section != place::BOTH_AGES.section,
        always: false,
        archipelago: Archipelago::Offered,
        experimental: false,
    }
}

/// `def`, on in every randomizer: see [`SettingDef::always`].
fn always(def: SettingDef) -> SettingDef {
    SettingDef {
        always: true,
        ..def
    }
}

/// `def`, shown only with developer tools on: see
/// [`SettingDef::experimental`].
fn experimental(def: SettingDef) -> SettingDef {
    SettingDef {
        experimental: true,
        ..def
    }
}

/// `def`, doing nothing unless toggle `id` is on.
fn requires(id: &'static str, def: SettingDef) -> SettingDef {
    any_of(&[Requires::on(id)], def)
}

/// `def`, doing nothing while choice `id` is at `pick`.
fn unless(id: &'static str, pick: &'static str, def: SettingDef) -> SettingDef {
    any_of(&[Requires::not(id, pick)], def)
}

/// `def`, doing nothing unless one of `needs` is met.
fn any_of(needs: &[Requires], def: SettingDef) -> SettingDef {
    SettingDef {
        requires: needs.to_vec(),
        ..def
    }
}

/// Whether `settings` make a randomizer, not a Vanilla+ game: any setting
/// of the Logic & Access or Shuffles panels off its default, the Both Ages
/// items aside, and one the app greys out ([`waits`]). What every
/// randomizer wants hangs on it instead of a setting of its own: the world
/// clock ([`presets::clock`]).
pub(crate) fn randomized(settings: &Settings) -> bool {
    randomized_in(&schema(), settings)
}

/// [`randomized`], by a schema already read. The app locks what's always on
/// in a randomizer by the same rule (`randomized`, `app/src/lib/settings.ts`).
fn randomized_in(schema: &[SettingDef], settings: &Settings) -> bool {
    let settings = &with_picks(schema, settings);
    (schema.iter())
        .filter(|d| d.randomizes)
        .filter(|d| (settings.get(&d.id)).is_some_and(|v| *v != d.kind.default_value()))
        .any(|d| !waits(schema, settings, d))
}

/// Whether `def` does nothing yet, none of what it requires being so: the
/// app greys it out by the same rule (`unmet`, `app/src/lib/settings.ts`).
/// A setting that itself waits meets nothing, so a price waits on its mode
/// and on the seller that mode needs.
fn waits(schema: &[SettingDef], settings: &Settings, def: &SettingDef) -> bool {
    let met = |r: &Requires| {
        let Some(needed) = schema.iter().find(|d| d.id == r.id) else {
            return true;
        };
        if waits(schema, settings, needed) {
            return false;
        }
        let default = needed.kind.default_value();
        let pick = settings.get(r.id).unwrap_or(&default).as_str();
        match (r.holds, r.not, r.is) {
            (Some(word), ..) => {
                starting::Start::from_settings(settings).is_ok_and(|s| s.holds(word))
            }
            (_, Some(not), _) => pick != Some(not),
            (.., Some(is)) => pick == Some(is),
            _ => is_on(schema, settings, r.id),
        }
    };
    !def.requires.is_empty() && !def.requires.iter().any(met)
}

/// The items a setting's value starts Link with by its own path, not the
/// start inventory, as rule word ([`value_word`], or a toggle's id), start
/// words, and the toggle that shuffles them instead: Met Zelda's letter, and
/// Gerudo Fortress Freed's membership card while NPC Gifts is off.
const GIVES: [(&str, &[&str], Option<&str>); 2] = [
    (MET_ZELDA, &["zeldas-letter"], None),
    (FORTRESS_FREED, &["gerudo-card"], Some(NPC_GIFTS)),
];

/// The abilities a seed can shuffle, each with its item's start word and
/// actor. Off, a randomizer's new game holds the item, so the inventory
/// panes show it held, the tiers above it free. A Vanilla+ game has no such
/// item, or its menus would show what the game doesn't have: Link lifts,
/// swims and jumps there by the setting alone.
pub(crate) const ABILITIES: [(&str, &str, &Name); 3] = [
    (
        SHUFFLE_LIFT,
        "power-bracelet",
        crate::power_bracelet::BRACELET,
    ),
    (SHUFFLE_SWIM, "bronze-scale", crate::bronze_scale::SCALE),
    (SHUFFLE_JUMP, "rocs-feather", crate::rocs_feather::FEATHER),
];

/// The items of the abilities a seed whose setting words are `on`
/// ([`toggles_on`]) leaves unshuffled, which a randomizer's new game holds.
pub(crate) fn unshuffled(on: &BTreeSet<String>) -> Vec<&'static Name> {
    (ABILITIES.iter())
        .filter(|(id, ..)| on.contains(&value_word(id, words::OFF)))
        .map(|&(.., actor)| actor)
        .collect()
}

/// `def`'s [`SettingDef::gives`], from [`GIVES`] and [`ABILITIES`].
fn gives(def: &SettingDef) -> Vec<Given> {
    let values: Vec<String> = match &def.kind {
        Kind::Toggle { .. } => vec![words::ON.into(), words::OFF.into()],
        Kind::Choice { options, .. } => options.iter().map(|o| o.id.clone()).collect(),
        Kind::Inventory { .. } | Kind::Number { .. } => vec![],
    };
    let word = |value: &str| match def.kind {
        Kind::Toggle { .. } if value == words::ON => def.id.clone(),
        _ => value_word(&def.id, value),
    };
    let off =
        |&(id, w, _): &(&str, &'static str, _)| (value_word(id, words::OFF), vec![w], None, true);
    let all: Vec<_> = (GIVES.iter())
        .map(|&(w, words, unless)| (w.to_owned(), words.to_vec(), unless, false))
        .chain(ABILITIES.iter().map(off))
        .collect();
    (values.into_iter())
        .filter_map(|value| {
            let (_, words, unless, randomizer) = all.iter().find(|(w, ..)| *w == word(&value))?;
            Some(Given {
                value,
                words: words.clone(),
                unless: *unless,
                randomizer: *randomizer,
            })
        })
        .collect()
}

/// The rows of the sections that mix presets and settings, or settings
/// from far apart in [`schema`], in the order they show.
const ORDER: [&str; 15] = [
    presets::OPEN_FOREST,
    presets::KAKARIKO_GATE,
    presets::KING_ZORA_MOVED,
    presets::JABU_OPEN,
    ADULT_JABU,
    presets::OPEN_WATERFALL,
    presets::ADULT_DEKU_TREE,
    DOOR_OF_TIME,
    DUNGEON_REWARDS,
    MAPS_COMPASSES,
    BOSS_HEARTS,
    KEYS,
    BOSS_KEYS,
    FORTRESS_KEYS,
    SILVER_RUPEES,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::{Mode, Part, Pricing, Seller};

    #[test]
    fn the_schema_lists_each_panel_once_in_panel_order() {
        let mut groups: Vec<&str> = schema().iter().map(|d| d.group).collect();
        groups.dedup();
        assert_eq!(groups, GROUPS);
    }

    #[test]
    fn a_number_snaps_to_its_nearest_step_inside_its_range() {
        let snap = |v| snap(v, 0, 1000, 5);
        assert_eq!(snap(0), Some(0));
        assert_eq!(snap(42), Some(40));
        assert_eq!(snap(43), Some(45));
        assert_eq!(snap(1000), Some(1000));
        assert_eq!(snap(-1), None);
        assert_eq!(snap(1001), None);
        // Steps count from the minimum, and the top stays the maximum.
        assert_eq!(super::snap(7, 1, 10, 3), Some(7));
        assert_eq!(super::snap(10, 1, 10, 3), Some(10));
    }

    #[test]
    fn settings_give_their_items_locked() {
        let gives = |id: &str| schema().into_iter().find(|d| d.id == id).unwrap().gives;
        let given = |value: &str, word, unless, randomizer| {
            vec![Given {
                value: value.to_owned(),
                words: vec![word],
                unless,
                randomizer,
            }]
        };
        let met = given("on", "zeldas-letter", None, false);
        assert_eq!(gives(MET_ZELDA), met);
        let freed = given("freed", "gerudo-card", Some(NPC_GIFTS), false);
        assert_eq!(gives(GERUDO_FORTRESS), freed);
        let lift = given("off", "power-bracelet", None, true);
        assert_eq!(gives(SHUFFLE_LIFT), lift);
        let total: usize = schema().iter().map(|d| d.gives.len()).sum();
        assert_eq!(total, GIVES.len() + ABILITIES.len());
        let words = GIVES.iter().flat_map(|(_, w, _)| w.iter());
        for w in words.chain(ABILITIES.iter().map(|(_, w, _)| w)) {
            assert!(starting::parse(w).is_ok(), "{w}");
        }
    }

    #[test]
    fn each_setting_sits_in_its_section() {
        let at = |id: &str| {
            let d = schema().into_iter().find(|d| d.id == id).unwrap();
            (d.group, d.section)
        };
        let is = |p: Place| (p.group, p.section);
        assert_eq!(at(CHEST_SIZE), is(place::COMFORT));
        for id in super::favorites::COMFORTS {
            assert_eq!(at(id), is(place::COMFORT), "{id}");
        }
        assert_eq!(at(starting::SETTING), is(place::START));
        assert_eq!(at(SHOP_SLOTS), is(place::ECONOMY));
        assert_eq!(at(ICE_TRAPS), is(place::CHECKS));
        assert_eq!(at(PROGRESSIVE), is(place::ITEM_POOL));
        assert_eq!(at(HINTS), is(place::HINTS));
        assert_eq!(at(BUNNY_HOOD_SPEED), is(place::GAMEPLAY));
        assert_eq!(at(BREAKABLES_RESPAWN), is(place::GAMEPLAY));
        assert_eq!(at(BLUE_FIRE_ARROWS), is(place::GAMEPLAY));
        assert_eq!(at(SKIP_ALL), is(place::CUTSCENES));
        assert_eq!(at(DUNGEON_ENTRANCES), is(place::ENTRANCES));
        assert_eq!(at(TRICK_NO_LENS), is(place::TRICKS));
        assert_eq!(at(TRICK_NO_GORON_TUNIC), is(place::TRICKS));
        assert_eq!(at(TRICK_NO_ZORA_TUNIC), is(place::TRICKS));
        assert_eq!(at(TRICK_DEKU_3F_NO_RANGE), is(place::TRICKS));
        assert_eq!(at(TRICK_REVERSE_MIRAGE_DESERT), is(place::TRICKS));
        // The Logic & Access sections and Shuffles' Dungeons and Shops &
        // Merchants, row by row.
        let rows = |p: Place| {
            (schema().into_iter())
                .filter(|d| (d.group, d.section) == is(p))
                .map(|d| d.id)
                .collect::<Vec<_>>()
        };
        // Both Ages: every toggle, off, in the list's order.
        let toggles = crate::ageless::toggles::TOGGLES.map(|t| t.id.to_owned());
        assert_eq!(rows(place::BOTH_AGES), toggles);
        for d in schema().iter().filter(|d| toggles.contains(&d.id)) {
            assert!(
                matches!(d.kind, Kind::Toggle { default: false }),
                "{}",
                d.id
            );
        }
        assert_eq!(
            rows(place::LOGIC),
            [LOGIC, STARTING_AGE, GERUDO_FORTRESS, MET_ZELDA]
        );
        assert_eq!(rows(place::WIN_CONDITION), [BRIDGE, TRIALS]);
        // Shops & Merchants: shops, scrubs, merchants, each with its prices,
        // then the wallet.
        let block = |seller: Seller| Part::ALL.map(|p| seller.id(p));
        let economy: Vec<&str> = [
            &[SHOPS, SHOP_SLOTS][..],
            &block(Seller::Shop),
            &[GATE_SHOP_SHIELDS][..],
        ]
        .into_iter()
        .chain([&[SCRUBS][..], &block(Seller::Scrub)])
        .chain([
            &[MERCHANTS, EARLY_GRANNY, BEANS, PLANT_BEANS][..],
            &block(Seller::Merchant),
        ])
        .chain([&[BEGGAR, FISHERMANS_HAT, SHUFFLE_KOKIRI_WALLET, FULL_WALLETS][..]])
        .flatten()
        .copied()
        .collect();
        assert_eq!(rows(place::ECONOMY), economy);
        assert_eq!(rows(place::AREA_ACCESS), ORDER[..8]);
        assert_eq!(rows(place::DUNGEONS), ORDER[8..]);
        assert_eq!(
            rows(place::ENTRANCES),
            [
                DUNGEON_ENTRANCES,
                OVERWORLD_ENTRANCES,
                BOSS_ENTRANCES,
                SPAWNS,
                MIXED_ENTRANCES,
                DECOUPLED_ENTRANCES
            ]
        );
        assert_eq!(place::ENTRANCES.group, group::LOGIC);
        assert_eq!(place::DUNGEONS.group, group::SHUFFLES);
        assert!(!GROUPS.contains(&"Dungeons"));
        // Time Savers: Fast Fishing, then each minigame's, all off.
        assert_eq!(place::TIME_SAVERS.group, group::ENHANCEMENTS);
        assert_eq!(at(FAST_FISHING), is(place::TIME_SAVERS));
        assert_eq!(at(DAMPE_FIRST_DIG), is(place::TIME_SAVERS));
        assert_eq!(at(ANJU_ONE_CUCCO), is(place::TIME_SAVERS));
        assert_eq!(at(BOWLING_ALL_PRIZES), is(place::TIME_SAVERS));
        assert_eq!(at(MEMORY_GAME_ONE_ROUND), is(place::TIME_SAVERS));
        assert_eq!(at(FISHING_ANY_SIZE), is(place::TIME_SAVERS));
        assert_eq!(at(ONE_BIG_POE), is(place::TIME_SAVERS));
        assert_eq!(at(CHEST_GAME_SURE_WIN), is(place::TIME_SAVERS));
        assert_eq!(at(TALON_ONE_CUCCO), is(place::TIME_SAVERS));
        assert_eq!(at(BIGGORON_NO_CLOCK), is(place::TIME_SAVERS));
        for id in rows(place::TIME_SAVERS) {
            let d = schema().into_iter().find(|d| d.id == id).unwrap();
            assert!(matches!(d.kind, Kind::Toggle { default: false }), "{id}");
        }
        // Pro: every trick off, so default logic stays strict.
        for id in rows(place::TRICKS) {
            let d = schema().into_iter().find(|d| d.id == id).unwrap();
            assert!(matches!(d.kind, Kind::Toggle { default: false }), "{id}");
        }
    }

    #[test]
    fn every_section_is_on_a_panel_and_each_setting_in_a_section() {
        assert!(place::ALL.iter().all(|p| GROUPS.contains(&p.group)));
        for d in schema() {
            let p = Place {
                group: d.group,
                section: d.section,
                about: d.section_about,
                list: d.list,
            };
            assert!(place::ALL.contains(&p), "{}", d.id);
            // A checklist holds only toggles.
            assert!(!d.list || matches!(d.kind, Kind::Toggle { .. }), "{}", d.id);
        }
    }

    #[test]
    fn a_setting_that_needs_another_names_a_toggle_or_a_pick() {
        let schema = schema();
        let def = |id: &str| schema.iter().find(|d| d.id == id).unwrap();
        let needs: Vec<_> = (schema.iter())
            .flat_map(|d| d.requires.iter().map(|r| (d.id.as_str(), *r)))
            .collect();
        // The price blocks have their own test.
        let priced = |id: &str| {
            Seller::ALL
                .iter()
                .any(|s| Part::ALL.iter().any(|p| s.id(*p) == id))
        };
        let (blocks, needs): (Vec<_>, Vec<_>) = needs.into_iter().partition(|(id, _)| priced(id));
        assert!(!blocks.is_empty());
        let freed = choice_id(GerudoFortress::Freed);
        let vanilla = choice_id(Beans::Vanilla);
        let off = choice_id(DungeonEntrances::Off);
        assert_eq!(choice_id(Scrubs::Off), SCRUBS_OFF_PICK);
        for (pick, word) in [(Frogs::HeartPieces, FROGS_HEARTS), (Frogs::All, FROGS_ALL)] {
            assert_eq!(value_word(FROGS, &choice_id(pick)), word);
        }
        let no_traps = choice_id(IceTraps::Off);
        // The enemy odds and each kind wait on enemies that shuffle.
        let drawn = Requires::not(ENEMIES, ENEMIES_VANILLA_PICK);
        let enemies: Vec<_> = (std::iter::once(ENEMY_ODDS.to_owned()))
            .chain(crate::enemies::shuffle::FAMILIES.iter().map(|f| f.toggle()))
            .collect();
        let (needs, tail) = needs.split_at(needs.len() - enemies.len());
        assert!(
            tail.iter()
                .zip(&enemies)
                .all(|((id, r), want)| id == want && *r == drawn)
        );
        let shuffled = [
            Requires::not(DUNGEON_ENTRANCES, DUNGEON_ENTRANCES_OFF_PICK),
            Requires::on(OVERWORLD_ENTRANCES),
            Requires::not(BOSS_ENTRANCES, BOSS_ENTRANCES_OFF_PICK),
        ];
        assert_eq!(
            needs,
            [
                (MIXED_ENTRANCES, shuffled[0]),
                (MIXED_ENTRANCES, shuffled[1]),
                (MIXED_ENTRANCES, shuffled[2]),
                (DECOUPLED_ENTRANCES, shuffled[0]),
                (DECOUPLED_ENTRANCES, shuffled[1]),
                (DECOUPLED_ENTRANCES, shuffled[2]),
                (ICE_TRAP_NAMES, Requires::not(ICE_TRAPS, ICE_TRAPS_OFF_PICK)),
                (HUNDRED_TOKENS, Requires::on(NPC_GIFTS)),
                (SHOP_SLOTS, Requires::on(SHOPS)),
                (EARLY_GRANNY, Requires::on(MERCHANTS)),
                (PLANT_BEANS, Requires::not(BEANS, BEANS_VANILLA_PICK)),
                (PLANT_BEANS, Requires::holds(MAGIC_BEANS)),
                (
                    FORTRESS_KEYS,
                    Requires::not(GERUDO_FORTRESS, FORTRESS_FREED_PICK)
                ),
                (BOSS_RUSH_CHESTS, Requires::on(CHESTS)),
                (BARREN_HINTS, Requires::not(HINTS, HINTS_OFF_PICK)),
                (ALTAR, Requires::not(DOOR_OF_TIME, DOOR_OPEN_PICK)),
                (MASK_SHOP, Requires::on(NPC_GIFTS)),
            ]
        );
        assert_eq!(choice_id(Enemies::Vanilla), ENEMIES_VANILLA_PICK);
        assert_eq!(choice_id(DoorOfTime::Open), DOOR_OPEN_PICK);
        assert_eq!(choice_id(BossEntrances::Off), BOSS_ENTRANCES_OFF_PICK);
        assert_eq!(
            (
                freed.as_str(),
                vanilla.as_str(),
                off.as_str(),
                no_traps.as_str()
            ),
            (
                FORTRESS_FREED_PICK,
                BEANS_VANILLA_PICK,
                DUNGEON_ENTRANCES_OFF_PICK,
                ICE_TRAPS_OFF_PICK
            )
        );
        for (_, r) in needs.iter().chain(tail).chain(&blocks) {
            match (r.not.or(r.is), r.holds, &def(r.id).kind) {
                (None, None, Kind::Toggle { .. }) => {}
                (Some(pick), None, Kind::Choice { options, .. }) => {
                    assert!(
                        options.iter().any(|o| o.id == pick),
                        "{} has no {pick}",
                        r.id
                    )
                }
                (None, Some(word), Kind::Inventory { .. }) => {
                    assert!(starting::parse(word).is_ok(), "{word}")
                }
                _ => panic!("{} doesn't fit what needs it", r.id),
            }
        }
    }

    #[test]
    fn the_running_race_and_the_hundred_token_reward_start_off() {
        let on = toggles_on(&Settings::new());
        assert!(!on.contains(RUNNING_RACE));
        assert!(!on.contains(HUNDRED_TOKENS));
    }

    /// A price block's mode needs its seller, each number its mode, and
    /// Affordable a mode that rolls.
    #[test]
    fn a_price_block_shows_each_row_for_its_mode() {
        let schema = schema();
        let needs = |id: &str| schema.iter().find(|d| d.id == id).unwrap().requires.clone();
        let mode = |seller: Seller| seller.id(Part::Mode);
        let scrubs = Requires::not(SCRUBS, SCRUBS_OFF_PICK);
        assert_eq!(needs(mode(Seller::Scrub)), [scrubs]);
        assert_eq!(
            needs(mode(Seller::Merchant)),
            [
                Requires::on(MERCHANTS),
                Requires::not(BEANS, BEANS_VANILLA_PICK)
            ]
        );
        let fixed = Seller::Shop.id(Part::Fixed);
        assert_eq!(needs(fixed), [Requires::is(mode(Seller::Shop), "fixed")]);
        let low = Seller::Scrub.id(Part::Low);
        assert_eq!(needs(low), [Requires::is(mode(Seller::Scrub), "range")]);
        let giant = Seller::Merchant.id(Part::WeightGiant);
        assert_eq!(
            needs(giant),
            [Requires::is(mode(Seller::Merchant), "by-wallet")]
        );
        let affordable: Vec<_> = (needs(Seller::Shop.id(Part::Affordable)).iter())
            .map(|r| r.is.unwrap())
            .collect();
        assert_eq!(
            affordable,
            ["cheap-balanced", "balanced", "range", "by-wallet"]
        );
    }

    #[test]
    fn a_new_game_reads_each_seller_s_prices() {
        let mut settings = Settings::new();
        settings.insert(Seller::Scrub.id(Part::Mode).into(), "range".into());
        settings.insert(Seller::Scrub.id(Part::Low).into(), 300.into());
        settings.insert(Seller::Scrub.id(Part::High).into(), 300.into());
        settings.insert(Seller::Merchant.id(Part::Mode).into(), "fixed".into());
        settings.insert(Seller::Merchant.id(Part::Fixed).into(), 905.into());
        let prices = NewGame::from_settings(&settings, &[]).unwrap().prices;
        assert_eq!(prices.scrubs.mode, Mode::Range);
        assert_eq!(prices.scrubs.of(1, 2, 0), 300);
        assert_eq!(prices.merchants.of(1, 2, 10), 905);
        assert_eq!(prices.shops, Pricing::default().shops);
    }

    #[test]
    fn untested_only_ever_leads_a_description() {
        // The app turns a leading "Untested. " into a badge, and only that.
        for d in schema() {
            let rest = d
                .description
                .strip_prefix("Untested. ")
                .unwrap_or(d.description);
            assert!(
                !rest.to_lowercase().contains("untested"),
                "{}: {}",
                d.id,
                d.description
            );
        }
    }

    #[test]
    fn every_id_is_unique() {
        let schema = schema();
        let mut ids: Vec<_> = schema.iter().map(|d| &d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), schema.len());
        for d in &schema {
            if let Some(p) = d.parent {
                assert!(
                    schema.iter().any(|s| s.id == p),
                    "{} has no parent {p}",
                    d.id
                );
            }
        }
    }
}

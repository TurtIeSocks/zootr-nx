//! The randomizer's options, described once so any UI can render them.

use std::collections::BTreeSet;

use anyhow::Result;
use serde::Serialize;
use serde_json::Value;
use zootr_game::worded::Worded;

use self::skip::AREAS;
use crate::starting;
use crate::vocab::{Item, MASKS};

mod access;
mod ammo;
mod archipelago;
mod choices;
mod difficulty;
mod drops;
mod every;
pub mod favorites;
mod filler;
mod fit;
mod goal_choices;
mod hunt;
mod ids;
mod layout;
mod needs;
mod new_game;
mod number;
mod pick;
mod saved;
mod schema;
mod silver;
pub mod skip;
pub mod tricks;
mod upgrade;
pub mod words;
use crate::known::ItemName;
pub use access::past_rauru;
pub use access::{AdultJabu, CELLS, DoorOfTime, GerudoFortress, OpenForest};
pub use ammo::{Sizes, StandInRupee, UnusableAmmo};
pub use archipelago::Archipelago;
pub use choices::{
    Beans, Bombchus, BossEntrances, BossKeys, ChestSize, DungeonEntrances, DungeonKeys,
    DungeonRewards, Enemies, EnemyOdds, FortressKeys, Frogs, HintClarity, HintDistribution,
    IceTrapNames, IceTraps, KEYED, KeyMode, KeyRings, LinksPocket, Logic, MapsCompasses, SHOPS,
    Scrubs, ShopSlots, SilverRupees, StartingAge, StoneHints,
};
pub use difficulty::{Difficulty, Percent};
pub(crate) use drops::{BREAKABLE_WEIGHTS, DROP_AMMO, ENEMY_WEIGHTS};
pub use drops::{DropPick, Drops, Source};
pub use every::every_shuffle;
pub use filler::{Brings, Fillers};
pub use fit::{barred, fit_bottles, fit_start};
pub use goal_choices::{Bridge, GanonsBossKey, GoalPreset, Trials, WinCondition};
pub use hunt::{Hunt, PIECE_WORD};
pub use ids::*;
pub use layout::{GROUPS, Place, Role, group, place};
pub use needs::{Requires, Subject};
use needs::{and_unless, any_of, in_randomizer, requires, short, unless, waits};
pub use new_game::NewGame;
pub use number::{BIG_POES, CUCCOS, snap};
pub(crate) use number::{number_moved, number_of};
pub(crate) use pick::picks;
pub use pick::{At, Pick};
pub use saved::{Id, Settings};
pub use schema::ENEMY_KINDS;
pub use schema::{def, schema};
pub use silver::{SILVER_PUZZLES, SilverMode, SilverModes};
pub use skip::{Skip, Skips};
pub use tricks::{TrickAt, TrickItem, TrickScope};
pub use upgrade::SettingsVersion;
#[cfg(any(test, feature = "fixture"))]
pub use upgrade::before_vanilla;
pub use upgrade::{
    OLD_PRESETS, dropped, frogs_with_gifts, keep_packs, old_keys, old_toggles, was_toggle,
};
pub use upgrade::{OLD_TOGGLES, renamed, renamed_as, upgrade};
pub use words::Words;
pub(crate) use words::is_on;
pub use words::value_word;
pub use words::{rule_words, valued, words_on};

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SettingDef {
    #[cfg_attr(feature = "specta", specta(type = String))]
    pub id: Setting,
    pub group: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub kind: Kind,
    /// When the parent is on, this one is too, whatever its own value.
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub parent: Option<Setting>,
    /// What other settings must be for this one to do anything, any one
    /// of them met, or nothing when empty. While none is, the app greys
    /// this one out.
    pub requires: Vec<Requires>,
    /// A second list held to the same rule: it waits unless one of these
    /// is met too.
    pub also: Vec<Requires>,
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
    /// Randomize rolls it.
    pub rolled: bool,
    /// Every shuffle on turns it on, a toggle: see `every_shuffle`.
    #[serde(skip)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub shuffles: bool,
    /// On in every randomizer, whatever its own value.
    pub always: bool,
    /// Whether the Archipelago world offers it: the app marks the rest.
    pub archipelago: Archipelago,
    /// Unfinished: the app shows it only with developer tools on, marked
    /// Experimental. The command line takes it either way.
    pub experimental: bool,
    /// What its section's All sets it to, unless it's a toggle: see
    /// `schema::all_picks`. With none, All only brings back the player's own.
    pub all: Option<Value>,
}

impl SettingDef {
    /// A setting's value that meets what this one requires, if one does.
    pub fn needed(&self) -> Option<(Setting, Value)> {
        self.requires.iter().find_map(|r| r.value())
    }

    /// What `settings` hold for this setting, else its default.
    pub(crate) fn value(&self, settings: &Settings) -> Value {
        let saved = settings.get(self.id).cloned();
        saved.unwrap_or_else(|| self.kind.default_value())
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
    /// A goal's text (`goals::Goal`), saved as a string.
    Goal {
        default: String,
    },
}

impl Kind {
    /// The value a setting of this kind holds when unset.
    pub fn default_value(&self) -> Value {
        match self {
            Kind::Toggle { default } => (*default).into(),
            Kind::Choice { default, .. } => default.as_str().into(),
            Kind::Inventory { default } => default.into(),
            Kind::Number { default, .. } => (*default).into(),
            Kind::Goal { default } => default.as_str().into(),
        }
    }
}

/// Choice `id`'s pick in `settings`, else its setting's default: for a
/// choice whose default isn't its type's, like each seller's price mode.
pub(crate) fn pick_of<T: Worded + Default>(settings: &Settings, id: Setting) -> T {
    (def(id).value(settings).as_str())
        .and_then(T::from_word)
        .unwrap_or_default()
}

/// The start inventory words a setting's value gives by its own path.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Given {
    /// A toggle's `on` or `off`, else an option's id.
    pub value: String,
    #[cfg_attr(feature = "specta", specta(type = Vec<String>))]
    pub words: Vec<Item>,
    /// The toggle that shuffles them instead: on, the value gives nothing.
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub unless: Option<Setting>,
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
    #[cfg_attr(feature = "specta", specta(type = Vec<String>))]
    pub forces: Vec<At>,
    /// Starting items this pick gives, shown held.
    #[cfg_attr(feature = "specta", specta(type = Vec<String>))]
    pub starts: Vec<Item>,
    /// What it needs to do anything: one of these, or nothing. While none
    /// is so the app greys it out, and it plays as the setting's base pick.
    pub requires: Vec<Requires>,
    /// Whether the Archipelago world offers this pick.
    pub archipelago: Archipelago,
}

fn choice<T: Worded + Default>(
    id: Setting,
    place: Place,
    label: &'static str,
    description: &'static str,
    labels: fn(T) -> &'static str,
) -> SettingDef {
    let (hidden, offered): (Vec<T>, Vec<T>) = T::ALL.iter().partition(|v| v.hidden());
    let rows = |picks: Vec<T>| {
        (picks.into_iter())
            .map(|v| Choice {
                id: v.word().to_owned(),
                label: labels(v),
                forces: Vec::new(),
                starts: Vec::new(),
                requires: Vec::new(),
                archipelago: Archipelago::Offered,
            })
            .collect()
    };
    SettingDef {
        kind: Kind::Choice {
            default: T::default().word().to_owned(),
            options: rows(offered),
            off: None,
            hidden: rows(hidden),
        },
        ..toggle(id, place, label, description)
    }
}

/// `def`, a choice of `T`, starting at `pick`.
fn starting_at<T: Worded>(mut def: SettingDef, pick: T) -> SettingDef {
    if let Kind::Choice { default, .. } = &mut def.kind {
        *default = pick.word().to_owned();
    }
    def
}

/// A number setting from `min` to `max` in steps of `step`.
fn number(
    id: Setting,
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
fn forcing<T: Worded>(mut def: SettingDef, forces: fn(T) -> choices::Forces) -> SettingDef {
    if let Kind::Choice { options, .. } = &mut def.kind {
        for o in options {
            let (forced, starts) = forces(T::from_word(&o.id).expect("its own id"));
            o.forces = forced.to_vec();
            o.starts = starts.to_vec();
        }
    }
    def
}

/// What the picks in `settings` force, then the items they start Link with.
pub fn forced(schema: &[SettingDef], settings: &Settings) -> (Vec<At>, Vec<Item>) {
    let picks = schema.iter().filter_map(|d| match &d.kind {
        Kind::Choice {
            default, options, ..
        } => {
            let id = settings
                .get(d.id)
                .and_then(Value::as_str)
                .unwrap_or(default);
            options
                .iter()
                .find(|o| o.id == id)
                .or_else(|| options.iter().find(|o| &o.id == default))
        }
        _ => None,
    });
    let (mut forces, mut starts) = (Vec::new(), Vec::new());
    for pick in picks {
        forces.extend(&pick.forces);
        starts.extend(&pick.starts);
    }
    (forces, starts)
}

/// `settings` with what the picks force written in: each forced choice
/// set to its option, each forced toggle on, and each pick that waits
/// ([`Choice::requires`]) put back to its setting's base.
pub(crate) fn with_picks(schema: &[SettingDef], settings: &Settings) -> Settings {
    let mut out = settings.clone();
    (forced(schema, settings).0.into_iter()).for_each(|at| out.choose(at));
    for def in schema {
        let Kind::Choice {
            default,
            options,
            off,
            ..
        } = &def.kind
        else {
            continue;
        };
        let pick = out.get(def.id).and_then(Value::as_str);
        let pick = options.iter().find(|o| Some(o.id.as_str()) == pick);
        if pick.is_some_and(|o| short(schema, &out, &o.requires)) {
            let base = off.as_ref().unwrap_or(default).clone();
            out.set(def.id, base);
        }
    }
    out
}

/// `settings` with a random starting age rolled from `seed`, and whether
/// it was. The rolled age forces what it would picked by hand: an adult
/// roll opens the door and the forest, a child roll nothing.
pub fn roll_age(settings: &Settings, seed: u64) -> (Settings, bool) {
    let age = chosen::<StartingAge>(settings, Setting::StartingAge);
    if age != StartingAge::Random {
        return (settings.clone(), false);
    }
    let mut rolled = with_picks(schema(), settings);
    rolled.set(Setting::StartingAge, age.resolve(seed));
    (rolled, true)
}

/// A choice's value, or its default when unset or unknown.
fn chosen<T: Worded + Default>(settings: &Settings, id: Setting) -> T {
    chosen_or(settings, id, T::default())
}

/// [`chosen`], for a setting whose default isn't its type's ([`starting_at`]).
fn chosen_or<T: Worded>(settings: &Settings, id: Setting, default: T) -> T {
    (settings.get(id).and_then(Value::as_str))
        .and_then(T::from_word)
        .unwrap_or(default)
}

fn toggle(id: Setting, place: Place, label: &'static str, description: &'static str) -> SettingDef {
    SettingDef {
        id,
        group: place.group,
        label,
        description,
        kind: Kind::Toggle { default: false },
        parent: None,
        requires: Vec::new(),
        also: Vec::new(),
        section: place.section,
        section_about: place.about,
        list: place.list,
        gives: Vec::new(),
        randomizes: place.role.randomizes(),
        rolled: place.role.rolled(),
        shuffles: place.role == Role::Shuffles,
        always: false,
        archipelago: Archipelago::Offered,
        experimental: false,
        all: None,
    }
}

/// A goal's text (`goals::Goal`), `default` until set.
fn goal(
    id: Setting,
    place: Place,
    label: &'static str,
    description: &'static str,
    default: &str,
) -> SettingDef {
    SettingDef {
        kind: Kind::Goal {
            default: default.into(),
        },
        ..toggle(id, place, label, description)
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

/// Whether `settings` make a randomizer, not a Vanilla+ game: any setting
/// that says so ([`SettingDef::randomizes`]) off its default, but for one the
/// app greys out ([`waits`]). What every
/// randomizer wants hangs on it instead of a setting of its own: the world
/// clock (`presets::clock`).
pub fn randomized(settings: &Settings) -> bool {
    randomized_in(schema(), settings)
}

/// [`randomized`], by a schema already read. The app locks what's always on
/// in a randomizer by the same rule (`randomized`, `app/src/lib/settings.ts`).
fn randomized_in(schema: &[SettingDef], settings: &Settings) -> bool {
    let settings = &with_picks(schema, settings);
    (schema.iter())
        .filter(|d| d.randomizes)
        .filter(|d| (settings.get(d.id)).is_some_and(|v| *v != d.kind.default_value()))
        .any(|d| !waits(schema, settings, d))
}

/// The items a setting's value starts Link with by its own path, not the
/// start inventory: the value, the items, and the toggle that shuffles them
/// instead. Met Zelda's letter, Gerudo Fortress Freed's membership card
/// while NPC Gifts is off, and the masks of a finished mask quest.
const GIVES: [(At, &[Item], Option<Setting>); 3] = [
    (At::On(Setting::MetZelda), &[Item::ZeldasLetter], None),
    (
        GerudoFortress::Freed.at(),
        &[Item::GerudoCard],
        Some(Setting::NpcGifts),
    ),
    (At::On(Setting::MaskQuestDone), &MASKS, None),
];

/// The abilities a seed can shuffle, each with its item. Off, a
/// randomizer's new game holds the item, so the inventory panes show it
/// held, the tiers above it free. A Vanilla+ game has no such item, or its
/// menus would show what the game doesn't have: Link lifts, swims and jumps
/// there by the setting alone.
pub const ABILITIES: [(Setting, Item); 3] = [
    (Setting::ShuffleLift, Item::PowerBracelet),
    (Setting::ShuffleSwim, Item::BronzeScale),
    (Setting::ShuffleJump, Item::KokirisFeather),
];

/// The items of the abilities a seed whose setting words are `on`
/// ([`words_on`]) leaves unshuffled, which a randomizer's new game holds.
pub fn unshuffled(on: &Words) -> Vec<&'static ItemName> {
    (ABILITIES.iter())
        .filter(|(id, _)| on.has(At::Off(*id)))
        .filter_map(|(_, item)| item.slot())
        .collect()
}

/// `def`'s [`SettingDef::gives`], from [`GIVES`] and [`ABILITIES`].
fn gives(def: &SettingDef) -> Vec<Given> {
    let values: Vec<String> = match &def.kind {
        Kind::Toggle { .. } => vec![words::ON.into(), words::OFF.into()],
        Kind::Choice { options, .. } => options.iter().map(|o| o.id.clone()).collect(),
        Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => vec![],
    };
    let word = |value: &str| match def.kind {
        Kind::Toggle { .. } if value == words::ON => def.id.word().to_owned(),
        _ => value_word(def.id, value),
    };
    let off = |&(id, item): &(Setting, Item)| (At::Off(id), vec![item], None, true);
    let all: Vec<_> = (GIVES.iter())
        .map(|&(at, items, unless)| (at, items.to_vec(), unless, false))
        .chain(ABILITIES.iter().map(off))
        .collect();
    (values.into_iter())
        .filter_map(|value| {
            let (_, words, unless, randomizer) =
                all.iter().find(|(at, ..)| at.word() == word(&value))?;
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
const ORDER: [Setting; 27] = [
    Setting::OpenForest,
    Setting::OpenForestAdult,
    Setting::KakarikoGate,
    Setting::KakarikoGateLetter,
    Setting::KingZoraMoved,
    Setting::JabuOpen,
    Setting::RutoInJabu,
    Setting::AdultJabuJabu,
    Setting::OpenWaterfall,
    Setting::AdultDekuTree,
    Setting::LakeRefilled,
    Setting::ZorasDomainThawed,
    Setting::EarlyFireArrows,
    Setting::DoorOfTime,
    Setting::DungeonShortcuts,
    Setting::DungeonRewards,
    Setting::MapsCompasses,
    Setting::BossHearts,
    Setting::Keys,
    Setting::KeyRings,
    Setting::SpareSmallKeys,
    Setting::BossKeys,
    Setting::GanonsBossKey,
    Setting::GanonsBossKeyGoal,
    Setting::FortressKeys,
    Setting::LockOverworldDoors,
    Setting::SilverRupees,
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
    fn settings_give_their_items_locked() {
        let gives = |id: Setting| def(id).gives.clone();
        let given = |value: &str, item, unless, randomizer| {
            vec![Given {
                value: value.to_owned(),
                words: vec![item],
                unless,
                randomizer,
            }]
        };
        let met = given(words::ON, Item::ZeldasLetter, None, false);
        assert_eq!(gives(Setting::MetZelda), met);
        let freed = given(
            GerudoFortress::Freed.word(),
            Item::GerudoCard,
            Some(Setting::NpcGifts),
            false,
        );
        assert_eq!(gives(Setting::GerudoFortress), freed);
        let lift = given(words::OFF, Item::PowerBracelet, None, true);
        assert_eq!(gives(Setting::ShuffleLift), lift);
        let total: usize = schema().iter().map(|d| d.gives.len()).sum();
        assert_eq!(total, GIVES.len() + ABILITIES.len());
        let items = GIVES.iter().flat_map(|(_, items, _)| items.iter());
        for item in items.chain(ABILITIES.iter().map(|(_, item)| item)) {
            assert!(starting::startable(item.word()).is_ok(), "{item}");
        }
    }

    #[test]
    fn each_setting_sits_in_its_section() {
        let at = |id: Setting| {
            let d = def(id);
            (d.group, d.section)
        };
        let is = |p: Place| (p.group, p.section);
        assert_eq!(at(Setting::ChestSize), is(place::COMFORT));
        for id in super::favorites::COMFORTS {
            assert_eq!(at(id), is(place::COMFORT), "{id}");
        }
        assert_eq!(at(Setting::StartInventory), is(place::START));
        assert_eq!(at(Setting::ShopSlots), is(place::ECONOMY));
        assert_eq!(at(Setting::IceTraps), is(place::CHECKS));
        assert_eq!(at(Setting::ProgressiveItems), is(place::ITEM_POOL));
        assert_eq!(at(Setting::Hints), is(place::HINTS));
        assert_eq!(at(Setting::BunnyHoodSpeed), is(place::GAMEPLAY));
        assert_eq!(at(Setting::BlueFireArrows), is(place::GAMEPLAY));
        assert_eq!(at(Setting::Skip(Skip::All)), is(place::CUTSCENES));
        assert_eq!(at(Setting::ShuffleDungeonEntrances), is(place::ENTRANCES));
        assert_eq!(at(Setting::TrickDeku3fNoRange), is(place::TRICKS));
        assert_eq!(at(Setting::TrickReverseMirageDesert), is(place::TRICKS));
        assert_eq!(at(Setting::TrickLakeBeanHover), is(place::TRICKS));
        assert_eq!(at(Setting::TrickDekuWaterRoom), is(place::TRICKS));
        assert_eq!(at(Setting::TrickDekuBasementDinsFire), is(place::TRICKS));
        assert_eq!(at(Setting::TrickDcTorchesBow), is(place::TRICKS));
        assert_eq!(at(Setting::TrickDcBabyDodongoWall), is(place::TRICKS));
        assert_eq!(at(Setting::TrickRedeadsNoSunsSong), is(place::TRICKS));
        // The Logic & Access sections and Shuffles' Dungeons and Shops &
        // Merchants, row by row.
        let rows = |p: Place| {
            (schema().iter())
                .filter(|d| (d.group, d.section) == is(p))
                .map(|d| d.id)
                .collect::<Vec<_>>()
        };
        // Both Ages and the souls: every toggle off.
        let toggles = [place::BOTH_AGES, place::NPC_SOULS, place::ENEMY_SOULS]
            .map(rows)
            .concat();
        for d in schema().iter().filter(|d| toggles.contains(&d.id)) {
            assert!(
                matches!(d.kind, Kind::Toggle { default: false }),
                "{}",
                d.id
            );
        }
        assert_eq!(
            rows(place::LOGIC),
            [
                Setting::Logic,
                Setting::StartingAge,
                Setting::GerudoFortress,
                Setting::MetZelda
            ]
        );
        assert_eq!(
            rows(place::WIN_CONDITION),
            [
                Setting::WinCondition,
                Setting::TriforcePieces,
                Setting::TriforcePiecesNeeded,
                Setting::RainbowBridge,
                Setting::BridgeGoal,
                Setting::GanonsTrials,
                Setting::TrialsNeedMedallions,
                Setting::ShuffleBossSouls,
                Setting::ShuffleGanonsSoul
            ]
        );
        assert_eq!(rows(place::NPC_SOULS), crate::npcs::SETTINGS);
        assert_eq!(rows(place::ENEMY_SOULS), crate::foes::SETTINGS);
        // Shops & Merchants: shops, scrubs, merchants, each with its prices,
        // the Great Fairies' prices, then the wallet.
        let block = |seller: Seller| Part::ALL.map(|p| seller.id(p));
        let economy: Vec<Setting> = [
            &[Setting::Shopsanity, Setting::ShopSlots][..],
            &block(Seller::Shop),
            &[Setting::GateShopShields][..],
        ]
        .into_iter()
        .chain([&[Setting::Scrubs][..], &block(Seller::Scrub)])
        .chain([
            &[
                Setting::Merchants,
                Setting::EarlyGranny,
                Setting::Beans,
                Setting::PlantBeans,
            ][..],
            &block(Seller::Merchant),
            &block(Seller::Fairy),
        ])
        .chain([&[
            Setting::Beggar,
            Setting::FishermansHat,
            Setting::ShuffleKokiriWallet,
            Setting::FullWallets,
        ][..]])
        .flatten()
        .copied()
        .collect();
        assert_eq!(rows(place::ECONOMY), economy);
        assert_eq!(rows(place::AREA_ACCESS), ORDER[..14]);
        assert_eq!(rows(place::DUNGEONS), ORDER[14..]);
        assert_eq!(
            rows(place::ENTRANCES),
            [
                Setting::ShuffleDungeonEntrances,
                Setting::ShuffleOverworldEntrances,
                Setting::ShuffleBossEntrances,
                Setting::ShuffleInteriorEntrances,
                Setting::ShuffleGrottoEntrances,
                Setting::ShuffleSpawns,
                Setting::ShuffleWarpSongs,
                Setting::ShuffleOwlDrops,
                Setting::MixedEntrancePools,
                Setting::DecoupledEntrances
            ]
        );
        assert_eq!(place::ENTRANCES.group, group::LOGIC);
        assert_eq!(place::DUNGEONS.group, group::SHUFFLES);
        assert!(!GROUPS.contains(&"Dungeons"));
        // Time Savers: Fast Fishing, then each minigame's, all off.
        assert_eq!(place::TIME_SAVERS.group, group::ENHANCEMENTS);
        assert_eq!(at(Setting::FastFishing), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::DampeFirstDig), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::AnjuCuccoCount), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::BowlingAllPrizes), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::MemoryGameOneRound), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::FishingAnySize), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::BigPoeCount), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::ChestGameSureWin), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::TalonOneCucco), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::SkipEponaRace), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::BiggoronNoClock), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::OwlAlwaysFlies), is(place::TIME_SAVERS));
        for id in rows(place::TIME_SAVERS) {
            let d = def(id);
            let off = match d.kind {
                Kind::Number { default, max, .. } => default == max,
                ref kind => matches!(kind, Kind::Toggle { default: false }),
            };
            assert!(off, "{id}");
        }
        // Pro: every trick off, so default logic stays strict.
        for section in place::ALL.iter().filter(|p| p.group == group::PRO) {
            assert!(section.about.ends_with("all off by default"));
            let listed = rows(*section);
            assert!(!listed.is_empty(), "{}", section.section);
            for id in listed {
                let d = def(id);
                assert!(matches!(d.kind, Kind::Toggle { default: false }), "{id}");
            }
        }
        // An item's own toggle leads its section, then its places.
        for item in tricks::ITEMS {
            let places = item.places().map(TrickAt::setting);
            let listed: Vec<_> = [item.everywhere].into_iter().chain(places).collect();
            assert_eq!(rows(item.section), listed);
        }
    }

    #[test]
    fn every_section_is_on_a_panel_and_each_setting_in_a_section() {
        assert!(place::ALL.iter().all(|p| GROUPS.contains(&p.group)));
        for d in schema() {
            let shown = (d.group, d.section, d.section_about, d.list);
            let is = |p: &Place| (p.group, p.section, p.about, p.list) == shown;
            assert!(place::ALL.iter().any(is), "{}", d.id);
            // A checklist holds only toggles.
            assert!(!d.list || matches!(d.kind, Kind::Toggle { .. }), "{}", d.id);
        }
    }

    #[test]
    fn the_running_race_and_the_hundred_token_reward_start_off() {
        let on = words_on(&Settings::new());
        assert!(!on.has(Setting::RunningRace));
        assert!(!on.has(Setting::HundredTokenReward));
    }

    #[test]
    fn a_new_game_reads_each_seller_s_prices() {
        let mut settings = Settings::new();
        settings.set(Seller::Scrub.id(Part::Mode), Mode::Range);
        settings.set(Seller::Scrub.id(Part::Low), 300);
        settings.set(Seller::Scrub.id(Part::High), 300);
        settings.set(Seller::Merchant.id(Part::Mode), Mode::Fixed);
        settings.set(Seller::Merchant.id(Part::Fixed), 905);
        let prices = NewGame::from_settings(&settings).unwrap().prices;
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
    fn every_setting_is_in_the_schema() {
        let listed: BTreeSet<_> = schema().iter().map(|d| d.id).collect();
        let missing: Vec<_> = Setting::all().filter(|id| !listed.contains(id)).collect();
        assert_eq!(missing, []);
    }

    #[test]
    fn every_id_is_unique() {
        let schema = schema();
        let mut ids: Vec<_> = schema.iter().map(|d| &d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), schema.len());
        for d in schema {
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

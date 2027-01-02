//! What one setting is: its def, the kind of value it takes, its picks,
//! and what its value gives outside the start inventory.

use serde::Serialize;
use serde_json::Value;
use zootr_game::worded::Worded;

use super::{Archipelago, At, Requires, Setting, Settings, def};
use crate::starting;
use crate::vocab::Item;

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
    /// The line under that section's title: see [`crate::settings::Place::about`].
    pub section_about: &'static str,
    /// Its section is a checklist: see [`crate::settings::Place::list`].
    pub list: bool,
    /// What its values give outside the start inventory. The grid shows
    /// them locked.
    pub gives: Vec<Given>,
    /// Changing it makes the game a randomizer, not a Vanilla+ one, unless
    /// it waits on another: see [`crate::settings::randomized`].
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
    /// What its section's All sets it to, unless it's a toggle: each def
    /// says its own with [`SettingDef::all_at`] or [`SettingDef::all_to`].
    /// With none, All only brings back the player's own.
    pub all: Option<Value>,
}

impl SettingDef {
    /// A setting's value that meets what this one requires, if one does.
    pub fn needed(&self) -> Option<(Setting, Value)> {
        self.requires.iter().find_map(|r| r.value())
    }

    /// What this section's All sets it to: `pick`, one of its own.
    #[must_use]
    pub fn all_at<T: Worded>(mut self, pick: T) -> Self {
        self.all = Some(pick.word().into());
        self
    }

    /// What this section's All sets it to: `n`.
    #[must_use]
    pub fn all_to(mut self, n: i32) -> Self {
        self.all = Some(n.into());
        self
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
    /// JSON number. One off its step snaps to the nearest ([`crate::settings::snap`]).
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
    /// Only a randomizer gives them: see [`crate::settings::randomized`].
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

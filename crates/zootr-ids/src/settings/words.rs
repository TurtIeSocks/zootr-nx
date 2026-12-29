//! How rules name a seed's settings: each toggle that's on by its id,
//! and each setting's value as `id=value`.

use std::ops::Deref;
use std::sync::LazyLock;

use super::*;

/// What a rule can read after `setting:` on a seed: each toggle that's on by
/// its id, and each setting's value as `id=value`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words(BTreeSet<String>);

impl Words {
    /// The words of `at` alone.
    pub fn of<T: Into<At>>(at: impl IntoIterator<Item = T>) -> Self {
        let mut words = Self::default();
        at.into_iter().for_each(|at| words.insert(at));
        words
    }

    /// Whether a setting is there: a toggle on, or a choice at that pick.
    pub fn has(&self, at: impl Into<At>) -> bool {
        self.0.contains(&*at.into().word())
    }

    /// Whether toggle `id` is on: at its default when no word names it.
    pub fn toggled(&self, id: Setting) -> bool {
        let default = || matches!(def(id).kind, Kind::Toggle { default: true });
        self.has(At::On(id)) || (!self.has(At::Off(id)) && default())
    }

    /// The value `T`'s setting has: its default when no word names one.
    pub fn pick<T: Worded + Default + Into<At>>(&self) -> T {
        (T::ALL.iter().copied())
            .find(|&v| self.has(v))
            .unwrap_or_default()
    }

    /// Adds `at`, a toggle that's on by both its words: `id` and `id=on`.
    pub fn insert(&mut self, at: impl Into<At>) {
        let at = at.into();
        self.0.insert(at.to_string());
        if let At::On(id) = at {
            self.0.insert(value_word(id, ON));
        }
    }
}

impl Deref for Words {
    type Target = BTreeSet<String>;

    fn deref(&self) -> &BTreeSet<String> {
        &self.0
    }
}

impl FromIterator<String> for Words {
    fn from_iter<I: IntoIterator<Item = String>>(words: I) -> Self {
        Self(words.into_iter().collect())
    }
}

impl Extend<String> for Words {
    fn extend<I: IntoIterator<Item = String>>(&mut self, words: I) {
        self.0.extend(words);
    }
}

/// Every toggle that's on, by id, counting parents, and each setting's
/// value as rules name it ([`value_word`]).
pub fn words_on(settings: &Settings) -> Words {
    let schema = schema();
    let settings = &super::with_picks(schema, settings);
    let mut words = BTreeSet::new();
    for d in schema {
        let on = is_on(schema, settings, d.id);
        if on {
            words.insert(d.id.word().to_owned());
        }
        let value = match &d.kind {
            Kind::Toggle { .. } => [OFF, ON][usize::from(on)],
            Kind::Choice {
                default,
                options,
                hidden,
                ..
            } => (settings.get(d.id))
                .and_then(Value::as_str)
                .filter(|v| options.iter().chain(hidden).any(|o| o.id == *v))
                .unwrap_or(default),
            // Rules never read a number or a goal: the code that needs one
            // reads it.
            Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => continue,
        };
        words.insert(value_word(d.id, value));
    }
    Words(words)
}

/// `on` with the default value word of every setting it names no value
/// for. A new game from settings names them all; one built by hand (a
/// test's) reads the defaults, as `shuffle-jump=off`, for the rest.
pub fn valued(on: &Words) -> Words {
    static DEFAULTS: LazyLock<Words> = LazyLock::new(|| words_on(&Settings::new()));
    let id = |w: &str| w.split_once('=').map(|(id, _)| id.to_owned());
    let named: BTreeSet<String> = on.iter().filter_map(|w| id(w)).collect();
    let missing = (DEFAULTS.iter()).filter(|w| id(w).is_some_and(|i| !named.contains(&i)));
    on.iter().chain(missing).cloned().collect()
}

/// A toggle's value words.
pub const ON: &str = "on";
pub const OFF: &str = "off";

/// How rules name setting `id` holding `value`: `id=value`, a choice's
/// option or a toggle's `on` or `off`.
pub fn value_word(id: impl Into<Id>, value: &str) -> String {
    format!("{}={value}", id.into())
}

/// Every word a rule may read after `setting:`: each toggle's id, and each
/// setting's values ([`value_word`]).
pub fn rule_words() -> BTreeSet<String> {
    let words = schema().iter().flat_map(|d| {
        let values: Vec<String> = match &d.kind {
            Kind::Toggle { .. } => {
                vec![
                    d.id.word().to_owned(),
                    value_word(d.id, ON),
                    value_word(d.id, OFF),
                ]
            }
            Kind::Choice {
                options, hidden, ..
            } => (options.iter().chain(hidden))
                .map(|o| value_word(d.id, &o.id))
                .collect(),
            Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => vec![],
        };
        values
    });
    words.collect()
}

/// Whether setting `id` is on: its own value or default, its parent's, or
/// as every randomizer has it.
pub(crate) fn is_on(schema: &[SettingDef], settings: &Settings, id: Setting) -> bool {
    let d = def(id);
    let own = match d.kind {
        Kind::Toggle { default } => settings.get(id).and_then(Value::as_bool).unwrap_or(default),
        Kind::Choice { .. } | Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => {
            false
        }
    };
    own || d.parent.is_some_and(|p| is_on(schema, settings, p))
        || super::forced(schema, settings).0.contains(&At::On(id))
        || d.always && super::randomized_in(schema, settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{ChestSize, DungeonKeys, Enemies};

    /// A randomizer has No Pickup Texts whatever its settings say, and a game
    /// with nothing shuffled only when they do.
    #[test]
    fn a_randomizer_always_has_no_pickup_texts() {
        let on = |settings: &Settings| words_on(settings).has(Setting::NoPickupTexts);
        let mut settings = Settings::default();
        assert!(!on(&settings));
        settings.set(Setting::NoPickupTexts, true);
        assert!(on(&settings));
        settings.set(Setting::NoPickupTexts, false);
        settings.set(Setting::Chests, true);
        assert!(on(&settings));
    }

    /// A hidden pick, as the old quiet enemies upgrades to, is no offered
    /// one, and rules still read it.
    #[test]
    fn a_hidden_pick_has_its_own_word() {
        for at in [Enemies::None.at(), ChestSize::Big.at()] {
            let mut settings = Settings::new();
            settings.choose(at);
            assert!(words_on(&settings).has(at), "{at}");
            assert!(rule_words().contains(&*at.word()), "{at}");
        }
    }

    #[test]
    fn a_toggle_no_word_names_is_at_its_default() {
        let (on, off) = (Setting::TenTokenReward, Setting::HundredTokenReward);
        let none = Words::default();
        assert!(none.toggled(on) && !none.toggled(off));
        let flipped = Words::of([At::Off(on), At::On(off)]);
        assert!(!flipped.toggled(on) && flipped.toggled(off));
    }

    #[test]
    fn what_a_seed_is_put_at_reads_back_as_all_its_words() {
        for at in [
            At::On(Setting::Chests),
            At::Off(Setting::ShuffleLift),
            DungeonKeys::Anywhere.at(),
        ] {
            let mut settings = Settings::new();
            settings.choose(at);
            let on = words_on(&settings);
            assert!(on.has(at), "{at}");
            assert!(Words::of([at]).is_subset(&on), "{at}");
        }
        let both = ["chests", "chests=on"].map(String::from);
        assert_eq!(*Words::of([Setting::Chests]), BTreeSet::from(both));
    }
}

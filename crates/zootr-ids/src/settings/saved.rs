//! The settings a seed is made with, as they're saved.

use std::borrow::Cow;
use std::collections::{BTreeMap, btree_map};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{At, Pick, Setting};

/// Setting values. A missing one takes its default. They're saved as a map
/// by id, and an id this version doesn't know stays in it, unread: a
/// favorite from a newer version loses nothing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Settings(BTreeMap<String, Value>);

/// What a value is saved under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Id {
    Setting(Setting),
    /// Part `n` (from 1) of a choice's roll, saved as `key-rings@3`: Random
    /// rings' dungeon `n`, Random slots' shop `n`. A seed takes a carried part
    /// over its own roll, so the Archipelago world can roll them.
    Part(Setting, usize),
}

impl Id {
    /// What a file spells it by.
    pub fn word(self) -> Cow<'static, str> {
        match self {
            Self::Setting(id) => id.word().into(),
            Self::Part(id, n) => format!("{id}@{n}").into(),
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        match word.split_once('@') {
            Some((id, n)) => Some(Self::Part(Setting::from_word(id)?, n.parse().ok()?)),
            None => Setting::from_word(word).map(Self::Setting),
        }
    }
}

impl From<Setting> for Id {
    fn from(id: Setting) -> Self {
        Self::Setting(id)
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.word())
    }
}

impl Settings {
    pub fn new() -> Self {
        Self::default()
    }

    /// Values by their ids as a command or an older file spells them, one
    /// this version doesn't know too.
    pub fn spelled<K: Into<String>>(values: impl IntoIterator<Item = (K, Value)>) -> Self {
        let values = values.into_iter();
        Self(values.map(|(id, value)| (id.into(), value)).collect())
    }

    pub fn get(&self, id: impl Into<Id>) -> Option<&Value> {
        self.0.get(&*id.into().word())
    }

    pub fn has(&self, id: impl Into<Id>) -> bool {
        self.get(id).is_some()
    }

    pub fn set(&mut self, id: impl Into<Id>, value: impl Into<Value>) {
        self.0.insert(id.into().word().into(), value.into());
    }

    /// These with `id` at `value`.
    pub fn with(mut self, id: impl Into<Id>, value: impl Into<Value>) -> Self {
        self.set(id, value);
        self
    }

    /// Sets what `at` names: a toggle on or off, or a choice at a pick.
    pub fn choose(&mut self, at: impl Into<At>) {
        match at.into() {
            At::On(id) => self.set(id, true),
            At::Off(id) => self.set(id, false),
            At::Pick(Pick(id, option)) => self.set(id, option),
        }
    }

    /// `id` at `value`, unless it has one.
    pub fn or_set(&mut self, id: Setting, value: impl Into<Value>) {
        let entry = self.0.entry(id.word().to_owned());
        entry.or_insert_with(|| value.into());
    }

    pub fn remove(&mut self, id: Setting) -> Option<Value> {
        self.0.remove(id.word())
    }

    /// Each value of `over` in place of the one here.
    pub fn lay(&mut self, over: Settings) {
        self.0.extend(over.0);
    }

    /// Each value of `under` that isn't here.
    pub fn fill(&mut self, under: Settings) {
        for (id, value) in under.0 {
            self.0.entry(id).or_insert(value);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Every value by its id as it's saved, the unknown ones too.
    pub fn iter(&self) -> btree_map::Iter<'_, String, Value> {
        self.0.iter()
    }

    /// Each value this version knows, by what it's saved under.
    pub fn known(&self) -> impl Iterator<Item = (Id, &Value)> {
        (self.0.iter()).filter_map(|(id, value)| Some((Id::from_word(id)?, value)))
    }

    pub(super) fn get_mut(&mut self, id: Setting) -> Option<&mut Value> {
        self.0.get_mut(id.word())
    }

    /// The value of an id that's no setting now, for [`super::upgrade`].
    pub(super) fn old(&self, id: &str) -> Option<&Value> {
        self.0.get(id)
    }

    /// [`Self::old`], taken out.
    pub(super) fn take(&mut self, id: &str) -> Option<Value> {
        self.0.remove(id)
    }
}

impl<K: Into<Id>, const N: usize> From<[(K, Value); N]> for Settings {
    fn from(values: [(K, Value); N]) -> Self {
        values.into_iter().collect()
    }
}

impl<K: Into<Id>> FromIterator<(K, Value)> for Settings {
    fn from_iter<I: IntoIterator<Item = (K, Value)>>(values: I) -> Self {
        let mut out = Self::new();
        out.extend(values);
        out
    }
}

impl<K: Into<Id>> Extend<(K, Value)> for Settings {
    fn extend<I: IntoIterator<Item = (K, Value)>>(&mut self, values: I) {
        for (id, value) in values {
            self.set(id, value);
        }
    }
}

/// The app reads the map itself.
#[cfg(feature = "specta")]
impl specta::Type for Settings {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <BTreeMap<String, Value>>::definition(types)
    }
}

#[cfg(test)]
mod tests {
    use crate::settings::KeyMode;
    use serde_json::json;

    use super::*;

    #[test]
    fn an_id_this_version_doesn_t_know_is_kept_and_unread() {
        let saved = json!({ "chests": true, "fake-newer": 3 });
        let mut settings: Settings = serde_json::from_value(saved).unwrap();
        assert_eq!(settings.get(Setting::Chests), Some(&true.into()));
        settings.set(Setting::Chests, false);
        let kept = json!({ "chests": false, "fake-newer": 3 });
        assert_eq!(serde_json::to_value(settings).unwrap(), kept);
    }

    #[test]
    fn a_part_of_a_roll_is_saved_by_its_choice_and_number() {
        let part = Id::Part(Setting::KeyRings, 3);
        let settings = Settings::new().with(part, KeyMode::Rings);
        assert_eq!(
            serde_json::to_value(&settings).unwrap(),
            json!({ "key-rings@3": "rings" })
        );
        assert_eq!(settings.get(part), Some(&KeyMode::Rings.into()));
        assert!(!settings.has(Setting::KeyRings));
        assert!(settings.known().map(|(id, _)| id).eq([part]));
        assert_eq!(Id::from_word("fake@3"), None);
    }

    #[test]
    fn laying_over_wins_and_filling_doesn_t() {
        let base = Settings::new().with(Setting::Chests, true);
        let other = (Settings::new().with(Setting::Chests, false)).with(Setting::Cows, true);
        let mut laid = base.clone();
        laid.lay(other.clone());
        assert_eq!(laid, other);
        let mut filled = base.clone();
        filled.fill(other);
        assert_eq!(filled, base.with(Setting::Cows, true));
    }
}

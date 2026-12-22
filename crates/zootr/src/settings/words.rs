//! How rules name a seed's settings: each toggle that's on by its id,
//! and each setting's value as `id=value`.

use super::*;

/// Every toggle that's on, by id, counting parents, and each setting's
/// value as rules name it ([`value_word`]).
pub(crate) fn toggles_on(settings: &Settings) -> BTreeSet<String> {
    let schema = schema();
    let settings = &super::with_picks(&schema, settings);
    let on = (schema.iter())
        .filter(|d| is_on(&schema, settings, d.id))
        .map(|d| d.id.word().to_owned());
    let values = (schema.iter()).filter_map(|d| {
        let value = match &d.kind {
            Kind::Toggle { .. } => [OFF, ON][usize::from(is_on(&schema, settings, d.id))],
            Kind::Choice {
                default, options, ..
            } => (settings.get(d.id))
                .and_then(Value::as_str)
                .filter(|v| options.iter().any(|o| o.id == *v))
                .unwrap_or(default),
            // Rules never read a number or a goal: the code that needs one
            // reads it.
            Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => return None,
        };
        Some(value_word(d.id, value))
    });
    on.chain(values).collect()
}

/// `on` with the default value word of every setting it names no value
/// for. A new game from settings names them all; one built by hand (a
/// test's) reads the defaults, as `shuffle-jump=off`, for the rest.
pub(crate) fn valued(on: &BTreeSet<String>) -> BTreeSet<String> {
    let id = |w: &str| w.split_once('=').map(|(id, _)| id.to_owned());
    let named: BTreeSet<String> = on.iter().filter_map(|w| id(w)).collect();
    let defaults = toggles_on(&Settings::new()).into_iter();
    let missing = defaults.filter(|w| id(w).is_some_and(|i| !named.contains(&i)));
    on.iter().cloned().chain(missing).collect()
}

/// A toggle's value words.
pub(super) const ON: &str = "on";
pub(super) const OFF: &str = "off";

/// How rules name setting `id` holding `value`: `id=value`, a choice's
/// option or a toggle's `on` or `off`.
pub(crate) fn value_word(id: impl Into<Id>, value: &str) -> String {
    format!("{}={value}", id.into())
}

/// Every word a rule may read after `setting:`: each toggle's id, and each
/// setting's values ([`value_word`]).
pub(crate) fn toggles() -> BTreeSet<String> {
    let words = schema().into_iter().flat_map(|d| {
        let values: Vec<String> = match &d.kind {
            Kind::Toggle { .. } => {
                vec![
                    d.id.word().to_owned(),
                    value_word(d.id, ON),
                    value_word(d.id, OFF),
                ]
            }
            Kind::Choice { options, .. } => {
                (options.iter()).map(|o| value_word(d.id, &o.id)).collect()
            }
            Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => vec![],
        };
        values
    });
    words.collect()
}

/// Whether setting `id` is on: its own value or default, its parent's, or
/// as every randomizer has it.
pub(crate) fn is_on(schema: &[SettingDef], settings: &Settings, id: Setting) -> bool {
    schema.iter().find(|d| d.id == id).is_some_and(|d| {
        let own = match d.kind {
            Kind::Toggle { default } => {
                settings.get(id).and_then(Value::as_bool).unwrap_or(default)
            }
            Kind::Choice { .. }
            | Kind::Inventory { .. }
            | Kind::Number { .. }
            | Kind::Goal { .. } => false,
        };
        own || d.parent.is_some_and(|p| is_on(schema, settings, p))
            || super::forced(schema, settings).0.contains(&Forced::On(id))
            || d.always && super::randomized_in(schema, settings)
    })
}

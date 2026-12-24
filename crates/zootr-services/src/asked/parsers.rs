//! How a flag reads the words of the crates below, which know nothing of a
//! command line.

use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};

use zootr_edits::presets::PRESETS;
use zootr_game::worded::Worded;
use zootr_ids::settings::{self, Skip, def, skip};

/// `value` as help and a refusal list it.
pub fn possible(value: impl Worded) -> PossibleValue {
    let listed = PossibleValue::new(value.word()).hide(value.hidden());
    match value.help() {
        Some(help) => listed.help(help),
        None => listed,
    }
}

/// Reads one of `T`'s words.
pub fn worded<T: Worded + Send + Sync>() -> impl TypedValueParser<Value = T> {
    let words = T::ALL.iter().map(|&v| possible(v));
    PossibleValuesParser::new(words).map(|word| T::from_word(&word).expect("a word it offers"))
}

/// Reads one of `--skip`'s names, with what each skips as its help.
pub fn skip() -> impl TypedValueParser<Value = Skip> {
    let names = skip::named().map(|(skip, help)| PossibleValue::new(skip.name()).help(help));
    PossibleValuesParser::new(names).map(|name| Skip::from_name(&name).expect("a name it offers"))
}

/// Reads a preset's name, with what each does as its help. An old name that
/// became a setting still parses, and says its new form.
pub fn preset() -> impl TypedValueParser<Value = String> {
    let old = settings::OLD_PRESETS.map(|n| PossibleValue::new(n).hide(true));
    let names =
        (PRESETS.iter()).map(|p| PossibleValue::new(p.name.word()).help(def(p.name).description));
    PossibleValuesParser::new(names.chain(old)).map(|name| {
        if let Some(new) = settings::renamed(&name) {
            log::warn!("--preset {name} is now {new}");
        }
        if let Some(why) = settings::dropped(&name) {
            log::warn!("--preset {name} is gone: {why}");
        }
        name
    })
}

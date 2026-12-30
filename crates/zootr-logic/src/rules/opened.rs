//! The words one read of the rules has opened. A seed's rules name the same
//! few hundred words thousands of times over (`defeat:<flag>` opens into
//! every kind standing there), and a word opens alike for one book and ctx.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::Need;

/// Each word's need, by the water it was read at.
type Words = HashMap<Option<String>, HashMap<String, Need>>;

/// What a [`Ctx`](super::Ctx) remembers of the words opened with it:
/// nothing until [`Ctx::remembering`](super::Ctx::remembering). A clone
/// starts with none, since a clone is how a ctx gets changed.
#[derive(Default)]
pub struct Opened(Option<Arc<Mutex<Words>>>);

impl Clone for Opened {
    fn clone(&self) -> Self {
        Self(None)
    }
}

impl Opened {
    pub(super) fn new() -> Self {
        Self(Some(Arc::default()))
    }

    /// The same memory, for a ctx that differs by its water alone.
    pub(super) fn shared(&self) -> Self {
        Self(self.0.clone())
    }

    pub(super) fn get(&self, water: &Option<String>, word: &str) -> Option<Need> {
        let words = self.0.as_ref()?.lock().unwrap();
        words.get(water)?.get(word).cloned()
    }

    pub(super) fn keep(&self, water: &Option<String>, word: &str, need: &Need) {
        let Some(words) = &self.0 else { return };
        let mut words = words.lock().unwrap();
        if !words.contains_key(water) {
            words.insert(water.clone(), HashMap::new());
        }
        let at = words.get_mut(water).expect("just put in");
        at.insert(word.to_owned(), need.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::ctx;
    use super::super::{Book, Ctx};
    use crate::settings::Setting;

    /// Every check's rule asks the same of a ctx that remembers, at each
    /// water and read twice, as of one that opens each word anew.
    #[test]
    fn a_remembered_word_asks_what_a_new_one_does() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let plain = ctx(true, &[]);
        let kept = plain.remembering();
        for water in [None, Some("low"), Some("high"), None] {
            let (plain, kept) = (plain.at_water(water), kept.at_water(water));
            for (hash, check) in book.checks() {
                let asks = |c: &Ctx| book.need(&check.needs, c).unwrap();
                assert_eq!(asks(&kept), asks(&plain), "{hash} at {water:?}");
            }
            let low = |c: &Ctx| book.resolve("water:low", c).unwrap();
            assert_eq!(low(&kept), low(&plain), "{water:?}");
        }
    }

    /// A changed copy opens its own words: it takes none from the ctx it
    /// was made from.
    #[test]
    fn a_changed_ctx_forgets() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let id = Setting::ProgressiveItems;
        let kept = ctx(true, &[]).remembering();
        let word = format!("setting:{}", id.word());
        let off = book.resolve(&word, &kept).unwrap();
        let mut on = kept.clone();
        on.on.insert(id);
        assert_ne!(book.resolve(&word, &on).unwrap(), off);
    }
}

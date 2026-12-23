//! The names read or made up as the program runs: an item a map file places,
//! or one a seed adds. A constant is written as its hash and read back from
//! the dump. These have to be kept, or their hash would say nothing.

use std::collections::HashMap;
use std::sync::{LazyLock, PoisonError, RwLock};

use super::{Name, hash, seen};

/// Each name kept, by its hash.
static MADE: LazyLock<RwLock<HashMap<u64, &'static str>>> = LazyLock::new(Default::default);

/// The kept name hashed `hash`.
pub(super) fn hashed(hash: u64) -> Option<&'static str> {
    let made = MADE.read().unwrap_or_else(PoisonError::into_inner);
    made.get(&hash).copied()
}

/// `text` as a name, kept until the program ends. Each is kept once.
pub(super) fn name(text: &str) -> Name {
    // A test with no dump reads a constant as its hash, and hands that on.
    #[cfg(any(test, feature = "fixture"))]
    if let Some(name) = Name::placed_by(text) {
        return name;
    }
    let hash = hash(text);
    let kept = seen(hash, || {
        hashed(hash).or_else(|| {
            let mut made = MADE.write().unwrap_or_else(PoisonError::into_inner);
            Some(*(made.entry(hash)).or_insert_with(|| String::from(text).leak()))
        })
    });
    assert_eq!(kept, Some(text), "two names have one hash");
    Name(hash)
}

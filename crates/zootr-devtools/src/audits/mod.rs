//! What `zootr logic` asks of the logic itself: how the derived rules
//! stand to the hand's, which gates hold, what a check's rule says in
//! words, and the files a derived place writes. No seed reads any of it.

pub mod benchmark;
pub mod bypass;
pub mod evidence;
pub mod proof;
pub mod quest_gates;
pub mod show;
pub mod why;

use zootr_logic::rules::rooms::Place;
use zootr_logic::rules::{Book, CheckEntry, Origin};

/// Whether the entry at `origin` is written in a file of `place`'s.
fn is_own(origin: &Origin, place: &Place) -> bool {
    (origin.path.strip_prefix(&place.path())).is_some_and(|rest| rest.starts_with('/'))
}

/// The checks of `place`'s own files that no room draws, by hash: its
/// gifts, songs, cows, fish and trades.
fn own_checks<'a>(book: &'a Book, place: &'a Place) -> impl Iterator<Item = (u64, &'a CheckEntry)> {
    (book.checks()).filter(|(_, c)| !c.room && is_own(&c.origin, place))
}

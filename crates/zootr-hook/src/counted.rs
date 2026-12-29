//! The items a seed shuffles that count by their kind, as it lists them for
//! the hook, and how many of a kind Link holds ([`held`]): the count beside
//! a soul or a building's key. The game keeps only whether he has each one.
//! The table has no room for them, so each is one unsaved UInt64 in
//! GameData, at [`Counted::key`].

use crate::saved::{self, Bool, Saved, UInt64};
use crate::table::fnv;

/// Which count an item adds to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An overworld building's key.
    Key = 0,
    /// A person's soul.
    Npc = 1,
    /// An enemy's.
    Enemy = 2,
    /// A boss's, Ganon's among them.
    Boss = 3,
    /// A Market dog's.
    Dog = 4,
}

/// One item: the Bool that's true once Link has it, its name by hash, and
/// its [`Kind`]'s number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counted {
    pub has: Saved<Bool>,
    name: u32,
    kind: u32,
}

/// Where the kind sits in the word, over the name's hash.
const KIND: u32 = 29;

impl Counted {
    #[cfg(not(target_os = "none"))]
    pub fn new(name: &str, has: Saved<Bool>, kind: Kind) -> Self {
        Self {
            has,
            name: hash(name.as_bytes()),
            kind: kind as u32,
        }
    }

    /// Item `i`'s place in GameData.
    pub fn key(i: u32) -> Saved<UInt64> {
        saved::COUNTED.nth(i)
    }

    pub fn from_word(word: u64) -> Self {
        let named = (word >> 32) as u32;
        Self {
            has: Saved::at(word as u32),
            name: named & NAME,
            kind: named >> KIND,
        }
    }

    #[cfg(not(target_os = "none"))]
    pub fn word(self) -> u64 {
        u64::from(self.kind << KIND | self.name) << 32 | u64::from(self.has.id())
    }
}

const NAME: u32 = (1 << KIND) - 1;

/// A name's hash, short enough to leave the kind its bits.
fn hash(name: &[u8]) -> u32 {
    fnv(name) & NAME
}

/// How many of `items` Link `has`, of the kind the one called `name` is.
/// `None` for anything else.
pub fn held(
    items: impl Iterator<Item = Counted> + Clone,
    name: &[u8],
    has: impl Fn(Saved<Bool>) -> bool,
) -> Option<i32> {
    let name = hash(name);
    let kind = items.clone().find(|c| c.name == name)?.kind;
    Some(items.filter(|c| c.kind == kind && has(c.has)).count() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_counts_the_held_ones_of_its_kind() {
        let item = |name, id, kind| Counted::new(name, Saved::at(id), kind);
        let items = [
            item("FakeKing", u32::MAX, Kind::Npc),
            item("FakeCook", 2, Kind::Npc),
            item("FakeBat", 3, Kind::Enemy),
            item("FakeBeast", 4, Kind::Boss),
            item("FakeBarnKey", 5, Kind::Key),
            item("FakeShedKey", 6, Kind::Key),
            item("FakePup", 7, Kind::Dog),
            item("FakeHound", 8, Kind::Dog),
        ];
        let read = items.map(|c| Counted::from_word(c.word()));
        assert_eq!(read, items);
        let count = |name: &str, has: &[u32]| {
            held(read.into_iter(), name.as_bytes(), |s| has.contains(&s.id()))
        };
        assert_eq!(count("FakeKing", &[]), Some(0));
        assert_eq!(count("FakeKing", &[2, 3, u32::MAX]), Some(2));
        assert_eq!(count("FakeBat", &[2, 3, 4]), Some(1));
        assert_eq!(count("FakeBeast", &[2]), Some(0));
        assert_eq!(count("FakeBarnKey", &[2, 3, 6]), Some(1));
        assert_eq!(count("FakeShedKey", &[5, 6]), Some(2));
        assert_eq!(count("FakePup", &[2, 4, 5, 8]), Some(1));
        assert_eq!(count("FakeKing", &[7, 8]), Some(0));
        assert_eq!(count("FakeRupee", &[2, 3, 4, 5]), None);
    }
}

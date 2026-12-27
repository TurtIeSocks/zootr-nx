//! The souls a seed shuffles, as it lists them for the hook, and how many of
//! a kind Link holds ([`held`]): the count beside a soul. The game keeps only
//! whether he has each one. The table has no room for them, so each is one
//! unsaved UInt64 in GameData, at [`Soul::key`].

use crate::saved::{self, Bool, Saved, UInt64};
use crate::table::fnv;

/// Which count a soul adds to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Npc = 1,
    Enemy = 2,
    /// A boss's, Ganon's among them.
    Boss = 3,
}

/// One soul: the Bool that's true once Link has it, its name by hash, and
/// its [`Kind`]'s number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Soul {
    pub has: Saved<Bool>,
    name: u32,
    kind: u32,
}

/// Where the kind sits in the word, over the name's hash.
const KIND: u32 = 30;

impl Soul {
    #[cfg(not(target_os = "none"))]
    pub fn new(name: &str, has: Saved<Bool>, kind: Kind) -> Self {
        Self {
            has,
            name: hash(name.as_bytes()),
            kind: kind as u32,
        }
    }

    /// Soul `i`'s place in GameData.
    pub fn key(i: u32) -> Saved<UInt64> {
        saved::SOULS.nth(i)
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

/// How many of `souls` Link `has`, of the kind the one called `name` is.
/// `None` for anything else.
pub fn held(
    souls: impl Iterator<Item = Soul> + Clone,
    name: &[u8],
    has: impl Fn(Saved<Bool>) -> bool,
) -> Option<i32> {
    let name = hash(name);
    let kind = souls.clone().find(|s| s.name == name)?.kind;
    Some(souls.filter(|s| s.kind == kind && has(s.has)).count() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_soul_counts_the_held_ones_of_its_kind() {
        let soul = |name, id, kind| Soul::new(name, Saved::at(id), kind);
        let souls = [
            soul("FakeKing", u32::MAX, Kind::Npc),
            soul("FakeCook", 2, Kind::Npc),
            soul("FakeBat", 3, Kind::Enemy),
            soul("FakeBeast", 4, Kind::Boss),
        ];
        let read = souls.map(|s| Soul::from_word(s.word()));
        assert_eq!(read, souls);
        let count = |name: &str, has: &[u32]| {
            held(read.into_iter(), name.as_bytes(), |s| has.contains(&s.id()))
        };
        assert_eq!(count("FakeKing", &[]), Some(0));
        assert_eq!(count("FakeKing", &[2, 3, u32::MAX]), Some(2));
        assert_eq!(count("FakeBat", &[2, 3, 4]), Some(1));
        assert_eq!(count("FakeBeast", &[2]), Some(0));
        assert_eq!(count("FakeRupee", &[2, 3, 4]), None);
    }
}

//! The menu slots several actors share, as the seed's table holds them.

use crate::ui::{MAX_SLOTS, MultiSlot, Page};

/// The panes the seed adds to a slot's page for its picker, in order: the
/// left arrow's shadow and the arrow, then the right one's.
pub const ARROWS: u8 = 4;

/// A menu slot several actors share, as the seed writes it: the page, the
/// slot's first and last cells on its page, where its arrows are, the actor count, each actor's
/// age bits, then each one's kind, then each one's name with a NUL after
/// it. Actors are in the game's table order. The table's room is tight, so
/// a slot spends no byte the count doesn't need.
#[derive(Clone, Copy, Debug)]
pub struct Slot<'a> {
    pub page: Page,
    /// Where the slot's cell is in its page's list.
    pub cell: u8,
    /// Its last cell: a slot split into one row per actor has a cell for
    /// each on the same pane, `cell` to `last`. The same as `cell` when not.
    pub last: u8,
    /// Where its [`ARROWS`] start among the page's own panes, counted back
    /// from the end: the seed adds them last.
    pub arrows: u8,
    pub actors: MultiSlot<'a>,
    /// What the page draws each actor by. On the Items page, what the cell
    /// setter takes: its kind in the game's item kind list, less one. On
    /// the Equipment page, its icon's frame.
    kinds: &'a [u8],
    names: &'a [u8],
}

impl<'a> Slot<'a> {
    /// Each slot in `bytes`, up to [`MAX_SLOTS`].
    pub(crate) fn parse_all(mut bytes: &'a [u8]) -> [Option<Self>; MAX_SLOTS] {
        let mut slots = [None; MAX_SLOTS];
        for slot in &mut slots {
            let Some((read, rest)) = Self::parse(bytes) else {
                break;
            };
            *slot = Some(read);
            bytes = rest;
        }
        slots
    }

    /// The slot `bytes` starts with, and what follows it.
    fn parse(bytes: &'a [u8]) -> Option<(Self, &'a [u8])> {
        let (&[page, cell, last, arrows, n], rest) = bytes.split_first_chunk()?;
        let (ages, rest) = rest.split_at_checked(n as usize)?;
        let (kinds, rest) = rest.split_at_checked(n as usize)?;
        let mut size = 0;
        for _ in 0..n {
            size += rest.get(size..)?.iter().position(|&b| b == 0)? + 1;
        }
        let (names, rest) = rest.split_at_checked(size)?;
        let slot = Self {
            page: Page::from_u8(page)?,
            cell,
            last,
            arrows,
            actors: MultiSlot { ages },
            kinds,
            names,
        };
        Some((slot, rest))
    }

    /// Each actor's name, a NUL after each in the table.
    fn names(&self) -> impl Iterator<Item = &'a [u8]> {
        self.names.split(|&b| b == 0).take(self.kinds.len())
    }

    /// Actor `i`'s name, a NUL after it in the table, and its kind.
    pub fn actor(&self, i: usize) -> Option<(&'a [u8], u8)> {
        Some((self.names().nth(i)?, *self.kinds.get(i)?))
    }

    /// The actor named `name`.
    pub fn index(&self, name: &[u8]) -> Option<usize> {
        self.names().position(|n| n == name)
    }
}

/// A [`Slot`] for [`crate::encode`]: each actor as its name, age bits and kind.
#[cfg(not(target_os = "none"))]
pub struct SlotSpec<'a> {
    pub page: Page,
    pub cell: u8,
    pub last: u8,
    pub arrows: u8,
    pub actors: &'a [(&'a str, u8, u8)],
}

#[cfg(not(target_os = "none"))]
impl SlotSpec<'_> {
    /// The slot as the table holds it.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let n = u8::try_from(self.actors.len()).expect("a slot has under 256 actors");
        let mut out = vec![self.page as u8, self.cell, self.last, self.arrows, n];
        out.extend(self.actors.iter().map(|a| a.1));
        out.extend(self.actors.iter().map(|a| a.2));
        for (name, ..) in self.actors {
            out.extend(name.bytes().chain([0]));
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const SLOT: SlotSpec = SlotSpec {
        page: Page::Items,
        cell: 22,
        last: 24,
        arrows: 8,
        actors: &[("FakeCheck", 2, 44), ("FakeSaw", 2, 39), ("FakeEgg", 1, 31)],
    };

    pub(crate) const MASKS: SlotSpec = SlotSpec {
        page: Page::Equipment,
        cell: 12,
        last: 12,
        arrows: 4,
        actors: &[("FakeTruth", 3, 16), ("FakeKeaton", 3, 12)],
    };

    pub(crate) const HOOKS: SlotSpec = SlotSpec {
        page: Page::Items,
        cell: 7,
        last: 8,
        arrows: 4,
        actors: &[("FakeLongshot", 2, 6), ("FakeHookshot", 3, 5)],
    };

    #[test]
    fn the_slots_read_back_by_index_and_name() {
        let bytes = [SLOT, MASKS, HOOKS].map(|s| s.bytes()).concat();
        let [Some(slot), Some(masks), Some(hooks), None] = Slot::parse_all(&bytes) else {
            panic!("three slots");
        };
        assert_eq!((hooks.cell, hooks.last), (7, 8));
        assert_eq!(hooks.actors.ages, [2, 3]);
        assert_eq!(hooks.actor(1), Some((&b"FakeHookshot"[..], 5)));
        assert_eq!(
            (masks.page, masks.cell, masks.last),
            (Page::Equipment, 12, 12)
        );
        assert_eq!(masks.actor(1), Some((&b"FakeKeaton"[..], 12)));
        assert_eq!(masks.index(b"FakeTruth"), Some(0));
        assert_eq!(slot.page, Page::Items);
        assert_eq!((slot.cell, slot.last, slot.arrows), (22, 24, 8));
        assert_eq!(slot.actors.ages, [2, 2, 1]);
        assert_eq!(slot.actor(1), Some((&b"FakeSaw"[..], 39)));
        assert_eq!(slot.actor(2), Some((&b"FakeEgg"[..], 31)));
        assert_eq!(slot.actor(3), None);
        assert_eq!(slot.index(b"FakeEgg"), Some(2));
        assert_eq!(slot.index(b"FakeSa"), None);
    }
}

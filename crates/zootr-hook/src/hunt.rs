//! Triforce Hunt (`win-condition`): the seed's two events that end the
//! game once Link holds enough Triforce pieces. Every seed adds [`GOAL`],
//! false unless the hunt is on. See `game/hunt.rs`.
//!
//! The game saves a requested autosave only once its event ends, and the
//! ending never ends (it goes to the title), so the win is two events: the
//! first completes Ganon's quest and saves, the second plays the ending.

/// Completes Ganon's quest and autosaves, then ends.
pub const SAVE: &[u8] = b"Rando_TriforceSave\0";
/// Plays the ending, the credits, then the title.
pub const EVENT: &[u8] = b"Rando_TriforceWin\0";
/// The BoolExp that holds once the hunt's goal is met and Ganon's quest
/// isn't complete: its name and murmur3.
pub const GOAL: (&str, u32) = ("Rando_TriforceGoal", 0x9c0b_c575);
/// The game's own BoolExp reading Ganon's quest past its last step: the
/// quest is complete. It has no name of its own.
pub const WON: u32 = 0xb183_1cc8;
/// The Int each piece adds one to: its name and murmur3.
pub const PIECES: (&str, u32) = ("Rando_TriforcePieces", 0xeaf0_bd61);

use crate::start_card::Settle;

/// Where the win stands while the hook plays it: a [`Settle`]'s wait, and
/// in its top bit whether [`SAVE`] ran on this play, so [`EVENT`] is next.
/// One word: the shared page has no room for two.
#[derive(Clone, Copy, Debug, Default)]
#[repr(transparent)]
pub struct Hunt(u64);

const SAVED: u64 = 1 << 63;

impl Hunt {
    pub fn saved(self) -> bool {
        self.0 & SAVED != 0
    }

    /// [`Settle::step`] on the wait.
    pub fn step(&mut self, free: bool, ms: u64) -> bool {
        let mut settle = Settle(self.0 & !SAVED);
        let done = settle.step(free, ms);
        self.0 = settle.0 | (self.0 & SAVED);
        done
    }

    /// An event ran: the other is next, after a wait of its own.
    pub fn ran(&mut self) {
        self.0 = !self.0 & SAVED;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::start_card::SETTLE_MS;

    #[test]
    fn the_win_saves_then_plays_each_after_a_settle() {
        let mut hunt = Hunt::default();
        assert!(!hunt.step(true, 10));
        assert!(hunt.step(true, 10 + SETTLE_MS));
        hunt.ran();
        assert!(hunt.saved());
        assert!(!hunt.step(true, 20 + SETTLE_MS), "the wait starts over");
        assert!(hunt.saved(), "a wait keeps the bit");
        assert!(hunt.step(true, 20 + 2 * SETTLE_MS));
        hunt.ran();
        assert!(!hunt.saved());
    }
}

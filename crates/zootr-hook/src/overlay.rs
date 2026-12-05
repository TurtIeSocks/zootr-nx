//! What the app's overlays share with the hook (the pop-out modes spec,
//! phase 2): the left stick's click, which shows and hides them. The
//! game's minimap, which the app's own hides while it's open, is a switch:
//! [`crate::switches::HIDE_MINIMAP`].

use core::sync::atomic::{AtomicU32, Ordering};

use crate::{LIST, Shared};

/// Where the stick word sits in `main`: the clicks so far, and [`HELD`].
/// Only the hook writes it, on each controller read.
pub const STICK: u32 = LIST + core::mem::offset_of!(Shared, stick) as u32;
/// Where the buttons taken from the game sit, and the buttons held while
/// any are: see [`Shared::takes`]. The app writes the first, marked
/// [`BY_APP`], while the controller drives its dev panel, and reads the
/// second.
pub const TAKES: u32 = LIST + core::mem::offset_of!(Shared, takes) as u32;
pub const HELD_BUTTONS: u32 = LIST + core::mem::offset_of!(Shared, held) as u32;
/// The mark on a take that's the app's: no button's bit. The Randomizer
/// tab's page never lets go of a take so marked, and the app never takes
/// over one that isn't.
pub const BY_APP: u32 = 1 << 31;
/// An app's take also holds a lease, in the bits between the buttons and
/// the mark: each controller read spends one, and the take ends when
/// they run out. The app renews it with every read of its own, so a take
/// it left behind (quit or crashed) frees the game in about a second.
pub const LEASE_SHIFT: u32 = 24;
pub const LEASE: u32 = 0x7f << LEASE_SHIFT;
/// What an app's take holds besides its buttons.
pub const APP_BITS: u32 = BY_APP | LEASE;

/// An app's take after one controller read: a lease spent, or none once
/// it's out (`None`, nothing to write, for any other take).
pub fn spend_lease(take: u32) -> Option<u32> {
    if take & BY_APP == 0 {
        return None;
    }
    Some(match take & LEASE {
        l if l > 1 << LEASE_SHIFT => take - (1 << LEASE_SHIFT),
        _ => 0,
    })
}

/// The take the Randomizer tab's page leaves once it's gone: none of its
/// own, the app's as it is (`None`, nothing to write).
pub fn page_gone(take: u32) -> Option<u32> {
    (take != 0 && take & BY_APP == 0).then_some(0)
}

/// The stick word's bit for the click held now. The rest counts clicks,
/// so the app never misses one between its reads.
pub const HELD: u32 = 1 << 31;

/// The stick word after a controller read with the click `pressed`: held
/// or not, and one more click when it went down.
pub fn after_read(word: u32, pressed: bool) -> u32 {
    let clicks = word & !HELD;
    let clicks = match pressed && word & HELD == 0 {
        true => clicks.wrapping_add(1) & !HELD,
        false => clicks,
    };
    clicks | if pressed { HELD } else { 0 }
}

/// Records a controller read in `stick`.
pub fn read(stick: &AtomicU32, pressed: bool) {
    let word = stick.load(Ordering::Relaxed);
    stick.store(after_read(word, pressed), Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_counts_once_however_long_it_is_held() {
        let mut word = 0;
        for pressed in [false, true, true, true, false, false, true] {
            word = after_read(word, pressed);
        }
        assert_eq!(word, 2 | HELD);
        assert_eq!(after_read(word, false), 2);
    }

    #[test]
    fn an_apps_take_ends_when_its_lease_runs_out() {
        let take = BY_APP | (2 << LEASE_SHIFT) | 0b11;
        let once = spend_lease(take).unwrap();
        assert_eq!(once, BY_APP | (1 << LEASE_SHIFT) | 0b11);
        assert_eq!(spend_lease(once), Some(0));
        // The page's take has no lease.
        assert_eq!(spend_lease(0b11), None);
        assert_eq!(spend_lease(0), None);
    }

    #[test]
    fn the_page_lets_go_of_its_own_take_and_leaves_the_apps() {
        assert_eq!(page_gone(0b101), Some(0));
        assert_eq!(page_gone(BY_APP | 0b101), None);
        assert_eq!(page_gone(0), None);
    }

    #[test]
    fn the_count_wraps_without_touching_held() {
        assert_eq!(after_read(!HELD, true), HELD);
    }
}

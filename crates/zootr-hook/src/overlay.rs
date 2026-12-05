//! What the app's overlays share with the hook (the pop-out modes spec,
//! phase 2): the left stick's click, which shows and hides them. The
//! game's minimap, which the app's own hides while it's open, is a switch:
//! [`crate::switches::HIDE_MINIMAP`].

use core::sync::atomic::{AtomicU32, Ordering};

use crate::{LIST, Shared};

/// Where the stick word sits in `main`: the clicks so far, and [`HELD`].
/// Only the hook writes it, on each controller read.
pub const STICK: u32 = LIST + core::mem::offset_of!(Shared, stick) as u32;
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
    fn the_count_wraps_without_touching_held() {
        assert_eq!(after_read(!HELD, true), HELD);
    }
}

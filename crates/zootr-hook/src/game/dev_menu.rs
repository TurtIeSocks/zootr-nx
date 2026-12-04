//! The dev menu's card in the game (dev menu spec step 1): the click read
//! beside the controller reads, the open and close on the UI thread, and
//! the header's words.
//!
//! The click is read where the game reads its controllers (`menu.rs`),
//! which is not the UI thread, and the card is one word the read steps and
//! the UI frame reads: the card's own state needs no room of its own, and
//! the keys to keep from the game follow from it. Opening rides the same
//! path the game's own `SeqExecuteLoadAndOpenScreen` does: load the screen,
//! then raise it (`docs/research/znx-screen-lookup-2026-12-02.md`,
//! `docs/research/dev-menu-open-2026-12-03.md` §1).

use super::dev::{CHILD, get_bool, single};
use super::znx::{put_text, screen};
use super::{at, func};
use crate::clock::{SECONDS, WORLD_CLOCK};
use crate::ui::Buttons;
use crate::ui::dev::{self, Card, HOURS};
use crate::ui::znx::Label;
use core::sync::atomic::Ordering::Relaxed;

/// A screen's layout root, its requested layer (`0xff` = closed), and its
/// state (`2` = open).
const ROOT: usize = 0x28;
const REQUESTED: usize = 0x1a5;
const STATE: usize = 0x1a6;
const CLOSED: u8 = 0xff;
/// The layer the card opens at, as the game's own open sites pass it.
const LEVEL: u32 = 1;
/// The world clock's seconds per hour.
const SECONDS_AN_HOUR: u32 = 3600;

type ScreenLoad = unsafe extern "C" fn(usize, u32);
type ScreenOpen = unsafe extern "C" fn(usize, u32);

/// The card's step, read with the controller's buttons: `pressed` is this
/// read's fresh presses. Returns the keys to keep from the game.
///
/// # Safety
/// `main` is `main`.
pub(super) unsafe fn read(main: usize, pressed: Buttons) -> Buttons {
    unsafe {
        let shared = super::shared(main);
        let card = Card::of(shared.dev_card.load(Relaxed)).step(pressed);
        shared.dev_card.store(card.word(), Relaxed);
        card.takes()
    }
}

/// The card's frame, on the UI thread: open or close the screen as the
/// card's word says, and fill the header's words. Called only with
/// [`crate::DEV_MENU`] on.
///
/// # Safety
/// `o` is this build's.
pub(super) unsafe fn frame(main: usize, o: &crate::Offsets) {
    unsafe {
        let shared = super::shared(main);
        let mut word = shared.dev_card.load(Relaxed);
        // The card keeps clear of the game's own menu: while the pause
        // overlay is up the card comes down, so its B never fights the
        // menu's. The controller read wrote the word, so it's cleared here
        // too, and the next read finds the card down.
        if word != 0 && pause_up(main, o) {
            word = 0;
            shared.dev_card.store(0, Relaxed);
        }
        let up = Card::of(word).up();
        let found = screen(main, o, crate::DEV_SCREEN_HASH).or_else(|| {
            // The card wants to be up and the game hasn't made it yet:
            // load it the way its own level does, once.
            if !up {
                return None;
            }
            load(main, o);
            screen(main, o, crate::DEV_SCREEN_HASH)
        });
        let Some(found) = found else { return };
        if !up {
            if is_up(found) {
                close(found);
            }
            return;
        }
        if !is_up(found) {
            raise(main, o, found);
        }
        fill(main, o, found);
    }
}

/// Whether the game's pause overlay is up. Its screen is the one the
/// Randomizer tab rides (`znx_menu`), and the card's own screen sits under
/// it, so this is read on the UI thread with the card's own lookup.
///
/// # Safety
/// `o` is this build's.
unsafe fn pause_up(main: usize, o: &crate::Offsets) -> bool {
    unsafe {
        let Some(overlay) = screen(main, o, crate::PAUSE_SCREEN_HASH) else {
            return false;
        };
        is_up(overlay)
    }
}

/// The screen's own loader, by its name's hash. It sits in the same
/// singleton the message lookup walks through (`znx::line`, whose holder is
/// `bss.messages`), which is what the game's own load-and-open calls it
/// through.
///
/// # Safety
/// `o` is this build's.
unsafe fn load(main: usize, o: &crate::Offsets) {
    unsafe {
        let Some(system) = at(main, o.messages as usize) else {
            return;
        };
        let load: ScreenLoad = func(main, o.screen_load);
        load(system, crate::DEV_SCREEN_HASH);
    }
}

/// Whether the screen is open: state `2` and a requested layer above -1
/// (`0xa687f0`'s own test).
///
/// # Safety
/// `screen_at` is a screen.
unsafe fn is_up(screen_at: usize) -> bool {
    unsafe {
        *((screen_at + STATE) as *const u8) == 2 && *((screen_at + REQUESTED) as *const i8) > -1
    }
}

/// Raise the screen. The open vfunc only ever raises.
///
/// # Safety
/// `screen_at` is a screen, `o` this build's.
unsafe fn raise(main: usize, o: &crate::Offsets, screen_at: usize) {
    unsafe {
        let open: ScreenOpen = func(main, o.screen_open);
        open(screen_at, LEVEL);
    }
}

/// Close the screen: ask for no layer, and its own update carries the
/// current one down and writes `0xff` back into the manager.
///
/// # Safety
/// `screen_at` is a screen.
unsafe fn close(screen_at: usize) {
    unsafe { *((screen_at + REQUESTED) as *mut u8) = CLOSED };
}

/// The header's words: the card's title, Link's age, the hour, and the
/// line under them.
///
/// # Safety
/// `card_at` is the card's screen, `o` this build's.
unsafe fn fill(main: usize, o: &crate::Offsets, card_at: usize) {
    unsafe {
        let Some(root) = at(card_at, ROOT) else {
            return;
        };
        put(main, o, root, dev::TITLE_PANE, dev::TITLE.0);
        let age = match (single(main, o.gamedata)).and_then(|gd| get_bool(main, o, gd, CHILD)) {
            Some(child) => AGES[usize::from(child)],
            None => dev::NO_DATA.0,
        };
        put(main, o, root, dev::AGE_PANE, age);
        match hour(main, o) {
            Some(h) => label(main, o, root, dev::HOUR_PANE, &dev::hour(h)),
            None => put(main, o, root, dev::HOUR_PANE, dev::NO_DATA.0),
        }
        put(main, o, root, dev::LINE_PANE, dev::LINE.0);
    }
}

/// The hour on the world clock, 0 to 23.
///
/// # Safety
/// `o` is this build's.
unsafe fn hour(main: usize, o: &crate::Offsets) -> Option<u32> {
    unsafe {
        let world = single(main, o.world)?;
        let clock = at(world, WORLD_CLOCK)?;
        // SAFETY: the clock's seconds since midnight, a u32 (`clock.rs`).
        let secs = *((clock + SECONDS) as *const u32);
        Some(secs / SECONDS_AN_HOUR % HOURS)
    }
}

/// The child's and adult's words.
const AGES: [&str; 2] = [dev::AGES[0].0, dev::AGES[1].0];

/// Puts the message file's line `text` in the card's pane `pane`.
///
/// # Safety
/// `root` is a layout root, `o` this build's.
unsafe fn put(main: usize, o: &crate::Offsets, root: usize, pane: &str, text: &str) {
    unsafe { label(main, o, root, pane, &Label::word(text.as_bytes())) };
}

/// The same, from a label already built.
///
/// # Safety
/// `root` is a layout root, `o` this build's.
unsafe fn label(main: usize, o: &crate::Offsets, root: usize, pane: &str, text: &Label) {
    unsafe {
        let pane = Label::word(pane.as_bytes());
        let file = crate::DEV_PAGE_FILE.as_ptr();
        put_text(main, o, root, file, pane.bytes().as_ptr(), text.bytes());
    }
}

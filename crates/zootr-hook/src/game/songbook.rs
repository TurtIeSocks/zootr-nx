//! The songbook as the one-tap songs need it: whether it's open, the song
//! the cursor is on, and the melody the Scarecrow learned. The ocarina's
//! input reads them each frame the ocarina is out, and the controller
//! reads take the last sighting. The songbook's guide strip shows the
//! tap's button. See `ui::songs` and `docs/research/songbook.md`.
//!
//! A Scarecrow's Song no Bonooru taught (a seed's start, a give) gets a
//! melody and its take the first time the ocarina comes out.

use core::slice;

use super::dev::{clock, single};
use super::refill::{entry, get_int};
use super::start::Y;
use super::znx::{Text, line};
use super::{func, hooked, shared};
use crate::switches::{BINARY, INT, UINT_ARRAY};
use crate::ui::songs::{
    Book, GIVEN_MELODY, GIVEN_TAKE, GUIDE, GUIDE_FILE, MAX_NOTES, Notes, SCARECROW_MELODY,
    SCARECROW_TAKE, Seen, Song, TAKE_BYTES, TAP, fill_take,
};
use crate::{ONE_TAP_SONGS, Table};

/// The ocarina's songbook state: 0 shut, 1 open. Its input handler reads
/// 2 as open too.
const BOOK: usize = 0x278;
/// The ocarina's owned flags, one byte a song, by songbook index.
const OWNED: usize = 0x264;
/// GameData's Int of the song the songbook's cursor is on (13 for none).
const HOVERED: u32 = 0x8566_048e;
/// The ocarina UI's guide slots: their count and their list. The songbook
/// fills the first two (the stick's and A's) and hides the rest, so the
/// tap's goes in the third.
const GUIDE_COUNT: usize = 0x5e8;
const GUIDE_SLOTS: usize = 0x5f0;
const TAP_SLOT: u32 = 2;

const _: () = assert!(TAP.0 == crate::ui::Buttons::Y.0);

type GuideIcon = unsafe extern "C" fn(usize, u32);
type GuideText = unsafe extern "C" fn(usize, *const Text);
type GuideShow = unsafe extern "C" fn(usize, u32);

/// The clock for this controller read, or `None` in a seed without the
/// one-tap songs.
pub(super) fn ms(table: &Table) -> Option<u64> {
    (table.flags & ONE_TAP_SONGS != 0).then(now)
}

/// The system clock, in milliseconds.
pub(super) fn now() -> u64 {
    let (now, rate) = clock();
    now / (rate / 1000).max(1)
}

/// The ocarina's input, each frame the ocarina is out: note what the
/// songbook shows.
#[unsafe(no_mangle)]
extern "C" fn ocarina_input(ocarina: usize) {
    hooked(|main, table| {
        // SAFETY: the game hands its live ocarina.
        unsafe { teach_scarecrow(main, table, ocarina) };
        if table.flags & ONE_TAP_SONGS == 0 {
            return;
        }
        // SAFETY: the game hands its live ocarina.
        let book = unsafe { book(main, table, ocarina) };
        let seen = Seen { book, ms: now() };
        shared(main).ui.with(|s| s.book = seen);
    })
}

/// The ocarina UI filled its guide strip for the songbook: with the
/// one-tap songs on, add Y's, "Play this melody".
///
/// # Safety
/// Only the hooked function's entry calls this, with the ocarina UI.
#[unsafe(no_mangle)]
unsafe extern "C" fn song_guides(_: usize, ui: usize) {
    hooked(|main, table| unsafe {
        if table.flags & ONE_TAP_SONGS == 0 || *((ui + GUIDE_COUNT) as *const u32) <= TAP_SLOT {
            return;
        }
        let o = table.offsets;
        let Some(text) = line(main, &o, GUIDE_FILE.as_ptr(), GUIDE.as_bytes()) else {
            return;
        };
        let slots = *((ui + GUIDE_SLOTS) as *const usize);
        let slot = *((slots + 8 * TAP_SLOT as usize) as *const usize);
        func::<GuideIcon>(main, o.guide_icon)(slot, Y);
        func::<GuideText>(main, o.guide_text)(slot, &text);
        func::<GuideShow>(main, o.tab_show)(slot, 0);
    })
}

/// The songbook, as `ocarina` has it.
///
/// # Safety
/// `ocarina` is the game's ocarina.
unsafe fn book(main: usize, table: &Table, ocarina: usize) -> Book {
    match unsafe { *((ocarina + BOOK) as *const u32) } {
        1 | 2 => Book::Open(unsafe { hovered(main, table, ocarina) }),
        _ => Book::Shut,
    }
}

/// The notes of the song the cursor is on, if Link has it.
///
/// # Safety
/// As [`book`].
unsafe fn hovered(main: usize, table: &Table, ocarina: usize) -> Option<Notes> {
    let gd = unsafe { single(main, table.offsets.gamedata)? };
    let index = unsafe { get_int(gd, HOVERED)? };
    let song = Song::from_index(usize::try_from(index).ok()?)?;
    let owned = unsafe { *((ocarina + OWNED + song as usize) as *const u8) };
    if owned != 1 {
        return None;
    }
    song.notes().or_else(|| unsafe { scarecrow(gd) })
}

/// The melody the Scarecrow learned, empty if none, or `None` if a pitch
/// isn't a note.
///
/// # Safety
/// `gd` is GameData.
unsafe fn scarecrow(gd: usize) -> Option<Notes> {
    let at = unsafe { entry(gd, UINT_ARRAY, SCARECROW_MELODY)? };
    let len = unsafe { *(at as *const u64) } as usize;
    let values = unsafe { *((at + 8) as *const *const u32) };
    if values.is_null() {
        return None;
    }
    let pitches = unsafe { slice::from_raw_parts(values, len.min(MAX_NOTES)) };
    Notes::from_pitches(pitches)
}

/// With the Scarecrow's Song owned and no take on the save, as after a
/// seed's start or a give, record [`GIVEN_MELODY`] and its take over both
/// copies, so Pierre answers it and the "You played" card shows its notes.
/// A take Bonooru recorded is left alone.
///
/// # Safety
/// `ocarina` is the game's ocarina.
unsafe fn teach_scarecrow(main: usize, table: &Table, ocarina: usize) {
    let owned = unsafe { *((ocarina + OWNED + Song::Scarecrow as usize) as *const u8) };
    if owned != 1 {
        return;
    }
    let Some(gd) = (unsafe { single(main, table.offsets.gamedata) }) else {
        return;
    };
    let (Some(take), Some(melody)) = (unsafe {
        (
            entry(gd, BINARY, SCARECROW_TAKE),
            entry(gd, UINT_ARRAY, SCARECROW_MELODY),
        )
    }) else {
        return;
    };
    // `(capacity, pointer, size)`, then the saved copy's.
    let copies = [take, take + 0x18];
    let blob = |at: usize, off: usize| unsafe { (at + off) as *mut usize };
    if unsafe { *blob(take, 0x10) } != 0 {
        return;
    }
    let bufs = copies.map(|at| unsafe { (*blob(at, 8) as *mut u8, *blob(at, 0)) });
    if bufs
        .iter()
        .any(|&(bytes, cap)| bytes.is_null() || !(GIVEN_TAKE.len() * 4..=TAKE_BYTES).contains(&cap))
    {
        return;
    }
    for (bytes, cap) in bufs {
        if !fill_take(unsafe { slice::from_raw_parts_mut(bytes, cap) }) {
            return;
        }
    }
    // `(length, pointer)`, then the saved copy's.
    for at in [melody, melody + 0x10] {
        let (len, values) = unsafe { (*blob(at, 0), *blob(at, 8) as *mut u32) };
        if values.is_null() || len != MAX_NOTES {
            continue;
        }
        unsafe { slice::from_raw_parts_mut(values, len) }.copy_from_slice(&GIVEN_MELODY);
    }
    for at in copies {
        unsafe { *blob(at, 0x10) = *blob(at, 0) };
    }
}

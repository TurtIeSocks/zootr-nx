//! The black screen rescue. A map change reserves its arrival event, which
//! the arrival point starts. A point missing for Link's age never starts
//! it, and while it's reserved the event manager refuses every other
//! event: the screen stays black for good. On Link's update, which still
//! runs then, the hook sees the reservation outlive the load, clears it
//! and sends Link back to his last arrival that worked.
//!
//! Each map change's target is copied as it loads (GameData's reserved
//! names lose their first byte once used), and becomes the last good
//! arrival once its arrival event starts. Both live in GameData the seed
//! adds, so a Continue keeps them, and so does the record of the last
//! rescue (`docs/research/black-screen-rescue.md`).

use core::sync::atomic::AtomicU32;
use core::sync::atomic::Ordering::Relaxed;

use super::dev::{self, CHILD, LOADING, PLAYING, get_bool, request_event, single};
use super::refill::entry;
use super::rt::memcpy;
use super::start::go;
use super::{at, shared};
use crate::rescue::{
    Act, CHILD as WAS_CHILD, COUNT, Clock, EVENT, FAILED, LAST, PENDING, RESERVED as CHANGE,
    STARTS, Seen, Stage, TOLD, Target, decide, target,
};
use crate::switches::{INT, STRING64, STRING64_SIZE};
use crate::{NAME, Offsets, Outcome, Table};

/// Where the event manager keeps a pointer to the reserved arrival event's
/// name, empty once it starts.
const RESERVED: usize = 0xc0;
/// Times a rescue's request may go unanswered before it stops.
const ATTEMPTS: u32 = 30;

/// A String64's saved copy, past its current text.
const SAVED: usize = 0x50;

/// A map is loading: copy its change while it's whole.
///
/// # Safety
/// The offsets are this build's.
#[inline(never)]
#[unsafe(link_section = ".far3")]
pub(super) unsafe fn loaded(main: usize, o: &Offsets) {
    shared(main).rescue.armed.store(1, Relaxed);
    if let Some(gd) = unsafe { single(main, o.gamedata) } {
        unsafe { keep(gd) };
    }
}

/// Copy the game's reserved change to pending while it's whole.
#[unsafe(link_section = ".far3")]
unsafe fn keep(gd: usize) {
    if unsafe { whole(gd, CHANGE[0]) } {
        unsafe { copy(gd, &CHANGE, &PENDING) };
    }
}

/// On Link's update, every seed.
///
/// # Safety
/// `actor` is Link, the offsets this build's.
#[inline(never)]
#[unsafe(link_section = ".far3")]
pub(super) unsafe fn watch(main: usize, table: &Table, actor: usize) {
    let o = table.offsets;
    let (Some(events), Some(gd)) = (unsafe { (single(main, o.events), single(main, o.gamedata)) })
    else {
        return;
    };
    let state = &shared(main).rescue;
    unsafe {
        keep(gd);
        let name = at(events, RESERVED).map(|p| p as *mut u8);
        let seen = Seen {
            reserved: name.is_some_and(|p| *p != 0),
            loading: get_bool(main, o, gd, LOADING) == Some(true),
            playing: at(events, PLAYING).is_some(),
            pending: whole(gd, PENDING[0]),
        };
        let since = state.since.load(Relaxed);
        let armed = state.armed.load(Relaxed) != 0;
        let mut clock = Clock { since, armed };
        let act = decide(&mut clock, seen, super::songbook::now());
        // Link's update may run on two threads at once: only the one that
        // takes the clock or the load acts on it.
        let took =
            |was: bool, now: bool, word: &AtomicU32| !was || now || word.swap(0, Relaxed) == 1;
        let ours = match act {
            Act::Rescue => state
                .since
                .compare_exchange(since, 0, Relaxed, Relaxed)
                .is_ok(),
            _ => {
                state.since.store(clock.since, Relaxed);
                took(armed, clock.armed, &state.armed)
            }
        };
        let act = if ours { act } else { Act::Wait };
        match act {
            Act::Wait => {}
            Act::Promote => {
                copy(gd, &PENDING, &LAST);
                clear(gd, PENDING[0]);
                state.tries.store(0, Relaxed);
                if state.stage.load(Relaxed) == Stage::Sent as u32 {
                    state.stage.store(Stage::Tell as u32, Relaxed);
                }
            }
            Act::Rescue => {
                state.armed.store(0, Relaxed);
                let tries = state.tries.load(Relaxed);
                state.tries.store(tries + 1, Relaxed);
                record(main, o, gd);
                if let Some(p) = name {
                    *p = 0;
                }
                let stage = match target(tries, whole(gd, LAST[0])) {
                    Target::Last => Stage::Last,
                    Target::Start => Stage::Start,
                    Target::GiveUp => Stage::None,
                };
                state.stage.store(stage as u32, Relaxed);
                state.attempts.store(0, Relaxed);
            }
        }
        send(main, table, gd, actor, name);
    }
}

/// Ask for what the rescue's stage wants, until it's taken: the map
/// change back (a short event may play after the reservation is cleared,
/// and the event manager may refuse while it's set again), then once Link
/// is back, the message.
#[unsafe(link_section = ".far3")]
unsafe fn send(main: usize, table: &Table, gd: usize, actor: usize, name: Option<*mut u8>) {
    let state = &shared(main).rescue;
    let o = table.offsets;
    let stage = state.stage.load(Relaxed);
    let outcome = if stage == Stage::Last as u32 || stage == Stage::Start as u32 {
        let to = match stage == Stage::Last as u32 {
            true => &LAST,
            false => match unsafe { get_bool(main, o, gd, CHILD) } {
                Some(child) => &STARTS[usize::from(!child)],
                None => return,
            },
        };
        let mut texts = [[0u8; NAME]; 3];
        for (t, &hash) in texts.iter_mut().zip(to) {
            if let Some(from) = unsafe { text(gd, hash) } {
                unsafe { memcpy(t.as_mut_ptr(), from, STRING64_SIZE.min(NAME - 1)) };
            }
        }
        // The flow's own map change: a warp song's landing hangs from a
        // stuck arrival (live, 2026-11-30).
        unsafe { go(main, o, actor, EVENT, &texts, false) }
    } else if stage == Stage::Tell as u32 {
        unsafe { request_event(main, o, actor, TOLD, &[], &[]) }
    } else {
        return;
    };
    let attempts = state.attempts.load(Relaxed);
    let next = match outcome {
        Outcome::Done if stage == Stage::Tell as u32 => Stage::None,
        Outcome::Done => Stage::Sent,
        // Asked again once the event ends or the game is up.
        Outcome::Event | Outcome::Loading | Outcome::NoGame => return,
        Outcome::Unanswered if attempts < ATTEMPTS => {
            state.attempts.store(attempts + 1, Relaxed);
            if let Some(p) = name {
                unsafe { *p = 0 };
            }
            return;
        }
        _ => Stage::None,
    };
    state.stage.store(next as u32, Relaxed);
}

/// Keep the failed change, Link's age and one more rescue in GameData.
#[unsafe(link_section = ".far3")]
unsafe fn record(main: usize, o: &Offsets, gd: usize) {
    unsafe {
        copy(gd, &PENDING[..2], &FAILED);
        clear(gd, PENDING[0]);
        if let Some(count) = entry(gd, INT, COUNT) {
            let count = count as *mut i32;
            let n = (*count).saturating_add(1);
            (*count, *count.add(1)) = (n, n);
        }
        let child = get_bool(main, o, gd, CHILD) == Some(true);
        dev::set_bool(main, o, gd, WAS_CHILD, child);
    }
}

/// A String64's current text.
#[unsafe(link_section = ".far3")]
pub(super) unsafe fn text(gd: usize, hash: u32) -> Option<*const u8> {
    unsafe { entry(gd, STRING64, hash) }.map(|p| p as *const u8)
}

/// Whether a String64 holds a name: its first byte isn't 0.
#[unsafe(link_section = ".far3")]
unsafe fn whole(gd: usize, hash: u32) -> bool {
    unsafe { text(gd, hash).is_some_and(|t| *t != 0) }
}

/// Copy each String64 of `from` to the one of `to` at its place, the
/// saved copy too.
#[unsafe(link_section = ".far3")]
unsafe fn copy(gd: usize, from: &[u32], to: &[u32]) {
    unsafe { copy_texts(gd, from, to, true) }
}

/// [`copy`], the current text only: for the game's own unsaved names.
#[unsafe(link_section = ".far3")]
pub(super) unsafe fn overwrite(gd: usize, from: &[u32], to: &[u32]) {
    unsafe { copy_texts(gd, from, to, false) }
}

#[unsafe(link_section = ".far3")]
unsafe fn copy_texts(gd: usize, from: &[u32], to: &[u32], saved: bool) {
    for (&f, &t) in from.iter().zip(to) {
        let (Some(f), Some(t)) = (unsafe { text(gd, f) }, unsafe { text(gd, t) }) else {
            continue;
        };
        let t = t as *mut u8;
        unsafe {
            memcpy(t, f, STRING64_SIZE);
            *t.add(STRING64_SIZE - 1) = 0;
            if saved {
                memcpy(t.add(SAVED), t, STRING64_SIZE);
            }
        }
    }
}

/// Empty a String64, the saved copy too: a 0 first byte reads as empty.
#[unsafe(link_section = ".far3")]
unsafe fn clear(gd: usize, hash: u32) {
    if let Some(t) = unsafe { text(gd, hash) } {
        let t = t as *mut u8;
        unsafe { (*t, *t.add(SAVED)) = (0, 0) };
    }
}

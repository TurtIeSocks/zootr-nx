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

use super::dev::{self, arrival, get_bool, request_event, single};
use super::refill::entry;
use super::rt::memcpy;
use super::shared;
use super::start::go;
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::layout::data::{GameData, INT, Int, STRING64, String64};
use crate::layout::world::EventManager;
use crate::rescue::{
    Act, Clock, EVENT, FAILED, LAST, PENDING, RESERVED, STARTS, Seen, Stage, TOLD, Target, decide,
    target,
};
use crate::saved::{self, Saved};
use crate::{NAME, Offsets, Outcome, Table};

/// Times a rescue's request may go unanswered before it stops.
const ATTEMPTS: u16 = 30;

/// The room a String64 has.
const ROOM: usize = size_of::<[u8; 64]>();

/// A map is loading: copy its change while it's whole.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn loaded(main: usize, o: &Offsets) {
    shared(main).rescue.armed.store(1, Relaxed);
    if let Some(gd) = unsafe { single(main, o.gamedata) } {
        unsafe { keep(gd) };
    }
}

/// Copy the game's reserved change to pending while it's whole.
unsafe fn keep(gd: At<GameData>) {
    if unsafe { whole(gd, RESERVED[0]) } {
        unsafe { copy(gd, &RESERVED, &PENDING) };
    }
}

/// On Link's update, every seed.
///
/// # Safety
/// `actor` is Link, the offsets this build's.
pub(super) unsafe fn watch(main: usize, table: &Table, actor: At<Actor>) {
    let o = table.offsets;
    let (Some(events), Some(gd)) = (unsafe { (single(main, o.events), single(main, o.gamedata)) })
    else {
        return;
    };
    let state = &shared(main).rescue;
    unsafe {
        keep(gd);
        let name = arrival(events);
        let seen = Seen {
            reserved: name.is_some_and(|p| *p != 0),
            loading: get_bool(main, o, gd, saved::LOADING) == Some(true),
            playing: events.to(EventManager::PLAYING).is_some(),
            pending: whole(gd, PENDING[0]),
            frame: events.get(EventManager::FRAMES),
        };
        let since = state.since.load(Relaxed);
        let armed = state.armed.load(Relaxed) != 0;
        let from = state.from.load(Relaxed);
        let mut clock = Clock { since, from, armed };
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
                state.from.store(clock.from, Relaxed);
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
                let stage = match target(u32::from(tries), whole(gd, LAST[0])) {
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
unsafe fn send(
    main: usize,
    table: &Table,
    gd: At<GameData>,
    actor: At<Actor>,
    name: Option<*mut u8>,
) {
    let state = &shared(main).rescue;
    let o = table.offsets;
    let stage = state.stage.load(Relaxed);
    let outcome = if stage == Stage::Last as u32 || stage == Stage::Start as u32 {
        let to = match stage == Stage::Last as u32 {
            true => &LAST,
            false => match unsafe { get_bool(main, o, gd, saved::CHILDHOOD) } {
                Some(child) => &STARTS[usize::from(!child)],
                None => return,
            },
        };
        let mut texts = [[0u8; NAME]; 3];
        for (t, &id) in texts.iter_mut().zip(to) {
            if let Some(from) = unsafe { text(gd, id) } {
                unsafe { memcpy(t.as_mut_ptr(), chars(from), ROOM.min(NAME - 1)) };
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
unsafe fn record(main: usize, o: &Offsets, gd: At<GameData>) {
    unsafe {
        copy(gd, &PENDING[..2], &FAILED);
        clear(gd, PENDING[0]);
        if let Some(count) = entry(gd, INT, saved::RESCUES) {
            let n = count.get(Int::NOW).saturating_add(1);
            count.set(Int::NOW, n);
            count.set(Int::SAVED, n);
        }
        let child = get_bool(main, o, gd, saved::CHILDHOOD) == Some(true);
        dev::set_bool(main, o, gd, saved::RESCUED_CHILD, child);
    }
}

/// The String64 `id`.
pub(super) unsafe fn text(gd: At<GameData>, id: Saved<saved::String64>) -> Option<At<String64>> {
    unsafe { entry(gd, STRING64, id) }
}

/// A String64's current text.
fn chars(text: At<String64>) -> *mut u8 {
    text.within(String64::FIRST).ptr()
}

/// Whether a String64 holds a name: its first byte isn't 0.
pub(super) unsafe fn whole(gd: At<GameData>, id: Saved<saved::String64>) -> bool {
    unsafe { text(gd, id).is_some_and(|t| t.get(String64::FIRST) != 0) }
}

/// Copy each String64 of `from` to the one of `to` at its place, the
/// saved copy too.
unsafe fn copy(gd: At<GameData>, from: &[Saved<saved::String64>], to: &[Saved<saved::String64>]) {
    unsafe { copy_texts(gd, from, to, true) }
}

/// [`copy`], the current text only: for the game's own unsaved names.
pub(super) unsafe fn overwrite(
    gd: At<GameData>,
    from: &[Saved<saved::String64>],
    to: &[Saved<saved::String64>],
) {
    unsafe { copy_texts(gd, from, to, false) }
}

unsafe fn copy_texts(
    gd: At<GameData>,
    from: &[Saved<saved::String64>],
    to: &[Saved<saved::String64>],
    saved: bool,
) {
    for (&f, &t) in from.iter().zip(to) {
        let (Some(f), Some(t)) = (unsafe { text(gd, f) }, unsafe { text(gd, t) }) else {
            continue;
        };
        let copy = t.within(String64::SAVED).ptr().cast();
        let (t, f) = (chars(t), chars(f));
        unsafe {
            memcpy(t, f, ROOM);
            *t.add(ROOM - 1) = 0;
            if saved {
                memcpy(copy, t, ROOM);
            }
        }
    }
}

/// Empty a String64, the saved copy too: a 0 first byte reads as empty.
unsafe fn clear(gd: At<GameData>, id: Saved<saved::String64>) {
    if let Some(t) = unsafe { text(gd, id) } {
        unsafe {
            t.set(String64::FIRST, 0);
            t.set(String64::SAVED_FIRST, 0);
        }
    }
}

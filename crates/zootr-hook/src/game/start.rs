//! Return to Start in the game: the System page's guide shows
//! `Y: Warp (N64)`, its update says when it's up, and once Y
//! has shut the menu (`ui::start`), Link's update asks the map change flow
//! for [`RETURN_EVENT`] to the start the patch's fixed starts name for his
//! map, else the table's for his age.

use super::dev::{Arg, CHILD, get_bool, idle, map_change, request_event, set_bool, single};
use super::refill::{entry, get_int};
use super::songbook::now;
use super::{func, shared};
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::start_card::{EVENT, SHOWN};
use crate::starts::{find, fixed};
use crate::switches::{STRING64, STRING64_SIZE};
use crate::ui::start::ASK;
use crate::{ARG_ASK, ARG_WARP, NAME, Offsets, Outcome, RETURN_EVENT, Table, WARP, WARP_GUIDE};

/// The pause overlay's state, which says which page its guide is for, and
/// the System page's.
const OVERLAY_STATE: usize = 0x354;
const SYSTEM: u32 = 8;
/// The guide's key icons by id, and its guides by index: the System
/// page's own two, then the warp's.
pub(super) const A: u32 = 1;
pub(super) const B: u32 = 2;
pub(super) const X: u32 = 3;
pub(super) const Y: u32 = 4;
pub(super) const SELECT: u32 = 1;
pub(super) const BACK: u32 = 0;
/// GameData's String64 of the map Link is in.
const CURRENT_BANC: u32 = 0x1d61_89da;
/// GameData's `DungeonRoom`, the dungeon room he stands in.
const DUNGEON_ROOM: u32 = 0x9b52_9f63;

const _: () = assert!(ASK.0 == crate::ui::Buttons::Y.0);

pub(super) type GuideCount = unsafe extern "C" fn(usize, u32);
pub(super) type GuideSet = unsafe extern "C" fn(usize, u32, u32, u32);

/// The pause overlay set its guide strip for its state: on the System
/// page, add the warp's, and on the Randomizer tab, its sort's.
///
/// # Safety
/// Only the hooked function's entry calls this, with its overlay.
#[unsafe(no_mangle)]
unsafe extern "C" fn guides_set(_: usize, overlay: usize) {
    super::hooked(|main, table| unsafe {
        let o = table.offsets;
        let guides = match (
            *((overlay + OVERLAY_STATE) as *const u32),
            super::znx::shown(overlay),
        ) {
            (SYSTEM, _) if table.flags & WARP != 0 => {
                &[(A, SELECT), (B, BACK), (Y, WARP_GUIDE)][..]
            }
            (_, true) => return super::znx::guides(main, &o, overlay),
            _ => return,
        };
        let count: GuideCount = func(main, o.guide_count);
        let set: GuideSet = func(main, o.guide_set);
        count(overlay, guides.len() as u32);
        for (slot, &(button, guide)) in guides.iter().enumerate() {
            set(overlay, slot as u32, button, guide);
        }
    })
}

/// The System page is up this frame. A seed without the warp says
/// nothing, so Y there stays the game's.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
unsafe extern "C" fn system_update(_page: usize) {
    super::hooked(|main, table| {
        if table.flags & WARP != 0 {
            shared(main).ui.with(|s| s.system_ms = now());
        }
    });
}

/// On Link's update: once Y has shut the menu, ask for the warp. A busy
/// game (the menu's fade, a map load) is asked again next update, until
/// the ask goes stale.
///
/// # Safety
/// `actor` is Link.
pub(super) unsafe fn serve(main: usize, table: &Table, actor: At<Actor>) {
    let ui = &shared(main).ui;
    if !ui.with(|s| s.start.asked(now())) {
        return;
    }
    let outcome = unsafe { ask(main, table, actor) };
    if !matches!(outcome, Some(Outcome::Event | Outcome::Loading)) {
        ui.with(|s| s.start.done());
    }
}

/// On Link's update: once he's first been free to move for a while, show
/// the card that tells a new file about the warp. A busy game is asked
/// again next update.
///
/// # Safety
/// `actor` is Link.
pub(super) unsafe fn card(main: usize, table: &Table, actor: At<Actor>) {
    if table.flags & WARP == 0 {
        return;
    }
    let o = table.offsets;
    unsafe {
        let Some(gd) = single(main, o.gamedata) else {
            return;
        };
        if get_bool(main, o, gd, SHOWN.1) != Some(false) {
            return;
        }
        let free = idle(main, o).is_ok();
        if shared(main).ui.with(|s| s.card.step(free, now()))
            && matches!(
                request_event(main, o, actor, EVENT, &[], &[]),
                Outcome::Done
            )
        {
            set_bool(main, o, gd, SHOWN.1, true);
        }
    }
}

/// Request the warp from Link's map, where he stands in it, and his age. `None` where the table names
/// no start for them (a refused map), or GameData can't say.
unsafe fn ask(main: usize, table: &Table, actor: At<Actor>) -> Option<Outcome> {
    let o = table.offsets;
    let gd = unsafe { single(main, o.gamedata)? };
    let child = unsafe { get_bool(main, o, gd, CHILD)? };
    let banc = unsafe { current_banc(gd)? };
    let room = unsafe { get_int(gd, DUNGEON_ROOM) }.and_then(|r| u8::try_from(r).ok());
    let at = unsafe { actor.get(Actor::POSITION) };
    let link = room.map(|r| (r, at));
    let (asks, to) = find(fixed(), table.starts, banc, link, child)?;
    let mut texts = [to.map, to.spot, to.boot, asks].map(text);
    // The prompt's end after its shared beginning, kept short of the 0.
    let after = texts[3].iter_mut().take(NAME - 1).skip(asks.len());
    after.zip(to.ask).for_each(|(at, &b)| *at = b);
    let [map, spot, boot, air] = map_change();
    let args = [
        map,
        spot,
        boot,
        air,
        Arg::Text(ARG_ASK, 3),
        Arg::Bool(ARG_WARP, to.warp),
    ];
    let texts = [&texts[0], &texts[1], &texts[2], &texts[3]];
    Some(unsafe { request_event(main, o, actor, RETURN_EVENT, &texts, &args) })
}

/// Request `event`, a map change in the map change flow, to `texts` (the
/// map, the spot, the boot event), as a warp song lands with `warp`.
///
/// # Safety
/// `actor` is Link, the offsets this build's.
pub(super) unsafe fn go(
    main: usize,
    o: &Offsets,
    actor: At<Actor>,
    event: &[u8],
    texts: &[[u8; NAME]; 3],
    warp: bool,
) -> Outcome {
    let [map, spot, boot, air] = map_change();
    let args = [map, spot, boot, air, Arg::Bool(ARG_WARP, warp)];
    let texts = [&texts[0], &texts[1], &texts[2]];
    unsafe { request_event(main, o, actor, event, &texts, &args) }
}

/// `name` as a request's text: NUL padded, cut to fit.
fn text(name: &[u8]) -> [u8; NAME] {
    let mut out = [0; NAME];
    let n = name.len().min(NAME - 1);
    out[..n].copy_from_slice(&name[..n]);
    out
}

/// The name of the map Link is in, from GameData `gd`.
///
/// # Safety
/// `gd` is GameData; the name is good until the next map change.
pub(super) unsafe fn current_banc(gd: usize) -> Option<&'static [u8]> {
    let banc = unsafe { entry(gd, STRING64, CURRENT_BANC)? };
    // SAFETY: a String64's value is its 64 bytes, NUL ended.
    let banc = unsafe { core::slice::from_raw_parts(banc as *const u8, STRING64_SIZE) };
    banc.split(|&b| b == 0).next()
}

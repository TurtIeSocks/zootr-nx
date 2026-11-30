//! Return to Start in the game: the System page's guide shows
//! `Y: Warp (N64)`, its update says when it's up, and once Y
//! has shut the menu (`ui::start`), Link's update asks the map change flow
//! for [`RETURN_EVENT`] to the start the table names for his map and age.

use super::dev::{Arg, CHILD, get_bool, map_change, request_event, single};
use super::refill::entry;
use super::songbook::now;
use super::{func, shared};
use crate::starts::find;
use crate::switches::{STRING64, STRING64_SIZE};
use crate::ui::start::ASK;
use crate::{ARG_ASK, ARG_WARP, NAME, Offsets, Outcome, RETURN_EVENT, Table, WARP_GUIDE};

/// The pause overlay's state, which says which page its guide is for, and
/// the System page's.
const OVERLAY_STATE: usize = 0x354;
const SYSTEM: u32 = 8;
/// The guide's key icons by id, and its guides by index: the System
/// page's own two, then the warp's.
const A: u32 = 1;
const B: u32 = 2;
const Y: u32 = 4;
const SELECT: u32 = 1;
const BACK: u32 = 0;
/// GameData's String64 of the map Link is in.
const CURRENT_BANC: u32 = 0x1d61_89da;

const _: () = assert!(ASK.0 == crate::ui::Buttons::Y.0);

type GuideCount = unsafe extern "C" fn(usize, u32);
type GuideSet = unsafe extern "C" fn(usize, u32, u32, u32);

/// The pause overlay set its guide strip for its state: on the System
/// page, add the warp's.
///
/// # Safety
/// Only the hooked function's entry calls this, with its overlay.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".far2")]
unsafe extern "C" fn guides_set(_: usize, overlay: usize) {
    super::hooked(|main, table| unsafe {
        if *((overlay + OVERLAY_STATE) as *const u32) != SYSTEM {
            return;
        }
        let o = table.offsets;
        let count: GuideCount = func(main, o.guide_count);
        let set: GuideSet = func(main, o.guide_set);
        count(overlay, 3);
        for (slot, (button, guide)) in [(A, SELECT), (B, BACK), (Y, WARP_GUIDE)]
            .into_iter()
            .enumerate()
        {
            set(overlay, slot as u32, button, guide);
        }
    })
}

/// The System page is up this frame.
///
/// # Safety
/// Only the hooked function's entry calls this.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".far2")]
unsafe extern "C" fn system_update(_page: usize) {
    super::hooked(|main, _| shared(main).ui.with(|s| s.system_ms = now()));
}

/// On Link's update: once Y has shut the menu, ask for the warp. A busy
/// game (the menu's fade, a map load) is asked again next update, until
/// the ask goes stale.
///
/// # Safety
/// `actor` is Link.
#[inline(never)]
#[unsafe(link_section = ".far2")]
pub(super) unsafe fn serve(main: usize, table: &Table, actor: usize) {
    let ui = &shared(main).ui;
    if !ui.with(|s| s.start.asked(now())) {
        return;
    }
    let outcome = unsafe { ask(main, table, actor) };
    if !matches!(outcome, Some(Outcome::Event | Outcome::Loading)) {
        ui.with(|s| s.start.done());
    }
}

/// Request the warp from Link's map and age. `None` where the table names
/// no start for them (a refused map), or GameData can't say.
unsafe fn ask(main: usize, table: &Table, actor: usize) -> Option<Outcome> {
    let (texts, warp) = unsafe { here(main, table)? };
    let o = table.offsets;
    let [map, spot, boot, air] = map_change();
    let args = [
        map,
        spot,
        boot,
        air,
        Arg::Text(ARG_ASK, 3),
        Arg::Bool(ARG_WARP, warp),
    ];
    let texts = [&texts[0], &texts[1], &texts[2], &texts[3]];
    Some(unsafe { request_event(main, o, actor, RETURN_EVENT, &texts, &args) })
}

/// The start the table names for Link's map and age, as a map change's
/// texts (the map, the spot, the boot event, the prompt), and whether it
/// lands as a warp song does.
///
/// # Safety
/// The table's offsets are this build's.
pub(super) unsafe fn here(main: usize, table: &Table) -> Option<([[u8; NAME]; 4], bool)> {
    let o = table.offsets;
    let gd = unsafe { single(main, o.gamedata)? };
    let child = unsafe { get_bool(main, o, gd, CHILD)? };
    let banc = unsafe { entry(gd, STRING64, CURRENT_BANC)? };
    // SAFETY: a String64's value is its 64 bytes, NUL ended.
    let banc = unsafe { core::slice::from_raw_parts(banc as *const u8, STRING64_SIZE) };
    let banc = banc.split(|&b| b == 0).next().unwrap_or(banc);
    let (asks, to) = find(table.starts, banc, child)?;
    let mut texts = [to.map, to.spot, to.boot, asks].map(text);
    // The prompt's end after its shared beginning, kept short of the 0.
    let after = texts[3].iter_mut().take(NAME - 1).skip(asks.len());
    after.zip(to.ask).for_each(|(at, &b)| *at = b);
    Some((texts, to.warp))
}

/// Request `event`, a map change in the map change flow, to `texts` (the
/// map, the spot, the boot event), as a warp song lands with `warp`.
///
/// # Safety
/// `actor` is Link, the offsets this build's.
pub(super) unsafe fn go(
    main: usize,
    o: &Offsets,
    actor: usize,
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

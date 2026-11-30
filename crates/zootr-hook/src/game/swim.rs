//! The Bronze Scale: with swimming shuffled ([`crate::SHUFFLED_SWIM`]),
//! Link voids out of deep water until he owns a scale, as he would
//! falling into a pit, and comes back on the last ground he stood on
//! clear of water ([`crate::ground`]).

use super::chests::owned;
use super::{at, dev, func, shared};
use crate::ground::{Frame, Restart};
use crate::traps::COMPONENTS;
use crate::{OFFSETS, SHUFFLED_SWIM, Table};

/// Any scale lets him swim: the Bronze Scale's pouch name, and the Silver
/// and Gold Scales' `IsGet` Bools.
const BRONZE: &[u8] = b"Item_Rando_BronzeScale\0";
const SILVER: u32 = 0x1208_fb3e;
const GOLD: u32 = 0xccc1_909a;
/// Link's action verb, in his player object, and its value while he
/// swims, dashes or dives.
const VERB: usize = 0x36e8;
const SWIM: u32 = 84;
/// The verbs he stands on ground with: Wait and Walk. A fall, a jump and
/// a void's fade are others.
const STANDING: [u32; 2] = [40, 1];
/// Link's restart point among his components, its two slots' positions
/// and yaws, each pair 16 and 4 bytes apart.
const RESTART: usize = 0x358;
const RESTART_AT: usize = 0x18a4;
const RESTART_YAW: usize = 0x18c4;
/// The water at his character controller, and its in-water byte.
const WATER: usize = 0x38;
const IN_WATER: usize = 0x190;
/// An actor's messenger, and its id.
const MESSENGER: usize = 0x40;
const ACTOR_ID: usize = 0x3e8;
/// The message a void area sends: its kind, and the payload's death
/// reason (`FallIntoAbyss`), sub-reason and flag.
const FALL: u32 = 0x613b_0000;

#[repr(C)]
struct Payload {
    reason: u32,
    sub: u32,
    flag: u8,
}

/// Who a message goes to, and its kind.
#[repr(C)]
struct To {
    id: u32,
    kind: u32,
    zero: u8,
}

type Send = unsafe extern "C" fn(usize, usize, *const To, *const Payload) -> i32;

/// Each frame of Link's: in a seed with [`SHUFFLED_SWIM`], keeps his
/// restart point while he stands on it clear of water. In the water without a
/// scale it puts the kept one back, since the game moves it onto him
/// while he swims, and once he swims voids him out by sending him the
/// message a void area sends. With none kept on this map (he arrived in
/// the water), he swims to shore first. The put back runs through the
/// void's event too: the restart point must hold it until he's back.
///
/// # Safety
/// `actor` is the actor whose update the hook is in; the offsets are
/// this build's.
#[inline(never)]
#[unsafe(link_section = ".far2")]
pub(super) unsafe fn drown(main: usize, table: &Table, actor: usize) {
    if table.flags & SHUFFLED_SWIM == 0 {
        return;
    }
    let o = table.offsets;
    unsafe {
        let Some(owner) = dev::player(main, o, actor) else {
            return;
        };
        let Some(restart) = at(actor, COMPONENTS).and_then(|c| at(c, RESTART)) else {
            return;
        };
        let water = dev::controller(main, o, actor).and_then(|c| at(c, WATER));
        let in_water = water.is_some_and(|w| *((w + IN_WATER) as *const u8) == 1);
        if in_water && scaled(main, o) {
            return;
        }
        let verb = *((owner + VERB) as *const u32);
        let now = Frame {
            in_water,
            standing: STANDING.contains(&verb),
            at: *((actor + dev::POSITION) as *const [f32; 3]),
            restart: Restart {
                at: *((restart + RESTART_AT) as *const [f32; 3]),
                yaw: *((restart + RESTART_YAW) as *const f32),
            },
        };
        let Some(back) = shared(main).with(|l| l.ground().frame(now)) else {
            return;
        };
        for slot in 0..2 {
            *((restart + RESTART_AT + 16 * slot) as *mut [f32; 3]) = back.at;
            *((restart + RESTART_YAW + 4 * slot) as *mut f32) = back.yaw;
        }
        if verb != SWIM || dev::playing(main, o) != Some(false) {
            return;
        }
        let to = To {
            id: *((actor + ACTOR_ID) as *const u32),
            kind: FALL,
            zero: 0,
        };
        let payload = Payload {
            reason: 8,
            sub: 0,
            flag: 1,
        };
        let send: Send = func(main, OFFSETS.funcs.send);
        send(actor + MESSENGER, 0, &to, &payload);
    }
}

/// Whether Link owns a scale, or the game isn't up to say.
#[unsafe(link_section = ".far2")]
unsafe fn scaled(main: usize, o: &crate::Offsets) -> bool {
    unsafe {
        let Some(gd) = dev::single(main, o.gamedata) else {
            return true;
        };
        let got = |hash| dev::get_bool(main, o, gd, hash) != Some(false);
        got(SILVER) || got(GOLD) || owned(main, o).is_none_or(|owns| owns(BRONZE))
    }
}

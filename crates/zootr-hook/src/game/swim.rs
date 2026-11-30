//! The Bronze Scale: with swimming shuffled ([`crate::SHUFFLED_SWIM`]),
//! Link voids out of deep water until he owns a scale, as he would
//! falling into a pit.

use super::chests::owned;
use super::{dev, func};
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

/// Each frame of Link's: in a seed with [`SHUFFLED_SWIM`], voids him out
/// once he swims without a scale, by sending him the message a void area
/// sends.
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
        if *((owner + VERB) as *const u32) != SWIM || dev::playing(main, o) != Some(false) {
            return;
        }
        let Some(gd) = dev::single(main, o.gamedata) else {
            return;
        };
        let got = |hash| dev::get_bool(main, o, gd, hash) != Some(false);
        if got(SILVER) || got(GOLD) || owned(main, o).is_none_or(|owns| owns(BRONZE)) {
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

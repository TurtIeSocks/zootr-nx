//! The Bronze Scale: with swimming shuffled ([`crate::SHUFFLED_SWIM`]),
//! Link voids out of deep water until he owns a scale, as he would
//! falling into a pit, and comes back on the last ground he stood on
//! clear of water ([`crate::ground`]).

use super::chests::owned;
use super::{dev, func, shared};
use crate::ground::{Frame, Restart};
use crate::layout::At;
use crate::layout::actor::{Actor, Components, Controller, Player, PlayerComponent, Water};
use crate::{OFFSETS, SHUFFLED_SWIM, Table};

/// Any scale lets him swim: the Bronze Scale's pouch name, and the Silver
/// and Gold Scales' `IsGet` Bools.
const BRONZE: &[u8] = b"Item_Rando_BronzeScale\0";
const SILVER: u32 = 0x1208_fb3e;
const GOLD: u32 = 0xccc1_909a;
/// Link's action verb while he swims, dashes or dives.
const SWIM: u32 = 84;
/// The verbs he stands on ground with: Wait and Walk. A fall, a jump and
/// a void's fade are others.
const STANDING: [u32; 2] = [40, 1];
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
pub(super) unsafe fn drown(main: usize, table: &Table, actor: At<Actor>) {
    if table.flags & SHUFFLED_SWIM == 0 {
        return;
    }
    let o = table.offsets;
    unsafe {
        let Some(owner) = dev::player(main, o, actor) else {
            return;
        };
        let Some(restart) = actor.part(Components::PLAYER) else {
            return;
        };
        let water = dev::controller(main, o, actor).and_then(|c| c.to(Controller::WATER));
        let in_water = water.is_some_and(|w| w.get(Water::IN) == 1);
        if in_water && scaled(main, o) {
            return;
        }
        let verb = owner.get(Player::VERB);
        let now = Frame {
            in_water,
            standing: STANDING.contains(&verb),
            at: actor.get(Actor::POSITION),
            restart: Restart {
                at: restart.get(PlayerComponent::RESTART_AT),
                yaw: restart.get(PlayerComponent::RESTART_YAW),
            },
        };
        let Some(back) = shared(main).with(|l| l.ground().frame(now)) else {
            return;
        };
        for slot in 0..2 {
            restart.set(PlayerComponent::RESTART_AT.nth(slot, 16), back.at);
            restart.set(PlayerComponent::RESTART_YAW.nth(slot, 4), back.yaw);
        }
        if verb != SWIM || dev::playing(main, o) != Some(false) {
            return;
        }
        let to = To {
            id: actor.get(Actor::ID),
            kind: FALL,
            zero: 0,
        };
        let payload = Payload {
            reason: 8,
            sub: 0,
            flag: 1,
        };
        let send: Send = func(main, OFFSETS.funcs.send);
        send(actor.within(Actor::MESSENGER).0, 0, &to, &payload);
    }
}

/// Whether Link owns a scale, or the game isn't up to say.
unsafe fn scaled(main: usize, o: &crate::Offsets) -> bool {
    unsafe {
        let Some(gd) = dev::single(main, o.gamedata) else {
            return true;
        };
        let got = |hash| dev::get_bool(main, o, gd, hash) != Some(false);
        got(SILVER) || got(GOLD) || owned(main, o).is_none_or(|owns| owns(BRONZE))
    }
}

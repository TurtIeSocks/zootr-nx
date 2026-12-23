//! The Bunny Hood's speed: Link moves faster while he wears it. The run
//! node, a hop's takeoff (from over the hop's cap and from under it) and
//! the stop ask the character controller for his speed through calls the
//! patch sends here in every seed. Only a seed with a speed over 100%
//! changes it, so a hop keeps the run's pace in the air and a stop slides
//! as far as the run carries. Backflips and side hops ask from other calls
//! and stay as they are.

use super::{func, main, table};
use crate::OFFSETS;
use crate::layout::At;
use crate::layout::actor::{Components, MoveState, PlayerComponent};

/// The Bunny Hood, as the mask Link shows ([`PlayerComponent::MASK`]).
const BUNNY: u32 = 5;

/// The speed setter: Player's move state, the direction to move in, and
/// metres a frame. It reads no other register.
type Setter = unsafe extern "C" fn(usize, *const f32, f32);

/// Called in place of each of those speed requests, with its arguments.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hood_speed(state: At<MoveState>, dir: *const f32, speed: f32) {
    let percent = table().map_or(100, |(_, t)| t.bunny);
    let speed = match percent > 100 && unsafe { wears_hood(state) } {
        true => speed * percent as f32 / 100.0,
        false => speed,
    };
    // SAFETY: the offset was found in this build of `main`.
    unsafe {
        let setter: Setter = func(main(), OFFSETS.funcs.run_setter);
        setter(state.0, dir, speed)
    }
}

/// Whether the actor moving by `state` shows the hood.
///
/// # Safety
/// `state` is Player's move state, as the run node passes it.
unsafe fn wears_hood(state: At<MoveState>) -> bool {
    (unsafe { shown_mask(state) }) == Some(BUNNY)
}

/// The mask Link shows.
///
/// # Safety
/// As [`wears_hood`].
unsafe fn shown_mask(state: At<MoveState>) -> Option<u32> {
    unsafe {
        let link = state.to(MoveState::ACTOR)?;
        let player = link.part(Components::PLAYER)?;
        Some(player.get(PlayerComponent::MASK))
    }
}

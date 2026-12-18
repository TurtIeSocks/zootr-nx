//! The Bunny Hood's speed: Link moves faster while he wears it. The run
//! node, a hop's takeoff (from over the hop's cap and from under it) and
//! the stop ask the character controller for his speed through calls the
//! patch sends here in every seed. Only a seed with a speed over 100%
//! changes it, so a hop keeps the run's pace in the air and a stop slides
//! as far as the run carries. Backflips and side hops ask from other calls
//! and stay as they are.

use super::{at, func, main, table};
use crate::OFFSETS;
use crate::traps::COMPONENTS;

/// The mask Player shows, which the game sets each frame from the head
/// slot by the worn actor's name: 0 for none or a mask put away with the
/// D-pad, 5 for the Bunny Hood. It lives in a part of the component at
/// `+0x358` of Player's components (`+0x7c0`, kind at `+0x34`).
const MASK: usize = 0x7f4;
const BUNNY: u32 = 5;

/// The speed setter: Player's move state, the direction to move in, and
/// metres a frame. It reads no other register.
type Setter = unsafe extern "C" fn(usize, *const f32, f32);

/// Called in place of each of those speed requests, with its arguments.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hood_speed(state: usize, dir: *const f32, speed: f32) {
    let percent = table().map_or(100, |(_, t)| t.bunny);
    let speed = match percent > 100 && unsafe { wears_hood(state) } {
        true => speed * percent as f32 / 100.0,
        false => speed,
    };
    // SAFETY: the offset was found in this build of `main`.
    unsafe {
        let setter: Setter = func(main(), OFFSETS.funcs.run_setter);
        setter(state, dir, speed)
    }
}

/// Whether the actor moving by `state` shows the hood.
///
/// # Safety
/// `state` is Player's move state, as the run node passes it.
unsafe fn wears_hood(state: usize) -> bool {
    (unsafe { shown_mask(state) }) == Some(BUNNY)
}

/// The mask kind shown, see [`MASK`].
///
/// # Safety
/// As [`wears_hood`].
unsafe fn shown_mask(state: usize) -> Option<u32> {
    unsafe {
        let actor = at(state, 0x18)?;
        let model = at(at(actor, COMPONENTS)?, 0x358)?;
        Some(*((model + MASK) as *const u32))
    }
}

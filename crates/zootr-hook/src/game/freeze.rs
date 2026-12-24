//! Springing the ice traps Link has got, on his update.

use core::sync::atomic::Ordering::Relaxed;

use super::dev::{clock, player, playing, start};
use super::shared;
use crate::layout::At;
use crate::layout::actor::{Actor, BadConditions, Components};
use crate::traps::step;
use crate::{Outcome, Table};

/// Start the trap event for the next trap waiting, while no event plays
/// and the last has thawed ([`step`]).
///
/// # Safety
/// `actor` is the actor whose update is hooked, and the table's offsets
/// are this build's.
pub unsafe fn freeze(main: usize, table: &Table, actor: At<Actor>) {
    let o = table.offsets;
    let shared = shared(main);
    let nothing_to_do = shared.traps.load(Relaxed) == 0 && shared.sensing.load(Relaxed) == 0;
    if nothing_to_do
        || unsafe { playing(main, o) } != Some(false)
        || unsafe { player(main, o, actor) }.is_none()
    {
        return;
    }
    let Some(conditions) = (unsafe { actor.part(Components::BAD_CONDITIONS) }) else {
        return;
    };
    let on = unsafe { conditions.get(BadConditions::ON) };
    let (now, rate) = clock();
    step(shared, on, now, rate, |event| {
        let outcome = unsafe { start(main, o, actor, event) };
        outcome == Outcome::Done
    });
}

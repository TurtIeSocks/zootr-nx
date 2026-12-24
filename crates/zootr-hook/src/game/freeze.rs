//! Springing the ice traps Link has got, on his update.

use core::sync::atomic::Ordering::Relaxed;

use super::dev::{clock, player, playing, single, start};
use super::shared;
use crate::layout::At;
use crate::layout::actor::{Actor, BadConditions, Components};
use crate::traps::{EVENT, step};
use crate::{Offsets, Outcome, Table};

/// Start the trap event for the next trap waiting, or take the last one's
/// sensor away, while no event plays ([`step`]).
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
    let make = || unsafe { start(main, o, actor, EVENT) } == Outcome::Done;
    step(shared, on, now, rate, make, || unsafe { take(main, o) });
}

/// Take the condition sensor away, as the game's own node does
/// (`OneShotRequestDeleteConditionSensor`), which only an event runs.
unsafe fn take(main: usize, o: &Offsets) {
    let Some(systems) = (unsafe { single(main, o.systems) }) else {
        return;
    };
    let sensors = unsafe { o.condition_sensors.of(main)(systems) };
    if !sensors.is_null() {
        unsafe { o.take_sensor.of(main)(sensors) };
    }
}

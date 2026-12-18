//! Ganon's Boss Key from its goal: see [`crate::goal_key`].

use super::dev::{get_bool, get_bool_exp, idle, request_event, single};
use super::shared;
use super::songbook::now;
use crate::goal_key::{EVENT, GOAL, HELD};
use crate::{Outcome, Table};

/// On Link's update: once the key's goal holds and the key isn't held,
/// and he's been free to move for a while, ask for the grant. A busy game
/// is asked again next update; a taken ask waits out another settle, and
/// the held flag stops it once the key is in.
///
/// # Safety
/// `actor` is Link.
pub(super) unsafe fn give(main: usize, table: &Table, actor: usize) {
    let o = table.offsets;
    unsafe {
        let Some(gd) = single(main, o.gamedata) else {
            return;
        };
        let due = get_bool_exp(main, o, gd, GOAL.1) == Some(true)
            && get_bool(main, o, gd, HELD) == Some(false);
        let free = due && idle(main, o).is_ok();
        let ui = &shared(main).ui;
        if ui.with(|s| s.goal_key.step(free, now()))
            && matches!(
                request_event(main, o, actor, EVENT, &[], &[]),
                Outcome::Done
            )
        {
            // Wait out another settle, by which time the grant has run.
            ui.with(|s| s.goal_key.step(false, now()));
        }
    }
}

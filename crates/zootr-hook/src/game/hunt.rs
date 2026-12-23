//! Triforce Hunt's win: see [`crate::hunt`].

use super::dev::{get_bool_exp, idle, request_event, single};
use super::shared;
use super::songbook::now;
use crate::hunt::{EVENT, SAVE};
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::saved::{GANON_BEATEN, TRIFORCE_DUE};
use crate::{Outcome, Table};

/// On Link's update: once the hunt's goal holds and Link has been free to
/// move a while, ask for [`SAVE`]. Once it has run and Ganon's quest reads
/// complete, wait out another settle and ask for [`EVENT`]. `saved` lives
/// in the hook alone, so a won file loaded again plays on.
///
/// # Safety
/// `actor` is Link.
pub(super) unsafe fn win(main: usize, table: &Table, actor: At<Actor>) {
    let o = table.offsets;
    unsafe {
        let Some(gd) = single(main, o.gamedata) else {
            return;
        };
        let ui = &shared(main).ui;
        let saved = ui.with(|s| s.hunt.saved());
        let due = match saved {
            false => get_bool_exp(main, o, gd, TRIFORCE_DUE) == Some(true),
            true => get_bool_exp(main, o, gd, GANON_BEATEN) == Some(true),
        };
        let free = due && idle(main, o).is_ok();
        if !ui.with(|s| s.hunt.step(free, now())) {
            return;
        }
        let event = if saved { EVENT } else { SAVE };
        if matches!(
            request_event(main, o, actor, event, &[], &[]),
            Outcome::Done
        ) {
            ui.with(|s| s.hunt.ran());
        }
    }
}

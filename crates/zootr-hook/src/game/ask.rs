//! The seed events the hook asks for once a BoolExp holds: Ganon's Boss
//! Key from its goal ([`crate::goal_key`]) and a touched fairy's give
//! ([`crate::fairies`]). They share one settle: the shared page has no
//! room for two.

use super::dev::{get_bool, get_bool_exp, idle, request_event, single};
use super::shared;
use super::songbook::now;
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::saved::{FAIRY_DUE, GANONS_BOSS_KEY_DUE, HAS_GANONS_BOSS_KEY};
use crate::{Outcome, Table, fairies, goal_key};

/// On Link's update: once an event is due and he's been free to move for
/// a while, ask for the first due. A busy game is asked again next update;
/// a taken ask waits out another settle, by which time the event has run
/// and is no longer due.
///
/// # Safety
/// `actor` is Link.
pub(super) unsafe fn when_due(main: usize, table: &Table, actor: At<Actor>) {
    let o = table.offsets;
    unsafe {
        let Some(gd) = single(main, o.gamedata) else {
            return;
        };
        let holds = |exp| get_bool_exp(main, o, gd, exp) == Some(true);
        // No table of the two: a pointer in one needs relocating.
        let due = if holds(GANONS_BOSS_KEY_DUE)
            && get_bool(main, o, gd, HAS_GANONS_BOSS_KEY) == Some(false)
        {
            Some(goal_key::EVENT)
        } else if holds(FAIRY_DUE) {
            Some(fairies::EVENT)
        } else {
            None
        };
        let free = due.is_some() && idle(main, o).is_ok();
        let ui = &shared(main).ui;
        if let Some(event) = due
            && ui.with(|s| s.asks.step(free, now()))
            && matches!(
                request_event(main, o, actor, event, &[], &[]),
                Outcome::Done
            )
        {
            ui.with(|s| s.asks.step(false, now()));
        }
    }
}

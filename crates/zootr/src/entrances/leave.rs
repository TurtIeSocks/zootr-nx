//! [`EVENT`], the map change a shuffled boss doorway starts (boss entrances
//! spec). A shutter that can lock opens a safety section as Link opens it,
//! in which the game doesn't save, and ends it once its own event is over.
//! The doorway takes him before that, and the shutter goes with its map: the
//! game never saved again until it was closed (live, 2026-12-17). So this
//! ends the section first, as the escape from Ganon's tower does, and then
//! runs the vanilla map change, its autosave included.

use anyhow::{Context, Result};
use ounce_formats::{EntryPoint, EventKind, Flowchart};
use ounce_romfs::Romfs;

use crate::flows::{self, Rewrites};
use crate::known::{Name, field, flag, flow};
use crate::rsdb;
use crate::steps::BANC;

/// The event's name, its entry's and its event row's.
pub const EVENT: &str = "Rando_BossDoor";

const LEAVE: (&Name, &Name) = (
    field::GAME_SYSTEM_ACTOR,
    flow::EVENT_TRIGGER_LEAVE_GAME_SAFETY_SECTION,
);

/// Adds [`EVENT`] to the map change flow.
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, BANC, entry)
}

fn entry(flow: &mut Flowchart) -> Result<()> {
    let change = (flow.entry_points.iter())
        .find(|e| e.name == flag::ENTRY_POINT0.get())
        .with_context(|| format!("{BANC} has no {}", flag::ENTRY_POINT0))?;
    let (then, vars) = (change.main, change.vars.clone());
    let mut leaves = flow.events[flows::only(flow, LEAVE)? as usize].kind.clone();
    if let EventKind::Action { next, .. } = &mut leaves {
        *next = then;
    }
    let main = flow.push(leaves);
    flow.entry_points.push(EntryPoint {
        name: EVENT.into(),
        main: Some(main),
        vars,
    });
    Ok(())
}

/// [`EVENT`]'s event row: the map change's own.
pub fn event(events: &mut rsdb::Events) -> Result<()> {
    events.copy(EVENT, BANC)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boss_door_ends_the_shutters_section_then_changes_the_map() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = flows::timeline(&romfs, BANC).unwrap();
        let vanilla = flows::only(&flow, LEAVE).unwrap();
        entry(&mut flow).unwrap();
        let named = |name: &str| flow.entry_points.iter().find(|e| e.name == name).unwrap();
        let (door, change) = (named(EVENT), named(flag::ENTRY_POINT0.get()));
        let main = door.main.unwrap();
        assert_eq!(flows::running(&flow, LEAVE), [vanilla, main]);
        let leaves = |e: u16| match &flow.events[e as usize].kind {
            EventKind::Action { next, params, .. } => (*next, params.clone()),
            other => panic!("{other:?}"),
        };
        assert_eq!(leaves(main), (change.main, leaves(vanilla).1));
        assert_eq!(door.vars, change.vars);
    }
}

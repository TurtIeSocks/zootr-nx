//! [`EVENT`], the map change a grotto's made door starts: the vanilla one,
//! reserved with no starter. A map change starts its arrival from the
//! actor bearing the arrival point's name, and a grotto's arrival points
//! have none: the leaf's door stands in the room, which an arrival from
//! another map never finds (live, 2026-12-20). A starter of their own at
//! each mouth hung other arrivals, since doors near an arrival count
//! toward the entrance actor cap, and a bare event actor starts nothing.
//! With no starter the boot event runs by itself, as a warp song's does.

use anyhow::{Result, ensure};
use ounce_formats::Flowchart;

use crate::flows::{self, BANC_CHANGE, Rewrites, params_mut, set, string};
use crate::known::{field, flag};
use crate::rsdb;
use crate::steps::BANC;

/// The event's name, its entry's and its event row's.
pub const EVENT: &str = "Rando_GrottoDoor";

/// Adds [`EVENT`] to the map change flow.
pub fn flows(romfs: &ounce_formats::Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, BANC, entry)
}

fn entry(flow: &mut Flowchart) -> Result<()> {
    let copies = flows::copy_entry(flow, flag::ENTRY_POINT0.get(), EVENT)?;
    let reserves = flows::running(flow, BANC_CHANGE);
    let mine: Vec<u16> = (copies.values().copied())
        .filter(|e| reserves.contains(e))
        .collect();
    ensure!(
        !mine.is_empty(),
        "{BANC}'s {} reserves no map change",
        flag::ENTRY_POINT0
    );
    for e in mine {
        let params = params_mut(&mut flow.events[e as usize].kind);
        set(params, field::EVENT_STARTER_NAME.get(), string(""))?;
    }
    Ok(())
}

/// [`EVENT`]'s event row: the map change's own.
pub fn event(events: &mut rsdb::Events) -> Result<()> {
    events.copy(EVENT, BANC)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::param;

    #[test]
    fn a_grotto_door_changes_the_map_with_no_starter() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = flows::timeline(&romfs, BANC).unwrap();
        let before = flows::running(&flow, BANC_CHANGE);
        entry(&mut flow).unwrap();
        let door = (flow.entry_points.iter())
            .find(|e| e.name == EVENT)
            .unwrap();
        let change = (flow.entry_points.iter())
            .find(|e| e.name == flag::ENTRY_POINT0.get())
            .unwrap();
        assert_eq!(door.vars, change.vars);
        let starter = |e: &u16| {
            let params = flows::params_of(&flow.events[*e as usize].kind).unwrap();
            param(params, field::EVENT_STARTER_NAME.get()).map(str::to_owned)
        };
        let theirs = flows::reachable(&flow, flag::ENTRY_POINT0.get()).unwrap();
        let mine = flows::reachable(&flow, EVENT).unwrap();
        let after = flows::running(&flow, BANC_CHANGE);
        // Its own reserves name no starter, and the vanilla ones are as they were.
        let own: Vec<_> = after.iter().filter(|e| !before.contains(e)).collect();
        assert!(!own.is_empty());
        assert!(
            own.iter()
                .all(|e| mine.contains(e) && starter(e).as_deref() == Some(""))
        );
        let vanilla: Vec<_> = before.iter().filter(|e| theirs.contains(e)).collect();
        assert!(!vanilla.is_empty());
        assert!(vanilla.iter().all(|e| starter(e).as_deref() != Some("")));
    }
}

//! [`EVENT`], an event every seed adds to the map change flow that only
//! autosaves, as the flow's own autosave does, so `dev play` saves on
//! demand (the gauntlet's persist run).

use anyhow::{Context, Result};
use ounce_formats::{EntryPoint, EventKind, Flowchart};

use crate::flows;
use crate::rsdb;
use crate::starting::AUTOSAVE;
use crate::steps::BANC;

/// The event's name, its entry's and its event row's.
pub const EVENT: &str = "Rando_Save";

/// Add [`EVENT`] to the map change flow: a copy of its own autosave.
pub(crate) fn entry(flow: &mut Flowchart) -> Result<()> {
    let save = *(flows::running(flow, AUTOSAVE).first())
        .with_context(|| format!("{BANC} never autosaves"))?;
    let EventKind::Action {
        actor,
        action,
        ref params,
        ..
    } = flow.events[save as usize].kind
    else {
        unreachable!("running finds actions");
    };
    let params = params.clone();
    let main = flow.push(EventKind::Action {
        next: None,
        actor,
        action,
        params,
    });
    flow.entry_points.push(EntryPoint {
        name: EVENT.into(),
        main: Some(main),
        vars: vec![],
    });
    Ok(())
}

/// [`EVENT`]'s event row: the map change's own.
pub(crate) fn events(events: &mut rsdb::Events) -> Result<()> {
    events.copy(EVENT, BANC)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::Rewrites;
    use crate::game::dev_dump;

    #[test]
    fn the_save_event_only_autosaves() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        crate::return_start::branch(&romfs, &mut rewrites, false).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(BANC)])
            .unwrap()
            .unwrap();
        let entry = flow.entry_points.iter().find(|e| e.name == EVENT);
        let main = entry.and_then(|e| e.main).unwrap();
        assert!(flows::running(&flow, AUTOSAVE).contains(&main));
        let EventKind::Action { next, .. } = flow.events[main as usize].kind else {
            panic!("not an action");
        };
        assert_eq!(next, None, "it ends once saved");
    }
}

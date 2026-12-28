//! [`EVENT`], an event every seed adds to the map change flow that only
//! autosaves, as the flow's own autosave does, so `dev play` saves on
//! demand (the gauntlet's persist run).

use anyhow::{Context, Result};
use ounce_formats::Flowchart;

use crate::flows;
use crate::opening::AUTOSAVE;
use crate::rsdb;
use crate::steps::BANC;

/// The event's name, its entry's and its event row's.
pub const EVENT: &str = "Rando_Save";

/// Add [`EVENT`] to the map change flow: a copy of its own autosave.
pub(crate) fn entry(flow: &mut Flowchart) -> Result<()> {
    let save = *(flows::running(flow, AUTOSAVE).first())
        .with_context(|| format!("{BANC} never autosaves"))?;
    let main = flow.copy(save, None);
    flow.add_entry(EVENT, main)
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
    use crate::settings::NewGame;

    #[test]
    fn the_save_event_only_autosaves() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        let off = NewGame::default();
        crate::return_prompt::branch(&mut rewrites, &Default::default(), &off).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(BANC)])
            .unwrap()
            .unwrap();
        let main = flow.start(EVENT).unwrap();
        assert!(flows::running(&flow, AUTOSAVE).contains(&main));
        let next = flow.next(main);
        assert_eq!(next, None, "it ends once saved");
    }
}

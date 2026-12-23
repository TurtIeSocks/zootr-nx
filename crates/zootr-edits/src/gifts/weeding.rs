//! The weeding Kokiri offers his weeding until he's paid for it. His talk
//! goes to the early talk, the one that asks for the weeding and pays for
//! it, only while the castle and forest stone quests aren't done. After
//! either, he never paid. His talk now asks first whether he's paid: until
//! then it goes to the early talk, and after it runs on as it did.

use anyhow::Result;
use ounce_formats::Flowchart;

use crate::flows::{self, ask_bool};
use crate::known::entry;

/// `flow`'s talk asks Bool `paid` first, to the early talk while it's unset.
pub(super) fn offered_until_paid(flow: &mut Flowchart, paid: &str) -> Result<()> {
    let first = flow.start(entry::TALK)?;
    let started = flows::calls(flow, entry::GAME_STARTED_TALK);
    let started = flows::one(flow, started, "calls to its early talk")?;
    let ask = ask_bool(flow, paid, first, started)?;
    flow.set_start(entry::TALK, Some(ask))
}

#[cfg(test)]
mod tests {
    use ounce_formats::EventKind;

    use super::*;
    use crate::flows::GAME_DATA;
    use crate::gifts::{GIFTS, WEEDING};

    /// After the edit the talk asks the paid Bool: unset runs the early
    /// talk, set runs the castle and stone questions as before.
    #[test]
    fn the_talk_goes_to_the_weeding_until_it_is_paid() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let paid = (GIFTS.iter().find(|g| g.flow == WEEDING))
            .and_then(|g| g.found())
            .unwrap();
        let mut flow = flows::load(&romfs, WEEDING).unwrap().unwrap();
        let talk = |f: &Flowchart| f.start(entry::TALK).unwrap();
        let was = talk(&flow);
        offered_until_paid(&mut flow, &paid).unwrap();
        let asks = talk(&flow);
        let params = flows::params_of(&flow.events[asks as usize].kind).unwrap();
        assert_eq!(flows::param(params, GAME_DATA), Some(paid.as_str()));
        let paid = flow.case(asks, EventKind::YES).unwrap();
        assert_eq!(paid, was, "paid runs the talk as it was");
        let unpaid = flow.case(asks, EventKind::NO).unwrap();
        let EventKind::SubFlow { entry_point, .. } = &flow.events[unpaid as usize].kind else {
            panic!("unpaid runs no call");
        };
        assert_eq!(entry_point, entry::GAME_STARTED_TALK.get());
    }
}

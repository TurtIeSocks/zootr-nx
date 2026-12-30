//! King Zora moves aside for Ruto's letter. The scene that shows him do it is
//! what carries him there: with it skipped he takes his new seat only as the
//! map next loads, and until then he blocks the way and won't talk
//! (maintainer, 2026-12-30). So he's warped to it once the letter moves the
//! quest on.

use anyhow::{Context, Result, ensure};
use oot_api::GetStoneOfWater;
use ounce_formats::{Flowchart, Link};

use crate::flows::{self, Rewrites};
use crate::known::{ActorName, EntryName, FlowName, actor, entry, field, flow, scene};
use crate::steps;

/// The scene he moves in.
pub(super) const MOVES: &FlowName = scene::ZORA_0010;
const KING: &ActorName = actor::NPC_ZORA_KING_ZORA_CHILD;
/// Warps an NPC to one of the seats its placement links. This flow does it to
/// Ruto, to her second of two. His new seat is his second of two as well.
/// Seats count from 1: a 0 left him where he was (played, 2026-12-30).
const TO_SEAT: &EntryName = entry::EVENT_AI_SCHEDULE_WARP_TO_ANCHOR;
const RUTO: &ActorName = actor::NPC_ZORA_RUTO_CHILD_001;

/// The quest's step he moves aside at, which his seat reads.
fn moved(flow: &Flowchart) -> Vec<u16> {
    let (_, step) = steps::named(GetStoneOfWater::Step07);
    flows::running_on(flow, steps::PROGRESS, field::STEP_NAME, &step)
}

/// Warp him to his new seat after each step that moves him.
pub(super) fn aside(out: &mut Rewrites) -> Result<()> {
    out.edit(flow::GET_STONE_OF_WATER, |f| {
        let [(_, seat)] = flows::events(f, (RUTO, TO_SEAT))[..] else {
            anyhow::bail!("{} doesn't seat {RUTO} once", f.name);
        };
        let seat = seat.clone();
        let king = f.actors.iter().find(|a| a.name == *KING).cloned();
        let king = king.with_context(|| format!("{} has no {KING}", f.name))?;
        let steps = moved(f);
        ensure!(!steps.is_empty(), "nothing moves {KING} aside");
        for at in steps {
            let warp = f.act(&king, TO_SEAT, seat.clone(), f.next(at));
            f.link(Link::Next(at), Some(warp))?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Flows;
    use crate::settings::Skips;

    #[test]
    fn king_zora_takes_his_new_seat_as_soon_as_the_letter_moves_the_quest() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let (out, _) = super::super::skip(&romfs, &all, &Skips::every()).unwrap();
        let flow = out.flow(flow::GET_STONE_OF_WATER.get()).unwrap();
        let seats = flows::running(&flow, (KING, TO_SEAT));
        let steps = moved(&flow);
        assert!(!steps.is_empty());
        for at in steps {
            assert!(seats.contains(&flow.next(at).unwrap()), "{at}");
        }
    }
}

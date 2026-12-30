//! The hour a spot is swept at. A giver talked to is swept at noon, when
//! the game has them out: the other machine's saved file loads at night,
//! and at the ranch Malon's talk found no one (2026-11-17). Richard's
//! owner takes him back only after dark. A Gold
//! Skulltula is swept at midnight: most of those outdoors come out only at
//! night. Every other spot keeps the hour the file loads at.

use anyhow::Result;

use super::plan::{Planned, Trigger};
use crate::dev::{Dev, Request};
use oot_api::Check;
use zootr_logic::holders::pickups::SKULLTULAS;

pub(super) const NOON: u32 = 12;
const EVENING: u32 = 20;
const MIDNIGHT: u32 = 0;

fn hour(p: &Planned) -> Option<u32> {
    match &p.trigger {
        Trigger::Talk { .. } if p.spot.hash == Check::MarketLostDog.hash() => Some(EVENING),
        Trigger::Talk { .. } => Some(NOON),
        Trigger::Open { .. } if SKULLTULAS.places(&p.spot.holder) => Some(MIDNIGHT),
        _ => None,
    }
}

/// Set the hour `p` is swept at, before the teleport that spawns
/// the people there.
pub(super) fn set(dev: &Dev, p: &Planned) -> Result<()> {
    if let Some(h) = hour(p) {
        dev.ask(&Request::Time(h))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{MapName, actor};
    use zootr_game::needs_names;

    #[test]
    fn a_talk_is_swept_at_noon_a_skulltula_at_midnight_and_the_rest_at_the_files_hour() {
        needs_names!();
        let talk = Trigger::Talk {
            map: MapName::of("FakeHill_Child"),
            at: [0.0; 3],
            face: [0.0, 0.0, 1.0],
            steps: vec![],
            ready: vec![],
            then: None,
            give: None,
            counter: false,
            halt: None,
        };
        assert_eq!(hour(&Planned::with(talk)), Some(NOON));
        let skip = Trigger::Skip("out of scope".into());
        assert_eq!(hour(&Planned::with(skip)), None);
        let mut open = Planned::open(&MapName::of("FakeHill_Child"));
        assert_eq!(hour(&open), None);
        open.spot.holder = actor::ENEMY_SKULLTULA_GOLD.to_string();
        assert_eq!(hour(&open), Some(MIDNIGHT));
    }
}

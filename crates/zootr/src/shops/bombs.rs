//! A shop sells bombs only once the Goron's Ruby quest is complete, when
//! the vanilla game hands Link his Bomb Bag: before it, the keeper says
//! they aren't for sale. With Shopsanity a check slot dealt bombs shows
//! them once Link has a bag from anywhere, so the shop never asks
//! (maintainer, 2026-11-28).

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart};
use ounce_romfs::Romfs;

use crate::flows::{self, GAME_DATA, Rewrites, events, param};
use crate::known::{Name, field, flag, flow};

/// The question whether a GameData BoolExp holds. Case 0 is yes.
const ASKS: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_QUERY_IS_GAME_DATA_BOOL_EXP,
);

/// Has the shop's check before a sale skip its bombs question.
pub fn write(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::DISPLAY_SHOP, skip)
}

/// The bombs question the check before a sale asks.
fn question(flow: &Flowchart) -> Result<Option<u16>> {
    let checks = flows::reachable(flow, flow::SELECT_ITEM_CHECK_AVAILABLE)?;
    let asks: Vec<u16> = (events(flow, ASKS).into_iter())
        .filter(|(e, p)| {
            checks.contains(e)
                && param(p, GAME_DATA) == Some(flag::GET_STONE_OF_FIRE_IS_COMPLETED_EXP.get())
        })
        .map(|(e, _)| e)
        .collect();
    ensure!(
        asks.len() <= 1,
        "the check before a sale asks for bombs {} times",
        asks.len()
    );
    Ok(asks.first().copied())
}

fn skip(flow: &mut Flowchart) -> Result<()> {
    let ask = question(flow)?.context("the check before a sale never asks for bombs")?;
    let yes = match &flow.events[ask as usize].kind {
        EventKind::Switch { cases, .. } => cases.iter().find(|c| c.0 == 0).map(|c| c.1),
        _ => None,
    };
    let yes = yes.with_context(|| format!("bombs question {ask} has no yes"))?;
    for link in flow.links_to(ask) {
        flow.link(link, Some(yes))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn the_check_before_a_sale_no_longer_asks_for_bombs() {
        let Some(romfs) = dev_dump() else { return };
        let vanilla = flows::load(&romfs, flow::DISPLAY_SHOP).unwrap().unwrap();
        let ask = question(&vanilla).unwrap().expect("vanilla asks");
        let EventKind::Switch { cases, .. } = &vanilla.events[ask as usize].kind else {
            panic!("{ask} isn't a switch");
        };
        let yes = cases.iter().find(|c| c.0 == 0).unwrap().1;
        let mut rewrites = Rewrites::default();
        write(&romfs, &mut rewrites).unwrap();
        let flow = flows::current(&romfs, &rewrites, flow::DISPLAY_SHOP).unwrap();
        assert_eq!(question(&flow).unwrap(), None);
        let checks = flows::reachable(&flow, flow::SELECT_ITEM_CHECK_AVAILABLE).unwrap();
        assert!(checks.contains(&yes), "a sale still goes on to {yes}");
    }
}

//! A shop sells bombs only once the Goron's Ruby quest is complete, when
//! the vanilla game hands Link his Bomb Bag: before it, the keeper says
//! they aren't for sale. With Shopsanity a check slot dealt bombs shows
//! them once Link has a bag from anywhere, so the shop never asks
//! (maintainer, 2026-11-28).

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart};
use ounce_romfs::Romfs;

use crate::flows::{self, GAME_DATA, IS_EXP, Rewrites, events, param};
use crate::known::{entry, flag, flow};

/// Has the shop's check before a sale skip its bombs question.
pub fn write(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::DISPLAY_SHOP, skip)
}

/// The bombs question the check before a sale asks.
fn question(flow: &Flowchart) -> Result<Option<u16>> {
    let checks = flows::reachable(flow, entry::SELECT_ITEM_CHECK_AVAILABLE)?;
    let asks: Vec<u16> = (events(flow, IS_EXP).into_iter())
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
    flow.settle(ask, EventKind::YES)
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
        let yes = vanilla.case(ask, EventKind::YES).unwrap();
        let mut rewrites = Rewrites::default();
        write(&romfs, &mut rewrites).unwrap();
        let flow = flows::current(&romfs, &rewrites, flow::DISPLAY_SHOP).unwrap();
        assert_eq!(question(&flow).unwrap(), None);
        let checks = flows::reachable(&flow, entry::SELECT_ITEM_CHECK_AVAILABLE).unwrap();
        assert!(checks.contains(&yes), "a sale still goes on to {yes}");
    }
}

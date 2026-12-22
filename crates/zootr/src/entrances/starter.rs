//! Map changes that name no starter. The vanilla one starts its arrival
//! from the actor bearing the arrival point's name, and the arrival never
//! starts where more than about seven entrance actors stand near it: black
//! until the rescue, at the vanilla doors too (live, 2026-12-22, one spawn
//! with a starter and without). With none the boot event runs by itself, as
//! after a warp song. Room doors put that many in a village, so with them on
//! no map change names one.

use anyhow::{Result, ensure};
use ounce_formats::Flowchart;
use ounce_romfs::Romfs;

use crate::flows::{self, BANC_CHANGE, Rewrites, params_mut, set, string};
use crate::known::field;
use crate::steps::BANC;

/// Empties the starter of every map change the flow reserves.
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, BANC, |flow| {
        let reserves = flows::running(flow, BANC_CHANGE);
        empty(flow, &reserves)
    })
}

/// Empties the starter of the map changes at `reserves`.
pub(super) fn empty(flow: &mut Flowchart, reserves: &[u16]) -> Result<()> {
    ensure!(!reserves.is_empty(), "{BANC} reserves no map change");
    for &e in reserves {
        let params = params_mut(&mut flow.events[e as usize].kind);
        set(params, field::EVENT_STARTER_NAME.get(), string(""))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::{param, params_of};

    #[test]
    fn with_room_doors_no_map_change_names_a_starter() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let named = |flow: &Flowchart| {
            let named = |e: &u16| {
                let params = params_of(&flow.events[*e as usize].kind).unwrap();
                param(params, field::EVENT_STARTER_NAME.get()) != Some("")
            };
            (flows::running(flow, BANC_CHANGE).iter())
                .filter(|e| named(e))
                .count()
        };
        assert!(named(&flows::timeline(&romfs, BANC).unwrap()) > 0);
        let mut rewrites = Rewrites::new();
        flows(&romfs, &mut rewrites).unwrap();
        assert_eq!(named(&flows::current(&romfs, &rewrites, BANC).unwrap()), 0);
    }
}

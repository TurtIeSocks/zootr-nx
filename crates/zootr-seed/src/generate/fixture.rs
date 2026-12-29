//! A finished seed's report, for the tests of what reads one.

use super::{Report, Spot, Written};
use crate::known::actor;

/// Seed `seed`'s report: one chest that holds another item than its own.
pub fn report(seed: u64) -> Report {
    Report {
        seed,
        events: vec![],
        way: vec![],
        playthrough: vec![],
        unprovable: vec![],
        excluded: vec![],
        unknown_excluded: vec![],
        start: Default::default(),
        entrances: vec![],
        key_rings: vec![],
        silver_pouches: vec![],
        stones: vec![],
        special: vec![],
        return_to: vec![],
        spawns: Default::default(),
        warps: Default::default(),
        dogs: Default::default(),
        goals: vec![],
        spots: vec![Spot {
            hash: 1,
            area: "Area".into(),
            holder: actor::OBJ_T_BOX_A_02.to_string(),
            vanilla: "Item_A".into(),
            item: "Item_B".into(),
            ..Default::default()
        }],
        written: Written {
            defaults: vec![],
            actors: 1,
            files: 2,
            stand_ins: vec![],
            release: Default::default(),
            custom_files: vec![],
        },
    }
}

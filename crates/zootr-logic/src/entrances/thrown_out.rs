//! Where the Gerudo throw Link out of their fortress. A guard who catches
//! him, or a thief who beats him at a carpenter's cell, throws him out while
//! he has no Hookshot to leave a cell with. Each does it in an event of her
//! own that names the valley outside the gate, so it follows the gate
//! ([`super::by_event`]).

use anyhow::Result;

use super::by_event::Stand;
use super::reveal::Arrival;
use super::{Entrances, Table};
use crate::flows::{self, GAME_DATA, Rewrites, SET_BOOL};
use crate::known::{field, flag, flow};
use crate::world::Era;

/// The guards' flow, then the thieves'. The fortress has an adult's map
/// alone.
pub(super) const THROWN: Stand = Stand {
    flows: &[flow::SAGE_OF_SPIRIT, flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER],
    era: Era::Adult,
    to: field::GERUDO_VALLEY_FROM_GERUDO_FORTRESS,
};

/// Has each throw land where `entrances` leads the gate. `arrivals` are the
/// events the reveal renames.
pub fn flows(
    rewrites: &mut Rewrites,
    table: &Table,
    entrances: &Entrances,
    arrivals: &[Arrival],
) -> Result<()> {
    if !THROWN.follow(rewrites, table, entrances, arrivals)? {
        return Ok(());
    }
    // It has Navi speak at the next arrival in the valley.
    rewrites.edit(flow::SAGE_OF_SPIRIT, |flow| {
        let thrown = flag::GERUDO_FORTRESS_RUN_FROM_FORTRESS.get();
        (flows::running_on(flow, SET_BOOL, GAME_DATA, thrown).into_iter())
            .try_for_each(|e| flows::step_over(flow, e))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::BLOCK;
    use crate::entrances::fixture::doors_in;
    use crate::flows::{BANC_CHANGE, IS_BOOL, IS_EXP};
    use crate::known::{ActorName, EntryName, map};
    use ounce_formats::EventKind;
    use ounce_formats::Flowchart;

    const GATE: &str = "gerudo-fortress>gerudo-valley";
    const VILLAGE: &str = "death-mountain-trail>kakariko-village";
    const TRAIL: &str = "kakariko-village>death-mountain-trail";
    const CRATER: &str = "death-mountain-trail>death-mountain-crater";

    /// Each throw's params, for the keys a door's block has too.
    fn thrown(flow: &Flowchart, spot: &str) -> Vec<[String; 3]> {
        (flows::events(flow, BANC_CHANGE).into_iter())
            .filter(|(_, p)| flows::param(p, field::NEXT_START_POS) == Some(spot))
            .map(|(_, p)| {
                [
                    field::NEXT_BANC,
                    field::NEXT_START_POS,
                    field::BOOT_EVENT_NAME,
                ]
                .map(|k| flows::param(p, k).unwrap_or_default().to_owned())
            })
            .collect()
    }

    /// The gate's own door once `led`: the map, spot and event it leads an
    /// adult to, then its first arrival's event and flag.
    fn gate(rewrites: &Rewrites, table: &Table, led: &Entrances, spot: &str) -> [String; 5] {
        let doors = doors_in(rewrites.romfs(), map::GERUDO_FORTRESS_ADULT, led, table);
        let door = doors.iter().find(|d| d[2] == spot).unwrap();
        [
            field::NEXT_BANC_PARAM_NAME_ADULT,
            field::NEXT_START_POS_NAME,
            field::NEXT_EVENT_NAME,
            field::INIT_EVENT_NAME,
            field::INIT_EVENT_FLAG,
        ]
        .map(|k| door[BLOCK.iter().position(|b| *b == k).unwrap()].clone())
    }

    #[test]
    fn link_is_thrown_out_where_the_gate_leads() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        for (target, asks) in [(VILLAGE, IS_EXP), (TRAIL, IS_BOOL), (CRATER, IS_EXP)] {
            let led = Entrances::led(&table, &[(GATE, target)]);
            let mut rewrites = Rewrites::new(&romfs);
            flows(&mut rewrites, &table, &led, &[]).unwrap();
            let target = table.exit(table.resolve(target).unwrap());
            let spot = target.start_of(Era::Adult);
            let [map, _, next, init, flag] = gate(&rewrites, &table, &led, spot);
            for name in THROWN.flows {
                let flow = rewrites.flow(name).unwrap();
                assert!(thrown(&flow, THROWN.to.get()).is_empty(), "{name}");
                let to = |event: &str| [map.clone(), spot.to_owned(), event.to_owned()];
                let (played, new) = answers(&flow, asks, &flag);
                let boots = |e: u16| {
                    let EventKind::Action { params, .. } = &flow.events[e as usize].kind else {
                        panic!("{name}: no map change");
                    };
                    flows::param(params, field::BOOT_EVENT_NAME).unwrap()
                };
                assert_eq!((boots(played), boots(new)), (&*next, &*init), "{name}");
                assert_eq!(thrown(&flow, spot), [to(&next), to(&init)], "{name}");
            }
        }
    }

    /// Where the one question `what` of `flow` about `flag` goes: yes, then
    /// no.
    fn answers(flow: &Flowchart, what: (&ActorName, &EntryName), flag: &str) -> (u16, u16) {
        let asked = flows::running_on(flow, what, GAME_DATA, flag);
        let [ask] = asked[..] else {
            panic!("{}: {asked:?} ask {flag}", flow.name);
        };
        assert!(!flow.links_to(ask).is_empty(), "nothing asks {flag}");
        match &flow.events[ask as usize].kind {
            EventKind::Switch { cases, .. } => {
                let to = |case| cases.iter().find(|c| c.0 == case).unwrap().1;
                (to(EventKind::YES), to(EventKind::NO))
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn only_a_throw_into_the_valley_has_navi_speak_there() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let led = Entrances::led(&table, &[(GATE, VILLAGE)]);
        let mut rewrites = Rewrites::new(&romfs);
        flows(&mut rewrites, &table, &led, &[]).unwrap();
        let flow = rewrites.flow(flow::SAGE_OF_SPIRIT).unwrap();
        let thrown = flag::GERUDO_FORTRESS_RUN_FROM_FORTRESS.get();
        let sets = flows::running_on(&flow, SET_BOOL, GAME_DATA, thrown);
        assert!(!sets.is_empty() && sets.iter().all(|&e| flow.links_to(e).is_empty()));
    }

    #[test]
    fn a_gate_that_stays_put_leaves_the_throws_as_they_are() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        flows(&mut rewrites, &table, &Entrances::default(), &[]).unwrap();
        assert!(rewrites.is_empty());
    }
}

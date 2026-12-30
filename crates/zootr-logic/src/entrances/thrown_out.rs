//! Where the Gerudo throw Link out of their fortress. A guard who catches
//! him, or a thief who beats him at a carpenter's cell, throws him out while
//! he has no Hookshot to leave a cell with. Each does it in an event of her
//! own that names the valley outside the gate, so with the gate shuffled he'd
//! land somewhere he may have no way on from. Instead he lands where the gate
//! leads, as if he'd walked out of it.

use anyhow::{Context, Result, ensure};
use ounce_formats::Flowchart;

use super::reveal::{self, Arrival};
use super::table::{field_of, map_of};
use super::{Entrances, Kind, Table};
use crate::flows::{
    self, BANC_CHANGE, GAME_DATA, IS_BOOL, IS_EXP, Model, Rewrites, SET_BOOL, params_mut, string,
};
use crate::gamedata::GameData;
use crate::known::{FlowName, Name, field, flag, flow};
use crate::world::Era;

/// The guards' flow, then the thieves'.
const FLOWS: [&FlowName; 2] = [flow::SAGE_OF_SPIRIT, flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER];

/// Where they throw him, which only the fortress's gate leads to.
const OUTSIDE: &Name = field::GERUDO_VALLEY_FROM_GERUDO_FORTRESS;

/// Where the gate leads. The fortress has an adult's map alone.
struct Landing {
    map: String,
    spot: String,
    /// The actor the arrival starts from: a boss's doorway needs its door,
    /// and anywhere else does without, as in vanilla.
    starter: String,
    event: String,
    first: Option<First>,
}

/// The event of a first arrival, and the question whether it has played.
struct First {
    event: String,
    flag: String,
    played: Model,
}

/// Has each throw land where `entrances` leads the gate. `arrivals` are the
/// events the reveal renames.
pub fn flows(
    rewrites: &mut Rewrites,
    table: &Table,
    entrances: &Entrances,
    arrivals: &[Arrival],
) -> Result<()> {
    let gate = (table.exits().iter())
        .find(|e| e.start_of(Era::Adult) == OUTSIDE.get())
        .context("no gate out of the fortress")?;
    let target = entrances.target(&gate.id);
    if target == gate.id {
        return Ok(());
    }
    let mut table = table.clone();
    reveal::retarget(&mut table, arrivals)?;
    let gd = GameData::load(rewrites.romfs())?;
    let to = landing(rewrites, &gd, &table, target)?;
    for name in FLOWS {
        rewrites.edit(name, |flow| lead(flow, &to))?;
    }
    // It has Navi speak at the next arrival in the valley.
    rewrites.edit(flow::SAGE_OF_SPIRIT, |flow| {
        let thrown = flag::GERUDO_FORTRESS_RUN_FROM_FORTRESS.get();
        (flows::running_on(flow, SET_BOOL, GAME_DATA, thrown).into_iter())
            .try_for_each(|e| flows::step_over(flow, e))
    })
}

/// Where an exit that takes `target` leads an adult.
fn landing(rewrites: &Rewrites, gd: &GameData, table: &Table, target: &str) -> Result<Landing> {
    let exit = table.index(target).context("a target not in the table")?;
    let exit = table.exit(exit);
    let block = exit.landing(Era::Adult);
    let text = |key| field_of(block, key).filter(|t| !t.is_empty());
    let spot = text(field::NEXT_START_POS_NAME).with_context(|| format!("{target} has no spot"))?;
    let first = match (text(field::INIT_EVENT_NAME), text(field::INIT_EVENT_FLAG)) {
        (Some(event), Some(flag)) => {
            let bools = Model::first(&rewrites.flow(flow::SAGE_OF_SPIRIT)?, IS_BOOL)?;
            Some(First {
                event: event.into(),
                flag: flag.into(),
                // A few of the flags are worked out from others.
                played: match gd.expr(flag)? {
                    Some(_) => bools.asking(IS_EXP),
                    None => bools,
                },
            })
        }
        _ => None,
    };
    Ok(Landing {
        map: map_of(block, Era::Adult)
            .with_context(|| format!("{target} lands no adult"))?
            .into(),
        spot: spot.into(),
        starter: match exit.kind {
            Kind::Boss(_) => spot.into(),
            _ => String::new(),
        },
        event: text(field::NEXT_EVENT_NAME)
            .with_context(|| format!("{target} boots no event"))?
            .into(),
        first,
    })
}

/// Points each throw of `flow` at `to`.
fn lead(flow: &mut Flowchart, to: &Landing) -> Result<()> {
    let throws = flows::running_on(flow, BANC_CHANGE, field::NEXT_START_POS, OUTSIDE.get());
    ensure!(!throws.is_empty(), "{} throws Link nowhere", flow.name);
    for throw in throws {
        let params = params_mut(&mut flow.events[throw as usize].kind);
        for (key, value) in [
            (field::NEXT_BANC, &to.map),
            (field::NEXT_START_POS, &to.spot),
            (field::EVENT_STARTER_NAME, &to.starter),
            (field::BOOT_EVENT_NAME, &to.event),
        ] {
            flows::set(params, key, string(value))?;
        }
        let Some(first) = &to.first else { continue };
        let into = flow.links_to(throw);
        let new = flow.copy(throw, flow.next(throw));
        let params = params_mut(&mut flow.events[new as usize].kind);
        flows::set(params, field::BOOT_EVENT_NAME, string(&first.event))?;
        let sets = [(GAME_DATA, string(&first.flag))];
        let ask = first.played.ask(flow, sets, throw, new)?;
        flow.link_all(into, Some(ask))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::BLOCK;
    use crate::entrances::fixture::doors_in;
    use crate::known::{ActorName, EntryName, map};
    use ounce_formats::EventKind;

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
            for name in FLOWS {
                let flow = rewrites.flow(name).unwrap();
                assert!(thrown(&flow, OUTSIDE.get()).is_empty(), "{name}");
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

    #[test]
    fn the_gate_can_lead_through_any_exit_that_shuffles() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let gd = GameData::load(&romfs).unwrap();
        let rewrites = Rewrites::new(&romfs);
        let failed: Vec<String> = (table.exits().iter())
            .filter(|e| e.kind != Kind::Fixed)
            .filter_map(|e| landing(&rewrites, &gd, &table, &e.id).err())
            .map(|e| format!("{e:#}"))
            .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}

//! A song at a Gossip Stone over a dealt fairy calls it up as a loose fairy
//! drawing its item (fairies spec, decision 8).
//!
//! Each such stone stands as a clone running an entry of its own, a copy of
//! the stone's song entry. Where that one would call the spirit up, the copy
//! asks the fairy's `Got`: unset, it sets the fairy's `Called` and ends, and
//! the fairy's copies stand by `Called` ([`super::display`]). Set, it runs
//! on as the plain entry, and the plain spirit rises.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, BymlDoc, EventKind, ModBuilder, Romfs};

use super::{Fairy, kept};
use crate::checks::Drop;
use crate::flows::{self, GAME_DATA, IS_BOOL, Rewrites, param, string};
use crate::known::{Name, actor, flag};
use crate::rsdb::{self, Events};
use crate::song_events::{self, clone, event_of, target};
use crate::standins::Tables;

pub const STONE: &Name = actor::OBJ_GOSSIP_STONE_A_01;

/// A stone's spirit dealt another item, and its number among every stone's
/// spirit.
pub struct Call<'a> {
    pub fairy: &'a Fairy,
    index: usize,
}

impl Call<'_> {
    /// The stone's clone, standing in its placement.
    pub fn stone(&self) -> String {
        format!("{STONE}_Rando_{:02}", self.index)
    }

    /// The `EventSetting` row a song runs at the stone's clone, and the
    /// entry it runs.
    pub fn event(&self) -> String {
        format!("Rando_FairyCall_{:02}", self.index)
    }
}

/// The stones' spirits `drops` deals another item than their Fairy.
pub fn calls<'a>(fairies: &'a [Fairy], drops: &HashMap<u64, Drop>) -> Vec<Call<'a>> {
    (fairies.iter().filter(|f| f.stone.is_some()))
        .enumerate()
        .filter(|(_, f)| !kept(drops, f))
        .map(|(index, fairy)| Call { fairy, index })
        .collect()
}

/// Each call's stone clone and its event's rows.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    events: &mut Events,
    calls: &[Call],
) -> Result<()> {
    if calls.is_empty() {
        return Ok(());
    }
    let stone = ActorPack::load(romfs, STONE)?;
    let plain = event_of(&stone)?;
    for c in calls {
        let (name, event) = (c.stone(), c.event());
        clone(builder, &stone, &plain, &name, &event, None)?;
        tables.copy(&name, STONE)?;
        events.copy(&event, &plain)?;
    }
    Ok(())
}

/// Each call's entry: the stone's song, calling its fairy up only once it
/// has given.
pub fn give(romfs: &Romfs, rewrites: &mut Rewrites, calls: &[Call]) -> Result<()> {
    if calls.is_empty() {
        return Ok(());
    }
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS))?)?;
    let (name, song) = target(&events, &event_of(&ActorPack::load(romfs, STONE)?)?)?;
    flows::edit(romfs, rewrites, &name, |flow| {
        let bools = flows::Bools::load(flow)?;
        let appear = appear(flow, &song)?;
        for c in calls {
            let copy = song_events::copy_entry(flow, &song, &c.event(), STONE, &c.stone())?;
            let at = copy[&appear];
            let called = bools.set(flow, string(&c.fairy.called()), None)?;
            let EventKind::Switch { cases, .. } = &flow.events[at as usize].kind else {
                unreachable!("appear finds a switch");
            };
            let (_, rises) = *cases.iter().find(|(case, _)| *case == 0).unwrap();
            let ask = bools.ask(flow, string(&c.fairy.got()), rises, called)?;
            let EventKind::Switch { cases, .. } = &mut flow.events[at as usize].kind else {
                unreachable!("appear finds a switch");
            };
            cases
                .iter_mut()
                .filter(|(case, _)| *case == 0)
                .for_each(|c| c.1 = ask);
        }
        Ok(())
    })
}

/// The one question of entry `song` whether the spirit may rise: its right
/// side calls it up.
fn appear(flow: &ounce_formats::Flowchart, song: &str) -> Result<u16> {
    let reached = flows::reachable(flow, song)?;
    let asks: Vec<u16> = (flows::events(flow, IS_BOOL).into_iter())
        .filter(|(i, params)| {
            reached.contains(i)
                && param(params, GAME_DATA) == Some(flag::GOSSIP_STONE_FAIRY_SPIRIT_APPEAR_OK.get())
        })
        .map(|(i, _)| i)
        .collect();
    ensure!(
        asks.len() == 1,
        "{song} asks whether the spirit may rise {} times",
        asks.len()
    );
    let EventKind::Switch { cases, .. } = &flow.events[asks[0] as usize].kind else {
        unreachable!("a Bool question is a switch");
    };
    cases
        .iter()
        .find(|(case, _)| *case == 0)
        .with_context(|| format!("{song}'s spirit never rises"))?;
    Ok(asks[0])
}

#[cfg(test)]
mod tests {
    use ounce_formats::Flowchart;

    use super::*;
    use crate::fairies::find;
    use crate::flows::SET_BOOL;
    use crate::game::dev_dump;
    use crate::known::item;

    fn hookshot_everywhere(fairies: &[Fairy]) -> HashMap<u64, Drop> {
        (fairies.iter())
            .map(|f| (f.hash, Drop::from(item::HOOKSHOT.get().to_string())))
            .collect()
    }

    /// The Bool event `at` asks or sets, and where it goes next.
    fn bool_at(flow: &Flowchart, at: u16) -> (&str, Vec<(u32, u16)>, Option<u16>) {
        match &flow.events[at as usize].kind {
            EventKind::Switch { params, cases, .. } => {
                (param(params, GAME_DATA).unwrap(), cases.clone(), None)
            }
            EventKind::Action { params, next, .. } => {
                (param(params, GAME_DATA).unwrap(), vec![], *next)
            }
            other => panic!("event {at} is {other:?}"),
        }
    }

    #[test]
    fn a_stone_over_a_dealt_fairy_calls_it_only_once_it_has_given() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        let drops = hookshot_everywhere(&fairies);
        let calls = calls(&fairies, &drops);
        assert_eq!(calls.len(), 81);
        let mut rewrites = Rewrites::new();
        give(&romfs, &mut rewrites, &calls).unwrap();
        let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
        let (name, song) = target(
            &events,
            &event_of(&ActorPack::load(&romfs, STONE).unwrap()).unwrap(),
        )
        .unwrap();
        let flow = flows::parse(&name, &rewrites[&flows::rel(&name)]).unwrap();
        // The plain song still calls the spirit up.
        let plain = appear(&flow, &song).unwrap();
        let (_, cases, _) = bool_at(&flow, plain);
        let rises = cases.iter().find(|c| c.0 == 0).unwrap().1;
        for c in &calls {
            let at = appear(&flow, &c.event()).unwrap();
            let (_, cases, _) = bool_at(&flow, at);
            let ask = cases.iter().find(|c| c.0 == 0).unwrap().1;
            let (got, cases, _) = bool_at(&flow, ask);
            assert_eq!(got, c.fairy.got());
            let (yes, no) = (cases[0].1, cases[1].1);
            // Given: the copy of the plain spirit's rise.
            assert_eq!(
                std::mem::discriminant(&flow.events[yes as usize].kind),
                std::mem::discriminant(&flow.events[rises as usize].kind)
            );
            assert_ne!(yes, rises);
            // Not yet: `Called`, and the end.
            let (called, _, next) = bool_at(&flow, no);
            assert_eq!(called, c.fairy.called());
            assert_eq!(next, None);
            let EventKind::Action { actor, action, .. } = &flow.events[no as usize].kind else {
                unreachable!()
            };
            let a = flow.actor_of(*actor);
            assert_eq!(
                (&*a.name, &*a.actions[*action as usize]),
                (SET_BOOL.0.get(), SET_BOOL.1.get())
            );
            assert!(flow.actors.iter().any(|a| a.name == c.stone()));
        }
    }
}

//! A song calling up a dealt fairy calls it up as a loose fairy drawing its
//! item (fairies spec, decision 8).
//!
//! Each Gossip Stone over a dealt fairy, and each song spot under one,
//! stands as a clone running an entry of its own, a copy of its actor's
//! song entry. Where that one would call the spirit up, the copy asks the
//! fairy's `Got`: unset, it sets the fairy's `Called` and ends, and the
//! fairy's copies stand by `Called` ([`super::display`]). Set, it runs on
//! as the plain entry, and the plain spirit rises.
//!
//! The soft soils' song can't be cloned that way: their planting flow names
//! them by actor. Where it calls a bean's spirit up, the soils' one entry
//! sets every dealt bean's `Called`, and each bean's copies also stand by
//! its own soil being planted ([`Call::stands`]).

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, BymlDoc, EventKind, Flowchart, ModBuilder, Romfs, murmur3};

use super::{Fairy, kept};
use crate::checks::Drop;
use crate::flows::{self, GAME_DATA, IS_BOOL, Rewrites, param, string};
use crate::gamedata::{GameData, Op};
use crate::known::{Name, actor, field, flag, flow};
use crate::rsdb::{self, Events};
use crate::shows::{and, by_name};
use crate::song_events::{self, clone, event_of, target};
use crate::standins::Tables;

pub const STONE: &Name = actor::OBJ_GOSSIP_STONE_A_01;

/// Where a song entry calls a spirit up: the one question asking `query`
/// (of Bool `bool`, when it's a Bool question), and the case that does.
struct Rises {
    query: (&'static Name, &'static Name),
    bool: Option<&'static Name>,
    case: u32,
}

/// A stone calls its spirit once per load.
const AT_STONE: Rises = Rises {
    query: IS_BOOL,
    bool: Some(flag::GOSSIP_STONE_FAIRY_SPIRIT_APPEAR_OK),
    case: 0,
};
/// A song spot calls its spirit on its own song.
const AT_SPOT: Rises = Rises {
    query: (
        field::GAME_SYSTEM_ACTOR,
        flow::EVENT_QUERY_IS_RECOMMENDED_MELODY,
    ),
    bool: None,
    case: 0,
};
/// A soil calls its bean's spirit while none has risen.
const AT_SOIL: Rises = Rises {
    query: IS_BOOL,
    bool: Some(flag::MAGIC_BEAN_FAIRY_SPIRIT_APPEAR),
    case: 1,
};

/// Each actor a song calls a spirit up at, and where its entry does.
static CALLERS: [(&Name, Rises); 3] = [
    (STONE, AT_STONE),
    (actor::FAIRY_SPIRIT_APPEAR_POINT_SUN_SONG, AT_SPOT),
    (actor::FAIRY_SPIRIT_APPEAR_POINT_STORM_SONG, AT_SPOT),
];

/// The soft soils whose Song of Storms calls a bean's spirit up.
const SOILS: [&Name; 2] = [actor::OBJ_SMALL_FARM_A_01, actor::OBJ_SMALL_FARM_A_02];

/// `actor`, when a song at it calls a spirit up.
pub fn caller(actor: &str) -> Option<&'static Name> {
    CALLERS.iter().map(|(a, _)| *a).find(|a| **a == *actor)
}

/// Whether `actor` is a soft soil a bean's spirit hovers over.
pub fn is_soil(actor: &str) -> bool {
    SOILS.iter().any(|s| **s == *actor)
}

/// A called spirit dealt another item, and its number among every called
/// spirit.
pub struct Call<'a> {
    pub fairy: &'a Fairy,
    index: usize,
}

impl Call<'_> {
    /// Its caller's clone, standing in its placement: none for a bean's.
    pub fn caller(&self) -> Option<String> {
        let c = self.fairy.caller?;
        Some(format!("{}_Rando_{:02}", c.actor, self.index))
    }

    /// The `EventSetting` row a song runs at the caller's clone, and the
    /// entry it runs.
    pub fn event(&self) -> String {
        format!("Rando_FairyCall_{:02}", self.index)
    }

    /// What its copies stand by besides not being got: `Called`, and for a
    /// bean's its soil planted. `plant` is whether every soil reads as
    /// planted once Link has a bean ([`crate::beans::plant`]).
    pub fn stands(&self, gd: &GameData, plant: bool) -> Result<Vec<Op>> {
        let called = by_name(&self.fairy.called(), Op::Bool);
        let Some(soil) = self.fairy.soil else {
            return Ok(called);
        };
        let planted = match plant {
            true => crate::beans::got_a_bean(),
            false => {
                let of = murmur3(flag::IS_PLANTED_MAGIC_BEAN_SMALL_FARM.get().as_bytes());
                let member = murmur3(soil.to_string().as_bytes());
                (gd.members(of)?.into_iter())
                    .find(|&(m, _)| m == member)
                    .with_context(|| format!("soil {soil} has no planted Bool"))?
                    .1
            }
        };
        Ok(and(called, vec![Op::Bool(planted)]))
    }
}

/// The called spirits `drops` deals another item than their Fairy.
pub fn calls<'a>(fairies: &'a [Fairy], drops: &HashMap<u64, Drop>) -> Vec<Call<'a>> {
    (fairies.iter().filter(|f| f.is_called()))
        .enumerate()
        .filter(|(_, f)| !kept(drops, f))
        .map(|(index, fairy)| Call { fairy, index })
        .collect()
}

/// The calls whose caller is `actor`.
fn at<'a, 'b>(calls: &'b [Call<'a>], actor: &'b Name) -> impl Iterator<Item = &'b Call<'a>> {
    (calls.iter()).filter(move |c| c.fairy.caller.is_some_and(|k| k.actor == actor))
}

/// Each call's caller clone and its event's rows.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    events: &mut Events,
    calls: &[Call],
) -> Result<()> {
    for (actor, _) in &CALLERS {
        if at(calls, actor).next().is_none() {
            continue;
        }
        let pack = ActorPack::load(romfs, actor)?;
        let plain = event_of(&pack)?;
        for c in at(calls, actor) {
            let (name, event) = (c.caller().context("a call without its caller")?, c.event());
            clone(builder, &pack, &plain, &name, &event, None)?;
            tables.copy(&name, actor)?;
            events.copy(&event, &plain)?;
        }
    }
    Ok(())
}

/// Each call's entry: its caller's song, calling its fairy up only once it
/// has given. A bean's: the soils' song setting its `Called` as it would
/// call a spirit up.
pub fn give(romfs: &Romfs, rewrites: &mut Rewrites, calls: &[Call]) -> Result<()> {
    if calls.is_empty() {
        return Ok(());
    }
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS))?)?;
    for (actor, rises) in &CALLERS {
        if at(calls, actor).next().is_none() {
            continue;
        }
        let (name, song) = target(&events, &event_of(&ActorPack::load(romfs, actor)?)?)?;
        flows::edit(romfs, rewrites, &name, |flow| {
            let bools = flows::Bools::load(flow)?;
            let appear = appear(flow, &song, rises)?;
            for c in at(calls, actor) {
                let to = c.caller().context("a call without its caller")?;
                let copy = song_events::copy_entry(flow, &song, &c.event(), actor, &to)?;
                let at = copy[&appear];
                let called = bools.set(flow, string(&c.fairy.called()), None)?;
                let ask = bools.ask(
                    flow,
                    string(&c.fairy.got()),
                    rising(flow, at, rises),
                    called,
                )?;
                set_rising(flow, at, rises, ask);
            }
            Ok(())
        })?;
    }
    beans(romfs, rewrites, &events, calls)
}

/// The soils' song sets each dealt bean's `Called` where it would call a
/// spirit up, then goes on.
fn beans(romfs: &Romfs, rewrites: &mut Rewrites, events: &BymlDoc, calls: &[Call]) -> Result<()> {
    let beans: Vec<_> = calls.iter().filter(|c| c.fairy.soil.is_some()).collect();
    if beans.is_empty() {
        return Ok(());
    }
    let mut songs = Vec::new();
    for soil in SOILS {
        songs.push(song_events::runs(
            events,
            &event_of(&ActorPack::load(romfs, soil)?)?,
        )?);
    }
    let name = songs[0].0.clone();
    ensure!(
        songs.iter().all(|(n, _)| *n == name),
        "the soils' songs run in more than one flow"
    );
    flows::edit(romfs, rewrites, &name, |flow| {
        let bools = flows::Bools::load(flow)?;
        let mut at: Vec<u16> = Vec::new();
        for (_, song) in &songs {
            let song = song.as_deref().unwrap_or(&flow.entry_points[0].name);
            let a = appear(flow, song, &AT_SOIL)?;
            if !at.contains(&a) {
                at.push(a);
            }
        }
        for a in at {
            let mut next = rising(flow, a, &AT_SOIL);
            for c in beans.iter().rev() {
                next = bools.set(flow, string(&c.fairy.called()), Some(next))?;
            }
            set_rising(flow, a, &AT_SOIL, next);
        }
        Ok(())
    })
}

/// Where switch `at`'s rising case goes.
fn rising(flow: &Flowchart, at: u16, rises: &Rises) -> u16 {
    let EventKind::Switch { cases, .. } = &flow.events[at as usize].kind else {
        unreachable!("appear finds a switch");
    };
    cases
        .iter()
        .find(|(case, _)| *case == rises.case)
        .unwrap()
        .1
}

/// Send switch `at`'s rising case to `to`.
fn set_rising(flow: &mut Flowchart, at: u16, rises: &Rises, to: u16) {
    let EventKind::Switch { cases, .. } = &mut flow.events[at as usize].kind else {
        unreachable!("appear finds a switch");
    };
    (cases.iter_mut())
        .filter(|(case, _)| *case == rises.case)
        .for_each(|c| c.1 = to);
}

/// The one question of entry `song` whether the spirit may rise.
fn appear(flow: &Flowchart, song: &str, rises: &Rises) -> Result<u16> {
    let reached = flows::reachable(flow, song)?;
    let asks: Vec<u16> = (flows::events(flow, rises.query).into_iter())
        .filter(|(i, params)| {
            reached.contains(i)
                && rises
                    .bool
                    .is_none_or(|b| param(params, GAME_DATA) == Some(b.get()))
        })
        .map(|(i, _)| i)
        .collect();
    ensure!(
        asks.len() == 1,
        "{song} asks whether the spirit may rise {} times",
        asks.len()
    );
    let EventKind::Switch { cases, .. } = &flow.events[asks[0] as usize].kind else {
        unreachable!("a question is a switch");
    };
    cases
        .iter()
        .find(|(case, _)| *case == rises.case)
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
    fn bool_at(flow: &Flowchart, at: u16) -> (Option<&str>, Vec<(u32, u16)>, Option<u16>) {
        match &flow.events[at as usize].kind {
            EventKind::Switch { params, cases, .. } => {
                (param(params, GAME_DATA), cases.clone(), None)
            }
            EventKind::Action { params, next, .. } => (param(params, GAME_DATA), vec![], *next),
            other => panic!("event {at} is {other:?}"),
        }
    }

    /// Whether `at` sets a Bool.
    fn sets(flow: &Flowchart, at: u16) -> bool {
        let EventKind::Action { actor, action, .. } = &flow.events[at as usize].kind else {
            return false;
        };
        let a = flow.actor_of(*actor);
        (&*a.name, &*a.actions[*action as usize]) == (SET_BOOL.0.get(), SET_BOOL.1.get())
    }

    fn given(romfs: &Romfs) -> (Vec<Fairy>, HashMap<u64, Drop>) {
        let fairies = find(romfs).unwrap();
        let drops = hookshot_everywhere(&fairies);
        (fairies, drops)
    }

    /// The flow `actor`'s song runs in once `calls` are given, and its entry.
    fn song_of(romfs: &Romfs, rewrites: &Rewrites, actor: &Name) -> (Flowchart, String) {
        let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
        let pack = ActorPack::load(romfs, actor).unwrap();
        let (name, song) = song_events::runs(&events, &event_of(&pack).unwrap()).unwrap();
        let flow = flows::parse(&name, &rewrites[&flows::rel(&name)]).unwrap();
        let song = song.unwrap_or_else(|| flow.entry_points[0].name.to_string());
        (flow, song)
    }

    #[test]
    fn a_stone_or_a_spot_calls_its_dealt_fairy_only_once_it_has_given() {
        let Some(romfs) = dev_dump() else { return };
        let (fairies, drops) = given(&romfs);
        let calls = calls(&fairies, &drops);
        let mut rewrites = Rewrites::new();
        give(&romfs, &mut rewrites, &calls).unwrap();
        let mut seen = Vec::new();
        for (actor, rises) in &CALLERS {
            let (flow, song) = song_of(&romfs, &rewrites, actor);
            // The plain song still calls the spirit up.
            let plain = rising(&flow, appear(&flow, &song, rises).unwrap(), rises);
            for c in at(&calls, actor) {
                let ask = rising(&flow, appear(&flow, &c.event(), rises).unwrap(), rises);
                let (got, cases, _) = bool_at(&flow, ask);
                assert_eq!(got, Some(&*c.fairy.got()));
                let (yes, no) = (cases[0].1, cases[1].1);
                // Given: the copy of the plain spirit's rise.
                assert_eq!(
                    std::mem::discriminant(&flow.events[yes as usize].kind),
                    std::mem::discriminant(&flow.events[plain as usize].kind)
                );
                assert_ne!(yes, plain);
                // Not yet: `Called`, and the end.
                let (called, _, next) = bool_at(&flow, no);
                assert_eq!(called, Some(&*c.fairy.called()));
                assert_eq!(next, None);
                assert!(sets(&flow, no));
                assert!(
                    flow.actors
                        .iter()
                        .any(|a| Some(&*a.name) == c.caller().as_deref())
                );
            }
            seen.push(at(&calls, actor).count());
        }
        // The step 0 counts: 81 stones, 8 Sun's Song spots, 4 Storms ones.
        assert_eq!(seen, [81, 8, 4]);
    }

    /// Storms at a planted soil sets every dealt bean's `Called`, then rises
    /// as it would.
    #[test]
    fn a_soils_storms_calls_every_dealt_bean() {
        let Some(romfs) = dev_dump() else { return };
        let (fairies, drops) = given(&romfs);
        let calls = calls(&fairies, &drops);
        let beans: Vec<_> = calls.iter().filter(|c| c.fairy.soil.is_some()).collect();
        assert_eq!(beans.len(), 20);
        assert!(beans.iter().all(|c| c.caller().is_none()));
        let mut rewrites = Rewrites::new();
        give(&romfs, &mut rewrites, &calls).unwrap();
        for soil in SOILS {
            let (flow, song) = song_of(&romfs, &rewrites, soil);
            let mut at = rising(&flow, appear(&flow, &song, &AT_SOIL).unwrap(), &AT_SOIL);
            for c in &beans {
                let (called, _, next) = bool_at(&flow, at);
                assert!(sets(&flow, at));
                assert_eq!(called, Some(&*c.fairy.called()));
                at = next.unwrap();
            }
            assert!(!sets(&flow, at));
        }
    }

    /// Off the fairies, no song changes.
    #[test]
    fn no_call_edits_nothing() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        give(&romfs, &mut rewrites, &[]).unwrap();
        assert!(rewrites.is_empty());
    }
}

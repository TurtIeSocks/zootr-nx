//! Each cow's milk, once Epona's Song is right: if its Bool is set, the milk
//! as before. Else set it and grant the seed's item.
//!
//! A cow's song event first takes the ocarina out, then asks whether the
//! melody played was the right one. The gate goes on that answer's right
//! side, inside the two sub-entries every cow's song calls
//! (`flag::COW_GIVE_MILK`, and its Gerudo variant for the Gerudo cows). Each
//! cow's call passes its Bool and item as arguments. The grant is inline,
//! as the plain cows' and Link's house's events never bind
//! `GetPouchContent`. The gate sets the cow's held Bool with its own, which
//! keeps its gold copy standing until the next load (`look`).

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, BymlDoc, EventKind, Flowchart, Params, Romfs, Value};

use super::{Cow, FLOW, PLAIN, event_of, item, look};
use crate::checks::Drop;
use crate::flows::{self, ACTOR, Rewrites, set, string};
use crate::gifts::levels::Level;
use crate::grant;
use crate::known::{Name, field, flag, flow};
use crate::rsdb;
use crate::standins::row;

/// Whether the melody just played was the one the event asked for. Case 0
/// is the right one.
pub(super) const MELODY: (&Name, &Name) = (
    field::GAME_SYSTEM_ACTOR,
    flow::EVENT_QUERY_IS_RECOMMENDED_MELODY,
);
/// The arguments a cow's call passes the gate.
pub(super) const ARG_FLAG: &str = "ZootrCowFlag";
pub(super) const ARG_HELD: &str = "ZootrCowHeld";
pub(crate) const ARG_ITEM: &str = "ZootrCowItem";
/// The sub-entries every cow's song calls, which ask the melody.
pub(super) const MILK: [&Name; 2] = [flag::COW_GIVE_MILK, flow::COW_GIVE_MILK_GERUDO];
/// The milk sub-entries' argument naming the cow by actor name.
const COW: &str = "Cow";
const FLOW_FILE: &Name = field::FLOWCHART_FILE_NAME;
const ENTRY: &Name = field::ENTRY_POINT_NAME;

/// The flow and the entry an `EventSetting` row runs.
pub(super) fn target(events: &BymlDoc, id: &str) -> Result<(String, String)> {
    let row = row(events, id)?;
    let text = |key: &str| {
        row.get(key)
            .and_then(|v| v.as_string().ok())
            .map(|s| s.to_string())
            .with_context(|| format!("{id} has no {key}"))
    };
    let flow = crate::rsdb::flow_name(&text(FLOW_FILE)?).to_owned();
    Ok((flow, text(ENTRY)?))
}

/// One song entry of a cow's, and what its milk call passes the gate.
struct Call<'a> {
    entry: String,
    /// For a copy: the entry its own is copied from, and the actor that one
    /// names, and the copy's actor name, which it names in its place.
    copy: Option<CopyOf>,
    flag: String,
    held: String,
    item: &'a str,
}

struct CopyOf {
    from: String,
    actor: String,
    to: String,
}

/// Gate the milk on every cow's Bool, granting its item from `drops`. Ammo,
/// and a line's item with progressive items on, give the step Link needs.
pub fn give(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    cows: &[Cow],
    drops: &HashMap<u64, Drop>,
    level: Level,
) -> Result<()> {
    if cows.is_empty() {
        return Ok(());
    }
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS))?)?;
    let (plain_flow, milk) = target(&events, &event_of(&ActorPack::load(romfs, PLAIN)?)?)?;
    let mut by_flow: BTreeMap<String, Vec<Call>> = BTreeMap::new();
    for cow in cows {
        let call = |entry: String, copy| Call {
            entry,
            copy,
            flag: cow.flag(),
            held: look::held(cow),
            item: item(drops, cow),
        };
        // Its gold copy's entry first, copied from its own before its own
        // passes the gate anything.
        let (flow, gold, own) = match cow.plain() {
            true => {
                let copy = |to| CopyOf {
                    from: milk.clone(),
                    actor: PLAIN.to_string(),
                    to,
                };
                let own = call(cow.event.clone(), Some(copy(cow.clone_name())));
                (plain_flow.clone(), copy(cow.gold_look()?), own)
            }
            false => {
                let (flow, entry) = target(&events, &cow.event)?;
                let gold = CopyOf {
                    from: entry.clone(),
                    actor: cow.actor().to_owned(),
                    to: cow.gold_look()?,
                };
                (flow, gold, call(entry, None))
            }
        };
        let calls = by_flow.entry(flow).or_default();
        calls.push(call(cow.gold_event(), Some(gold)));
        calls.push(own);
    }
    let (template, pouch) = grant::Models::load(romfs)?;
    let inline = grant::Models::of(&template, &pouch);
    let own = by_flow.remove(&**FLOW).unwrap_or_default();
    flows::edit(romfs, rewrites, FLOW, |flow| {
        gate(flow, &inline)?;
        own.iter().try_for_each(|c| pass(flow, c, level))
    })?;
    for (name, calls) in by_flow {
        flows::edit(romfs, rewrites, &name, |flow| {
            calls.iter().try_for_each(|c| pass(flow, c, level))
        })?;
    }
    Ok(())
}

/// After each right melody, ask the Bool the caller passed: set, the milk
/// as before. Else set it, then grant the item the caller passed.
fn gate(flow: &mut Flowchart, inline: &grant::Models) -> Result<()> {
    let bools = flows::Bools::load(flow)?;
    let asks = melodies(flow);
    ensure!(!asks.is_empty(), "{FLOW} never asks the melody");
    for at in asks {
        let EventKind::Switch { cases, .. } = &flow.events[at as usize].kind else {
            unreachable!("melodies finds switches");
        };
        let right = cases.iter().find(|&&(case, _)| case == 0);
        let (_, right) = *right.with_context(|| format!("{FLOW} event {at} has no right side"))?;
        let grant = inline.push(flow, Value::Argument(ARG_ITEM.into()), None)?;
        let held = bools.set(flow, Value::Argument(ARG_HELD.into()), grant)?;
        let head = bools.once(flow, Value::Argument(ARG_FLAG.into()), right, held)?;
        let EventKind::Switch { cases, .. } = &mut flow.events[at as usize].kind else {
            unreachable!("melodies finds switches");
        };
        cases
            .iter_mut()
            .filter(|(case, _)| *case == 0)
            .for_each(|c| c.1 = head);
    }
    Ok(())
}

/// The events of `flow` asking whether the melody was right.
pub(super) fn melodies(flow: &Flowchart) -> Vec<u16> {
    (0u16..)
        .zip(&flow.events)
        .filter(|(_, e)| match &e.kind {
            EventKind::Switch { actor, query, .. } => {
                let a = flow.actor_of(*actor);
                a.name == MELODY.0 && a.queries[*query as usize] == MELODY.1
            }
            _ => false,
        })
        .map(|(i, _)| i)
        .collect()
}

/// Make `c`'s entry pass its Bools and item to every milk call it makes.
/// A copy's entry is first copied from the one it's copied from, its own
/// actor named in place of that one's. A call passing ammo or a line's item
/// asks the pouch first and passes the step Link needs.
fn pass(flow: &mut Flowchart, c: &Call, level: Level) -> Result<()> {
    let calls: Vec<u16> = match &c.copy {
        Some(CopyOf { from, actor, to }) => {
            let copy = flows::copy_entry(flow, from, &c.entry)?;
            let named =
                (flow.actors.iter()).find(|a| a.name == *actor && a.secondary_name.is_empty());
            let mut named = named
                .with_context(|| format!("{} has no {actor}", flow.name))?
                .clone();
            (named.name, named.actions, named.queries) = (to.clone(), vec![], vec![]);
            flow.actors.push(named);
            let calls: Vec<u16> = copy.values().copied().filter(|&e| milk(flow, e)).collect();
            for &at in &calls {
                rename(params(flow, at), to)?;
            }
            calls
        }
        None => {
            let all = flows::reachable(flow, &c.entry)?;
            all.into_iter().filter(|&e| milk(flow, e)).collect()
        }
    };
    ensure!(!calls.is_empty(), "{} never calls the milk", c.entry);
    for at in calls {
        let params = params(flow, at);
        params.push((ARG_FLAG.into(), string(&c.flag)));
        params.push((ARG_HELD.into(), string(&c.held)));
        params.push((ARG_ITEM.into(), string(c.item)));
        level.chain(flow, c.item, at)?;
    }
    Ok(())
}

/// Whether event `e` calls one of the milk sub-entries that ask the melody.
fn milk(flow: &Flowchart, e: u16) -> bool {
    matches!(&flow.events[e as usize].kind,
        EventKind::SubFlow { flowchart, entry_point, .. }
            if (flowchart.is_empty() || flowchart == FLOW) && MILK.iter().any(|m| entry_point == m))
}

fn params(flow: &mut Flowchart, at: u16) -> &mut Params {
    flows::params_mut(&mut flow.events[at as usize].kind)
}

/// Name `copy` where a call names the cow it's copied from: its `Cow` and
/// `Actor`.
fn rename(params: &mut Params, copy: &str) -> Result<()> {
    set(params, COW, string(copy))?;
    set(
        params,
        ACTOR,
        Value::ActorId {
            name: copy.into(),
            secondary: String::new(),
        },
    )
}

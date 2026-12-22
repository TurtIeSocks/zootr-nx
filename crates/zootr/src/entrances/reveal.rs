//! A Bool per target, set as Link arrives at it, so the tracker can show
//! which exit leads where once he's been through it. Every target is taken
//! by one exit, so a set Bool names that exit.
//!
//! A door names the event its arrival plays: `NextEventName`, and
//! `InitEventName` the first time. Most are the target's own, so the Bool
//! goes at the start of that event. A generic arrival several exits share
//! gets a copy per target instead, which sets the Bool and runs on as the
//! shared one does. Renaming a target's own event would lose its played
//! flag, which the game sets by event name.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_formats::{EntryPoint, EventKind, Flowchart};
use ounce_romfs::Romfs;

use super::{BLOCK, Kind, Role, Table};
use crate::flows::{self, GAME_DATA, Rewrites, SET_BOOL};
use crate::known::{Name, field};
use crate::rsdb::{Events, Runs};
use crate::world::Era;

/// The block fields naming an arrival event.
const ARRIVALS: [&Name; 2] = [field::NEXT_EVENT_NAME, field::INIT_EVENT_NAME];

/// The Bool set once Link has come into dungeon `i` by its front door.
pub fn flag(i: usize) -> String {
    format!("Rando_Door_{i:02}")
}

/// The Bool set once Link arrives at target `i` of the table: a dungeon's
/// front door keeps its dungeon's, a made door (a boss's, a room's, a grotto's) its
/// arrival point's, any other its own past them.
pub fn flag_of(table: &Table, i: usize) -> String {
    let made = |i: usize| {
        matches!(
            table.exit(i).kind,
            Kind::Boss(_) | Kind::Interior(_) | Kind::Grotto(_)
        )
    };
    match table.exit(i).kind {
        Kind::Dungeon(Role::Into(d)) => flag(d),
        _ if made(i) => format!("{}_Seen", table.exit(i).start()),
        // Numbered as before the made doors joined the table.
        _ => format!("Rando_Door_{}", 100 + (0..i).filter(|&n| !made(n)).count()),
    }
}

/// The Bools `targets` set.
pub fn flags(table: &Table, targets: &[usize]) -> Vec<String> {
    targets.iter().map(|&t| flag_of(table, t)).collect()
}

/// An arrival event that sets a target's Bool.
#[derive(Debug, PartialEq)]
pub struct Arrival {
    /// The target, by its index in the table.
    pub target: usize,
    pub flag: String,
    pub event: String,
    /// The per-target copy a shared event gets, which its door names
    /// instead.
    pub copy: Option<String>,
}

/// Each arrival event of `targets`, once per target. An event any other
/// exit of the table names too is shared, and so is one a target borrows
/// for an era its maps lack: its counterpart keeps its own.
pub fn plan(table: &Table, targets: &[usize]) -> Result<Vec<Arrival>> {
    // Each arrival event either era lands with (its landing, or its own
    // block), and whether it's a next event (rather than only a first-time
    // one).
    let named_in = |i: usize, own: bool| -> BTreeMap<String, bool> {
        let mut out = BTreeMap::new();
        for era in Era::BOTH {
            let e = table.exit(i);
            let block = if own { e.block(era) } else { e.landing(era) };
            for (k, v) in BLOCK.iter().zip(block) {
                let Some(name) = v.as_ref().and_then(|v| v.as_string().ok()) else {
                    continue;
                };
                if ARRIVALS.contains(k) {
                    *out.entry(name.to_string()).or_default() |= *k == field::NEXT_EVENT_NAME;
                }
            }
        }
        out
    };
    let named = |i: usize| named_in(i, false);
    let own = |i: usize| -> BTreeSet<String> { named_in(i, true).into_keys().collect() };
    let mut users: BTreeMap<String, usize> = BTreeMap::new();
    for i in 0..table.exits().len() {
        for e in own(i) {
            *users.entry(e).or_default() += 1;
        }
    }
    // Only the next event is renamed for a copy: renaming a first-time
    // event would play its scene once per door. A shared one is left be,
    // and the next event reveals.
    Ok((targets.iter())
        .flat_map(|&target| {
            let flag = flag_of(table, target);
            let mine = own(target);
            let shared = |e: &String| users[e] > 1 || !mine.contains(e);
            // A copy per shared event: a target lands both ages with one
            // at most but for a borrowed landing beside a shared own one.
            let mut copies = 0;
            (named(target).into_iter())
                .filter(|(e, next)| *next || !shared(e))
                .map(|(event, _)| Arrival {
                    target,
                    copy: shared(&event).then(|| {
                        copies += 1;
                        match copies {
                            1 => format!("{flag}_Arrive"),
                            n => format!("{flag}_Arrive_{n}"),
                        }
                    }),
                    flag: flag.clone(),
                    event,
                })
                .collect::<Vec<_>>()
        })
        .collect())
}

/// Where an event row's `entry` starts in `flow`: the entry point it
/// names, or the first.
pub(super) fn entry_at(flow: &Flowchart, entry: &Option<String>) -> Option<usize> {
    match entry {
        Some(name) => flow.entry_points.iter().position(|e| e.name == *name),
        None => (!flow.entry_points.is_empty()).then_some(0),
    }
}

/// Points each target's door at its copy of a shared arrival, in the
/// writer's copy of the table.
pub fn retarget(table: &mut Table, plan: &[Arrival]) -> Result<()> {
    let at = BLOCK.iter().position(|k| *k == field::NEXT_EVENT_NAME);
    let at = at.context("no next event in a door's block")?;
    for a in plan {
        let Some(copy) = &a.copy else { continue };
        for block in table.lands_mut(a.target) {
            let slot = &mut block[at];
            if slot
                .as_ref()
                .and_then(|v| v.as_string().ok())
                .map(|s| s.as_str())
                == Some(a.event.as_str())
            {
                *slot = Some(ounce_formats::Byml::String(copy.as_str().into()));
            }
        }
    }
    Ok(())
}

/// The event table rows each copy needs.
pub fn events(plan: &[Arrival], events: &mut Events) -> Result<()> {
    for a in plan {
        if let Some(copy) = &a.copy {
            events.copy(copy, &a.event)?;
        }
    }
    Ok(())
}

/// The flow edits: each arrival sets its target's Bool first.
pub fn flows(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    runs: &BTreeMap<String, Runs>,
    plan: &[Arrival],
) -> Result<()> {
    let model = {
        let warp = flows::current(romfs, rewrites, crate::blue_warps::FLOW)?;
        let sets = flows::running(&warp, SET_BOOL);
        let at = *sets.first().context("the warp flow sets no Bool")?;
        flows::model(&warp, SET_BOOL, at)?
    };
    for a in plan {
        let (flow, entry) =
            (runs.get(&a.event)).with_context(|| format!("no event row for {}", a.event))?;
        flows::edit(romfs, rewrites, flow, |flow| {
            let at = entry_at(flow, entry)
                .with_context(|| format!("{} has no entry for {}", flow.name, a.event))?;
            let (actor, action) = flow.action(&model.actor, model.name);
            let mut params = model.params.clone();
            flows::set(&mut params, GAME_DATA, flows::string(&a.flag))?;
            let old = flow.entry_points[at].clone();
            let set = flow.push(EventKind::Action {
                next: old.main,
                actor,
                action,
                params,
            });
            match &a.copy {
                Some(copy) => flow.entry_points.push(EntryPoint {
                    name: copy.clone(),
                    main: Some(set),
                    vars: old.vars,
                }),
                None => flow.entry_points[at].main = Some(set),
            }
            Ok(())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Entrances, Shuffle, door_of_actor, rewrite};
    use super::*;
    use crate::checks::str_field;
    use crate::checks::{actors, bancs};
    use crate::game::dev_dump;
    use crate::settings::DungeonEntrances;
    use crate::world::node_of;

    /// Dungeon doors with Ganon's Castle, the overworld and the boss doors.
    fn arrivals(romfs: &Romfs) -> (Table, Vec<usize>, Vec<Arrival>) {
        let table = Table::read(romfs).unwrap();
        let shuffle = Shuffle {
            dungeons: DungeonEntrances::OnGanon,
            overworld: true,
            bosses: true,
            ..Shuffle::default()
        };
        let targets = shuffle.listed(&table).unwrap();
        let plan = plan(&table, &targets).unwrap();
        (table, targets, plan)
    }

    #[test]
    fn a_shared_arrival_gets_a_copy_per_target_and_the_rest_take_the_bool_in_place() {
        let Some(romfs) = dev_dump() else { return };
        let (table, targets, plan) = arrivals(&romfs);
        let planned: BTreeSet<usize> = plan.iter().map(|a| a.target).collect();
        assert!(planned.iter().all(|t| targets.contains(t)));
        // Each event, by every exit of the table naming it.
        let mut names: BTreeMap<&str, usize> = BTreeMap::new();
        for e in table.exits() {
            let events: BTreeSet<&str> = e.events().into_iter().collect();
            for event in events.into_iter().filter(|e| *e != "-") {
                *names.entry(event).or_default() += 1;
            }
        }
        for a in &plan {
            // Child copies only: an adult copy's own event isn't counted.
            if let Some(&n) = names.get(a.event.as_str()) {
                assert!(n == 1 || a.copy.is_some(), "{a:?} is shared, so copied");
            }
            assert_eq!(a.flag, flag_of(&table, a.target));
        }
        assert!(plan.iter().any(|a| a.copy.is_some()));
        assert!(plan.iter().any(|a| a.copy.is_none()));
        let overworld = |a: &&Arrival| table.exit(a.target).kind == Kind::Overworld;
        assert!(
            plan.iter()
                .filter(overworld)
                .all(|a| a.flag.starts_with("Rando_Door_1"))
        );
        let flags: BTreeSet<_> = flags(&table, &targets).into_iter().collect();
        assert_eq!(flags.len(), targets.len(), "a Bool per target");
    }

    #[test]
    fn every_arrival_sets_its_targets_bool_first() {
        let Some(romfs) = dev_dump() else { return };
        let (_, _, plan) = arrivals(&romfs);
        let runs = crate::rsdb::events(&romfs).unwrap();
        let mut rewrites = Rewrites::new();
        flows(&romfs, &mut rewrites, &runs, &plan).unwrap();
        for a in &plan {
            let (name, entry) = &runs[&a.event];
            let flow = flows::current(&romfs, &rewrites, name).unwrap();
            let entry = match (&a.copy, entry) {
                (Some(copy), _) => flow.entry_points.iter().find(|e| e.name == *copy),
                (None, Some(entry)) => flow.entry_points.iter().find(|e| e.name == *entry),
                (None, None) => flow.entry_points.first(),
            };
            let first = entry.and_then(|e| e.main).unwrap();
            let EventKind::Action {
                actor,
                action,
                params,
                ..
            } = &flow.events[first as usize].kind
            else {
                panic!("{a:?} starts with a switch")
            };
            assert_eq!(
                flow.actor_of(*actor).actions[*action as usize],
                **SET_BOOL.1
            );
            assert_eq!(flows::param(params, GAME_DATA), Some(a.flag.as_str()));
        }
    }

    #[test]
    fn a_borrowed_landing_gets_a_copy_and_its_counterpart_keeps_its_own() {
        let Some(romfs) = dev_dump() else { return };
        let (table, targets, plan) = arrivals(&romfs);
        let of = |t: usize| plan.iter().filter(move |a| a.target == t);
        let mut checked = 0;
        for &t in &targets {
            let e = table.exit(t);
            let Some(by) = e.lent(Era::Child) else {
                continue;
            };
            let by = table.index(by).unwrap();
            let [event, _] = table.exit(by).events();
            assert!(
                of(t).any(|a| a.event == event && a.copy.is_some()),
                "{}",
                e.id
            );
            // Its counterpart's own event, named by no other door, stays.
            if (table.exits().iter())
                .filter(|o| o.events()[0] == event)
                .count()
                == 1
            {
                assert!(
                    of(by).all(|a| a.event != event || a.copy.is_none()),
                    "{event}"
                );
                checked += 1;
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn an_unmoved_door_names_its_targets_copy_too() {
        let Some(romfs) = dev_dump() else { return };
        let (mut table, targets, plan) = arrivals(&romfs);
        let vanilla = table.clone();
        retarget(&mut table, &plan).unwrap();
        let mut named: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
        for (file, doc) in bancs(&romfs).unwrap() {
            let mut root = std::sync::Arc::unwrap_or_clone(doc.unwrap()).root;
            super::super::boss::place(&file, &mut root).unwrap();
            rewrite(&file, &mut root, &Entrances::default(), &table).unwrap();
            let node = node_of(&file).0;
            for a in actors(&root).unwrap() {
                let Some(d) = door_of_actor(a) else { continue };
                let exit = vanilla.find_door(&node, a, d);
                if let Some(i) = exit.filter(|i| targets.contains(i)) {
                    let next = str_field(d, field::NEXT_EVENT_NAME).unwrap_or("-");
                    named.entry(i).or_default().insert(next.to_owned());
                }
            }
        }
        // Each name a copied target's doors show sets its Bool: its copy,
        // or the other era's own event, set in place. A landing borrowed
        // for an era the target has no door for shows on no unmoved door.
        let borrowed = |a: &&Arrival| {
            let t = vanilla.exit(a.target);
            !(Era::BOTH.iter()).any(|&era| {
                (t.block(era).iter().flatten()).any(|v| v.as_string().is_ok_and(|s| **s == a.event))
            })
        };
        for a in plan.iter().filter(|a| a.copy.is_some() && !borrowed(a)) {
            let sets = |name: &String| {
                (plan.iter().filter(|b| b.target == a.target)).any(|b| {
                    b.copy.as_ref() == Some(name) || (b.copy.is_none() && b.event == *name)
                })
            };
            assert!(named[&a.target].contains(a.copy.as_ref().unwrap()), "{a:?}");
            assert!(
                named[&a.target].iter().all(sets),
                "{a:?}: {:?}",
                named[&a.target]
            );
        }
    }
}

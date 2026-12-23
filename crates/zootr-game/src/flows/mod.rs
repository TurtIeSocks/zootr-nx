//! Event flows: loading them, and editing one so every setting's edits land
//! in one file.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Actor, EventKind, Flowchart, Link, Value};
use ounce_romfs::{Romfs, files_with_suffix};

use crate::known::{ActorName, EntryName, actor, entry, field};

mod copy;
mod find;
mod held;
mod model;
mod render;

pub use copy::*;
pub use find::*;
pub use held::*;
pub use model::*;
pub use render::*;

const DIR: &str = "Event/EventFlow";

const SUFFIX: &str = ".bfevfl.zs";

/// Every flowchart name, as the game spells it.
pub fn names(romfs: &Romfs) -> Result<Vec<String>> {
    files_with_suffix(&romfs.root().join(DIR), SUFFIX)?
        .iter()
        .map(|p| {
            Ok(romfs
                .rel(p)?
                .trim_start_matches(DIR)
                .trim_start_matches('/')
                .trim_end_matches(SUFFIX)
                .to_owned())
        })
        .collect()
}

/// Rewritten flowcharts by romfs path, so edits from different settings land
/// in one file.
pub type Rewrites = BTreeMap<String, Vec<u8>>;

/// A flowchart's romfs path.
pub fn rel(name: &str) -> String {
    format!("{DIR}/{name}{SUFFIX}")
}

/// The flowchart a romfs path `rel` names, the inverse of [`rel`].
pub fn name_of(rel: &str) -> Option<&str> {
    rel.strip_prefix(DIR)?
        .strip_prefix('/')?
        .strip_suffix(SUFFIX)
}

/// Where a rewrite of `rel` goes: `rel` itself, plus the `.110` copy the
/// update ships beside 13 flows, like a cutscene's `NAME.110`. Which of
/// the two the game loads isn't known, so both get the rewrite.
pub fn copies(romfs: &Romfs, rel: &str) -> Vec<String> {
    let twin = rel
        .strip_suffix(SUFFIX)
        .map(|stem| format!("{stem}.110{SUFFIX}"))
        .filter(|twin| romfs.root().join(twin).is_file());
    std::iter::once(rel.to_owned()).chain(twin).collect()
}

/// `None` when the file only holds a cutscene timeline.
pub fn load(romfs: &Romfs, name: &str) -> Result<Option<Flowchart>> {
    let rel = rel(name);
    Flowchart::parse(&romfs.read(&rel)?).with_context(|| format!("parsing {rel}"))
}

/// `name`, which must be a flowchart rather than a cutscene timeline.
pub fn timeline(romfs: &Romfs, name: &str) -> Result<Flowchart> {
    load(romfs, name)?.with_context(|| timeline_error(name))
}

/// `data`, the bytes of flow `name`, parsed as [`timeline`] loads it.
pub fn parse(name: &str, data: &[u8]) -> Result<Flowchart> {
    Flowchart::parse(data)?.with_context(|| timeline_error(name))
}

fn timeline_error(name: &str) -> String {
    format!("{name} is a timeline")
}

/// `name` as `rewrites` has it, or the game's own when no other setting
/// rewrote it.
pub fn current(romfs: &Romfs, rewrites: &Rewrites, name: &str) -> Result<Flowchart> {
    let rel = rel(name);
    let data = match rewrites.get(&rel) {
        Some(data) => data.clone(),
        None => romfs.read(&rel)?,
    };
    parse(name, &data)
}

/// Load `name` as [`current`] does, run `f` on it and store the result.
pub fn edit(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    name: &str,
    f: impl FnOnce(&mut Flowchart) -> Result<()>,
) -> Result<()> {
    let mut flow = current(romfs, rewrites, name)?;
    let before = undeclared(&flow);
    f(&mut flow).with_context(|| format!("editing {name}"))?;
    let added: Vec<_> = undeclared(&flow).difference(&before).cloned().collect();
    if !added.is_empty() {
        bail!(
            "{name} names actors it doesn't declare: {}",
            added.join(", ")
        );
    }
    rewrites.insert(rel(name), flow.to_bytes());
    Ok(())
}

/// Actions a flow can end on without anything showing.
const QUIET_ENDS: [&EntryName; 2] = [entry::EVENT_WAIT, entry::EVENT_WAIT_CLOSE_LOADING_FADE];

/// A case can't end a flow, so one whose event is stepped over and ended
/// the flow goes here instead: an event that waits a moment and ends.
pub fn ending(flow: &Flowchart) -> Option<u16> {
    (0u16..).zip(&flow.events).find_map(|(i, e)| match &e.kind {
        EventKind::Action {
            next: None,
            actor,
            action,
            ..
        } if QUIET_ENDS
            .iter()
            .any(|n| **n == flow.actor_of(*actor).actions[*action as usize]) =>
        {
            Some(i)
        }
        _ => None,
    })
}

/// Step over event `e`, an action or a call: whatever led to it goes on to
/// what follows it. A case it ended goes to [`ending`].
pub fn step_over(flow: &mut Flowchart, e: u16) -> Result<()> {
    let next = match flow.events[e as usize].kind {
        EventKind::Action { next, .. } | EventKind::SubFlow { next, .. } => next,
        _ => bail!("event {e} of {} is neither an action nor a call", flow.name),
    };
    for link in flow.links_to(e) {
        let to = match (link, next) {
            (Link::Branch(..), None) => Some(ending(flow).with_context(|| {
                format!(
                    "a case of {} runs event {e} last, and nothing ends quietly",
                    flow.name
                )
            })?),
            _ => next,
        };
        flow.link(link, to)?;
    }
    Ok(())
}

/// Name `actor` in the actor param `key` of event `at`, declared like the
/// actor it replaces. The game finds a call's actor in the flow's table by
/// name: a name the table lacks indexes past it and crashes as the flow
/// loads.
pub fn rename_actor(
    flow: &mut Flowchart,
    at: u16,
    key: &str,
    actor: &str,
    instance: impl FnOnce(&str) -> String,
) -> Result<()> {
    let params = params_mut(&mut flow.events[at as usize].kind);
    let held = held_mut(params, key).with_context(|| format!("event {at} has no {key}"))?;
    let Value::ActorId { name, secondary } = held else {
        bail!("{key} isn't an actor");
    };
    let old = std::mem::replace(name, actor.to_owned());
    let renamed = instance(secondary);
    let old_secondary = std::mem::replace(secondary, renamed.clone());
    let declared = flow
        .actors
        .iter()
        .find(|a| a.name == old && a.secondary_name == old_secondary);
    let template = declared.with_context(|| format!("{} doesn't declare {old}", flow.name))?;
    let template = Actor {
        name: actor.to_owned(),
        secondary_name: renamed,
        ..template.clone()
    };
    flow.actor_like(&template);
    Ok(())
}

/// Each actor an event's params name that `flow` doesn't declare.
pub fn undeclared(flow: &Flowchart) -> BTreeSet<String> {
    let declared = |name: &str, secondary: &str| {
        flow.actors
            .iter()
            .any(|a| a.name == name && a.secondary_name == secondary)
    };
    let params = flow.events.iter().filter_map(|e| params_of(&e.kind));
    (params.flatten())
        .filter_map(|(_, v)| match v {
            Value::ActorId { name, secondary } if !declared(name, secondary) => {
                Some(format!("<{name} {secondary}>"))
            }
            _ => None,
        })
        .collect()
}

/// A UI param's "none", as the game writes it.
const UNUSED: &str = "使用しない";

/// The UI actor every flow's fades go through.
const UI: &ActorName = actor::UI_SYSTEM_ACTOR;

const FADE_IN: &EntryName = entry::EVENT_EVENT_FADE_IN;

/// Push a fade-in that runs `next` after it, a copy of the castle flow's own
/// (the one that goes to the castle): a second long, and the flow waits for it. Safe on
/// a clear screen: vanilla arrival flows fade in with no fade-out of their
/// own, as the Zora River arrival does with the same wait.
pub fn fade_in(flow: &mut Flowchart, next: Option<u16>) -> u16 {
    let ui = Actor {
        name: UI.to_string(),
        secondary_name: String::new(),
        argument: String::new(),
        argument_entry: None,
        actions: Vec::new(),
        queries: Vec::new(),
        params: vec![
            (
                field::EVENT_MEMBER_CREATE_METHOD.to_string(),
                Value::Int(vec![0]),
            ),
            (
                field::IS_BIND_NEAREST_ACTOR.to_string(),
                Value::Bool(vec![false]),
            ),
            (field::IS_GROUNDING.to_string(), Value::Bool(vec![false])),
            (field::IS_WORLD.to_string(), Value::Bool(vec![false])),
            (field::USE_EVENT_MODEL_ANIME.to_string(), string(UNUSED)),
            (field::USE_EVENT_AS.to_string(), string(UNUSED)),
        ],
    };
    flow.act(
        &ui,
        FADE_IN,
        vec![
            ("Length".into(), Value::Int(vec![1])),
            (field::IS_WAIT_END.to_string(), Value::Bool(vec![true])),
            (
                field::IS_NO_PLAY_ANIME.to_string(),
                Value::Bool(vec![false]),
            ),
            (field::COLOR.to_string(), Value::Int(vec![0])),
        ],
        next,
    )
}

/// Every question `flow` asks of the GameData `was`, asked of `now` instead.
pub fn read_instead(flow: &mut Flowchart, was: &str, now: &str) -> Result<()> {
    let mut read = 0;
    for event in &mut flow.events {
        let EventKind::Switch { params, .. } = &mut event.kind else {
            continue;
        };
        if param(params, field::GAME_DATA_NAME) == Some(was) {
            set(params, field::GAME_DATA_NAME, string(now))?;
            read += 1;
        }
    }
    ensure!(read > 0, "{} asks nothing of {was}", flow.name);
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::relink;

    use super::*;
    use crate::known::{actor, scene};

    /// Every vanilla flow writes back byte for byte, so the calls each entry
    /// point lists, which `to_bytes` works out from the events, are the
    /// game's own.
    #[test]
    fn every_flow_writes_back_as_it_was() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut differ = Vec::new();
        for name in super::names(&romfs).unwrap() {
            let data = romfs.read(&super::rel(&name)).unwrap();
            let Some(flow) = ounce_formats::Flowchart::parse(&data).unwrap() else {
                continue;
            };
            if flow.to_bytes() != data {
                differ.push(name);
            }
        }
        assert!(
            differ.is_empty(),
            "{} differ: {:?}",
            differ.len(),
            &differ[..differ.len().min(10)]
        );
    }

    #[test]
    fn a_rewrite_reaches_the_110_twin_too() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twinned = rel(scene::AWAKE_FIRE_GET);
        assert_eq!(
            copies(&romfs, &twinned),
            [twinned, rel(&format!("{}.110", scene::AWAKE_FIRE_GET))]
        );
        let single = rel(actor::NPC_KAEPORA_LAKE_HYLIA);
        assert_eq!(copies(&romfs, &single), [single]);
    }

    /// Moves one link of each kind somewhere else, then reads the file back.
    /// Needs the dev dump, so it passes vacuously without one.
    #[test]
    fn relink_moves_entries_nexts_and_branches() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = rel(actor::NPC_KAEPORA_LAKE_HYLIA);
        let data = romfs.read(&rel).unwrap();
        let flow = Flowchart::parse(&data).unwrap().unwrap();
        let mut seen = [false; 3];
        for (i, e) in (0u16..).zip(&flow.events) {
            for link in flow.links_to(i) {
                let kind = match link {
                    Link::Entry(_) => 0,
                    Link::Next(_) => 1,
                    Link::Branch(..) => 2,
                    Link::Join(_) => continue,
                };
                let to = (i + 1) % flow.events.len() as u16;
                let mut moved = data.clone();
                relink(&mut moved, link, Some(to)).unwrap();
                let after = Flowchart::parse(&moved).unwrap().unwrap();
                assert!(after.links_to(to).contains(&link), "{link:?} of {}", e.name);
                assert!(!after.links_to(i).contains(&link));
                if kind < 2 {
                    relink(&mut moved, link, None).unwrap();
                    let after = Flowchart::parse(&moved).unwrap().unwrap();
                    assert!(!after.links_to(to).contains(&link));
                } else {
                    assert!(relink(&mut moved, link, None).is_err());
                }
                seen[kind] = true;
            }
        }
        assert_eq!(seen, [true; 3]);
    }
}

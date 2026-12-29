//! Event flows: finding, reading and editing them. [`Rewrites`] gathers the
//! edits, so all of a flow's land in one file.

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Actor, EventKind, Flowchart, Link, Value};
pub use zootr_raw::flows::*;

use crate::known::{ActorName, EntryName, actor, entry, field};

mod copy;
mod find;
mod held;
mod model;
mod render;
mod rewrites;

pub use copy::*;
pub use find::*;
pub use held::*;
pub use model::*;
pub use render::*;
pub use rewrites::*;

/// Actions a flow can end on without anything showing.
const QUIET_ENDS: [&EntryName; 2] = [entry::EVENT_WAIT, entry::EVENT_WAIT_CLOSE_LOADING_FADE];

/// A case can't end a flow, so one whose event is stepped over and ended
/// the flow goes here instead: an event that waits a moment and ends.
pub fn ending(flow: &Flowchart) -> Option<u16> {
    quiet(flow).find(|&e| flow.next(e).is_none())
}

/// [`ending`], or where nothing ends quietly, a copy that does of an event
/// that waits.
pub fn ending_or_new(flow: &mut Flowchart) -> Option<u16> {
    ending(flow).or_else(|| {
        let wait = quiet(flow).next()?;
        Some(flow.copy(wait, None))
    })
}

/// The events that only wait a moment.
fn quiet(flow: &Flowchart) -> impl Iterator<Item = u16> + '_ {
    let waits = |e: &EventKind| match e {
        EventKind::Action { actor, action, .. } => {
            let name = &flow.actor_of(*actor).actions[*action as usize];
            QUIET_ENDS.iter().any(|n| **n == *name)
        }
        _ => false,
    };
    (0u16..)
        .zip(&flow.events)
        .filter(move |(_, e)| waits(&e.kind))
        .map(|(i, _)| i)
}

/// Step over event `e`, an action or a call: whatever led to it goes on to
/// what follows it. A case it ended goes to [`ending`].
pub fn step_over(flow: &mut Flowchart, e: u16) -> Result<()> {
    let event = (flow.events.get(e as usize))
        .with_context(|| format!("{} has {} events, and no {e}", flow.name, flow.events.len()))?;
    let next = next_of(&event.kind)
        .with_context(|| format!("event {e} of {} is neither an action nor a call", flow.name))?;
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
    let kind = &mut flow.events[at as usize].kind;
    ensure!(params_of(kind).is_some(), "event {at} takes no params");
    let params = params_mut(kind);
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

/// Have `flow` call the actor `to` wherever it called `was`, by any
/// instance. Whether it called it at all.
pub fn recast(flow: &mut Flowchart, was: &str, to: &str) -> bool {
    let mut called = false;
    let mut swap = |name: &mut String| {
        if name == was {
            to.clone_into(name);
            called = true;
        }
    };
    flow.actors.iter_mut().for_each(|a| swap(&mut a.name));
    for event in &mut flow.events {
        if params_of(&event.kind).is_none() {
            continue;
        }
        for (_, value) in params_mut(&mut event.kind) {
            match value {
                Value::ActorId { name, .. } => swap(name),
                Value::String(names) => names.iter_mut().for_each(&mut swap),
                _ => {}
            }
        }
    }
    called
}

/// Have `flow`'s events ask for the actor `to` where their params name
/// `instance` of the actor `was`, as an actor or as text beside one. How many
/// did.
pub fn recast_one(flow: &mut Flowchart, was: &str, instance: &str, to: &str) -> Result<usize> {
    let mut recast = 0;
    for at in 0..flow.events.len() {
        let Some(params) = params_of(&flow.events[at].kind) else {
            continue;
        };
        let names = |v: &Value| matches!(v, Value::ActorId { name, secondary } if name == was && secondary == instance);
        let Some((key, _)) = params.iter().find(|(_, v)| names(v)) else {
            continue;
        };
        let key = key.clone();
        rename_actor(flow, at as u16, &key, to, str::to_owned)?;
        for (_, value) in params_mut(&mut flow.events[at].kind) {
            if let Value::String(texts) = value {
                (texts.iter_mut().filter(|t| *t == was)).for_each(|t| to.clone_into(t));
            }
        }
        recast += 1;
    }
    Ok(recast)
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

    #[test]
    fn stepping_over_an_event_there_isnt_is_an_error() {
        let mut flow = Flowchart::empty("FakeHill");
        let err = step_over(&mut flow, 3).unwrap_err().to_string();
        assert_eq!(err, "FakeHill has 0 events, and no 3");
    }

    #[test]
    fn renaming_the_actor_of_an_event_with_none_is_an_error() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = romfs.read(&rel(actor::NPC_KAEPORA_LAKE_HYLIA)).unwrap();
        let mut flow = Flowchart::parse(&data).unwrap().unwrap();
        flow.events[0].kind = EventKind::Join { next: None };
        let renamed = rename_actor(&mut flow, 0, "FakeKey", "FakeActor", str::to_owned);
        assert!(renamed.is_err());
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

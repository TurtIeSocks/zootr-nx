//! The two fights whose boss door starts them (boss entrances spec).
//! Barinade's door and the Iron Knuckle's open with the fight's intro, and
//! no other thing in the room makes Barinade or wakes the Iron Knuckle.
//! With boss entrances on their doors open like any other, and a Link who
//! comes into the room gets the intro as his arrival, the first time.
//!
//! The intro's first half opens the door, which an arrival hasn't got, so
//! he starts past it. The boss rush still comes in by the doors, and plays
//! both halves.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, EventKind, Flowchart, Link, Value};
use ounce_romfs::Romfs;

use super::reveal::entry_at;
use super::{Role, boss};
use crate::checks::{DYNAMIC, actors_mut};
use crate::dungeon::Dungeon;
use crate::flags::played_flag;
use crate::flows::{self, Model, Rewrites};
use crate::known::{ActorName, EntryName, FlowName, Name, actor, entry, field, flow};
use crate::rsdb::Runs;

/// A fight its boss door starts.
struct Intro {
    /// Whose boss's.
    dungeon: Dungeon,
    event: &'static FlowName,
    /// What its dungeon's other doors play as they open.
    plain: &'static FlowName,
    /// The last of its first half.
    door_ends: (&'static ActorName, &'static EntryName),
}

const INTROS: [Intro; 2] = [
    Intro {
        dungeon: Dungeon::JabuJabu,
        event: flow::GET_STONE_OF_WATER_BOSS_APPEAR,
        plain: flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE_TO_PLUS_Z_JABU_JABU,
        door_ends: (actor::UI_SYSTEM_ACTOR, entry::EVENT_EVENT_FADE_OUT),
    },
    Intro {
        dungeon: Dungeon::SpiritTemple,
        event: flow::SAGE_OF_SPIRIT_MIDDLE_BOSS_START,
        plain: flow::COMMON_DUNGEON_OPEN_DOOR_CHAIN_LOCK_MOVE_TO_PLUS_Z_BOSS,
        door_ends: (actor::DOOR_SHUTTER_EVENT_STARTER, entry::EVENT_DOOR_CLOSE),
    },
];

/// What a door's placement names its events by: open, shut until a switch,
/// and locked with a chain, with and without its shutter.
const DOOR_EVENTS: [&Name; 4] = [
    field::NOMRAL_EVENT,
    field::SHUTTER_EVENT,
    field::OPEN_CHAIN_EVENT,
    field::OPEN_CHAIN_SHUTTER_EVENT,
];

/// The query whether this is the boss rush.
const IS_DREAM: (&ActorName, &EntryName) =
    (actor::GAME_SYSTEM_ACTOR, entry::EVENT_QUERY_IS_DREAM_WORLD);

/// What puts Link on his mark.
const STAND: (&ActorName, &EntryName) = (
    actor::PLAYER_EVENT,
    entry::EVENT_PLAYER_WARP_TO_TARGET_POS_AND_ROT,
);

/// The `key` field of `way`'s block that has Link's first arrival play the
/// intro: the event, or the flag saying it has played.
pub(super) fn field_of(way: Role, key: &Name) -> Option<String> {
    let Role::Into(d) = way else { return None };
    let intro = INTROS.iter().find(|i| i.dungeon == d)?;
    match key {
        k if k == field::INIT_EVENT_NAME => Some(intro.event.get().to_owned()),
        k if k == field::INIT_EVENT_FLAG => Some(played_flag(intro.event)),
        _ => None,
    }
}

/// Has the doors in a map's `root` that play an intro open plainly: it
/// would take Link before the way in can.
pub(super) fn open_plainly(root: &mut Byml) -> Result<()> {
    for actor in actors_mut(root)? {
        let Some(events) = (actor.as_mut_map()?.get_mut(DYNAMIC)).and_then(|d| d.as_mut_map().ok())
        else {
            continue;
        };
        for key in DOOR_EVENTS {
            let Some(Byml::String(event)) = events.get_mut(key.get()) else {
                continue;
            };
            if let Some(i) = INTROS.iter().find(|i| **event == **i.event) {
                *event = i.plain.get().into();
            }
        }
    }
    Ok(())
}

/// Starts each intro past its door, but in the boss rush.
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites, runs: &BTreeMap<String, Runs>) -> Result<()> {
    let spirit = flows::current(romfs, rewrites, flow::SAGE_OF_SPIRIT)?;
    let is_dream = Model::first(&spirit, IS_DREAM)?;
    for intro in &INTROS {
        let (flow, entry) = (runs.get(intro.event.get()))
            .with_context(|| format!("no event row for {}", intro.event))?;
        flows::edit(romfs, rewrites, flow, |flow| {
            let at = entry_at(flow, entry)
                .with_context(|| format!("{} has no entry for {}", flow.name, intro.event))?;
            let whole = (flow.entry_points[at].main)
                .with_context(|| format!("{} runs nothing", intro.event))?;
            stand_past_the_way_out(flow, &is_dream, whole, intro)?;
            let half = past_door(flow, whole, intro)?;
            let asks = is_dream.ask(flow, [], whole, half)?;
            flow.link(Link::Entry(at), Some(asks))
        })?;
    }
    Ok(())
}

/// Has the intro that runs from `whole` stand Link where any arrival lands.
/// Its own mark for him is nearer the door, in the zone that leads out, and
/// he'd be gone as it ended.
fn stand_past_the_way_out(
    flow: &mut Flowchart,
    asks: &Model,
    whole: u16,
    intro: &Intro,
) -> Result<()> {
    let runs = flows::runs_itself(flow, Some(whole));
    let mut marks = flows::running(flow, STAND);
    marks.retain(|e| runs.contains(e));
    let mark = flows::single(marks, format_args!("marks in {}", intro.event))?;
    let mut kind = flow.events[mark as usize].kind.clone();
    let lands = boss::lands(Role::OutOf(intro.dungeon));
    flows::set(
        flows::params_mut(&mut kind),
        field::POSITION,
        Value::Float(lands.to_vec()),
    )?;
    let before = flow.links_to(mark);
    let moved = flow.push(kind);
    let asks = asks.ask(flow, [], mark, moved)?;
    flow.link_all(before, Some(asks))
}

/// Adds a start for the intro that runs from `whole` which goes straight to
/// what follows its door, with everyone in it who joins along the way.
fn past_door(flow: &mut Flowchart, whole: u16, intro: &Intro) -> Result<u16> {
    let runs = flows::runs_itself(flow, Some(whole));
    let does = |what: (&ActorName, &EntryName)| -> Vec<u16> {
        let all = flows::running(flow, what);
        all.into_iter().filter(|e| runs.contains(e)).collect()
    };
    let what = format_args!("door ends in {}", intro.event);
    let end = flows::single(does(intro.door_ends), what)?;
    let next = flow.next(end);
    let joins = runs.iter().rev().filter_map(|&e| {
        let kind = &flow.events[e as usize].kind;
        let EventKind::Action { actor, action, .. } = kind else {
            return None;
        };
        let does = &flow.actor_of(*actor).actions[*action as usize];
        (*does == **entry::EVENT_TRIGGER_PARTICIPATE_EVENT).then(|| kind.clone())
    });
    let mut start = next;
    for mut join in joins.collect::<Vec<_>>() {
        join.set_next(start);
        start = Some(flow.push(join));
    }
    start.with_context(|| format!("{} has nothing past its door", intro.event))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{actors, str_field};

    /// How many doors in `root` open with a fight's intro.
    fn opening_with_intros(root: &Byml) -> usize {
        let intro = |event: Option<&str>| INTROS.iter().any(|i| event == Some(i.event.get()));
        (actors(root).unwrap().iter())
            .filter_map(|a| a.as_map().unwrap().get(DYNAMIC))
            .filter(|d| DOOR_EVENTS.iter().any(|key| intro(str_field(d, key))))
            .count()
    }

    #[test]
    fn no_boss_door_opens_with_an_intro_once_they_shuffle() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut before = Vec::new();
        for way in boss::ways().filter(|w| matches!(w, Role::Into(_))) {
            let (rel, mut doc) = boss::tests::banc(&romfs, way.dungeon());
            before.push(opening_with_intros(&doc.root));
            boss::place(&rel, &mut doc.root).unwrap();
            assert_eq!(opening_with_intros(&doc.root), 0, "{rel}");
        }
        // Barinade's and the Iron Knuckle's.
        assert_eq!(before, [0, 0, 1, 0, 0, 0, 0, 1]);
    }

    #[test]
    fn an_arrival_starts_the_fight_without_its_door() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let runs = crate::rsdb::events(&romfs).unwrap();
        let mut rewrites = Rewrites::default();
        flows(&romfs, &mut rewrites, &runs).unwrap();
        let step = entry::EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP;
        for intro in &INTROS {
            let (name, entry) = &runs[intro.event.get()];
            let flow = flows::current(&romfs, &rewrites, name).unwrap();
            let main = flow.entry_points[entry_at(&flow, entry).unwrap()].main;
            let EventKind::Switch { cases, .. } = &flow.events[main.unwrap() as usize].kind else {
                panic!("{} doesn't ask for the boss rush", intro.event);
            };
            let [(EventKind::YES, dream), (EventKind::NO, arrival)] = cases[..] else {
                panic!("{cases:?}");
            };
            // What each half runs: the door's end, then the quest's step.
            let runs = |start| {
                let all = flows::runs_itself(&flow, Some(start));
                [intro.door_ends, (actor::CHALLENGE_SYSTEM_ACTOR, step)].map(|what| {
                    let does = flows::running(&flow, what);
                    does.iter().filter(|e| all.contains(e)).count()
                })
            };
            assert_eq!(runs(dream), [1, 1], "{}", intro.event);
            assert_eq!(runs(arrival), [0, 1], "{}", intro.event);
            // The boss rush's mark for Link, then an arrival's.
            let marks = flows::running(&flow, STAND);
            let at = |e: &u16| {
                let params = flows::params_of(&flow.events[*e as usize].kind).unwrap();
                params
                    .iter()
                    .find(|(k, _)| **k == **field::POSITION)
                    .unwrap()
                    .1
                    .clone()
            };
            let lands = Value::Float(boss::lands(Role::OutOf(intro.dungeon)).to_vec());
            let all = flows::runs_itself(&flow, Some(arrival));
            let here: Vec<_> = marks.iter().filter(|e| all.contains(e)).map(at).collect();
            assert_eq!(here.iter().filter(|v| **v == lands).count(), 1, "{here:?}");
            assert_eq!(here.len(), 2);
        }
    }

    #[test]
    fn only_the_way_into_those_two_rooms_plays_an_intro() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        for way in boss::ways() {
            let flag = field_of(way, field::INIT_EVENT_FLAG);
            assert_eq!(
                flag.is_some(),
                matches!(way, Role::Into(Dungeon::JabuJabu | Dungeon::SpiritTemple)),
                "{way:?}"
            );
            if let Some(flag) = flag {
                assert_eq!(gd.kind_of(&flag), Some("Bool"), "{flag}");
            }
        }
    }
}

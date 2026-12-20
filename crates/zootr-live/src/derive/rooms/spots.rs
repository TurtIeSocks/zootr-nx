//! Where a map's exits and arrivals stand: the room each one's spot
//! takes, from the placements that mark it.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_formats::Romfs;

use super::inputs::{Scope, Whole};
use super::tuning::NEAR;
use crate::derive::words;
use crate::known::{actor, field, flag, map as maps};
use crate::nav::Level;
use crate::rules::Book;
use crate::rules::rooms;
use crate::warp::Placement;
use crate::world::NO_START_POS;

/// Each room's exits and arrival spots, by key, with their names.
pub(in crate::derive) type Spots = BTreeMap<(u32, &'static str), BTreeMap<u32, String>>;

/// How far apart `a` and `b` stand on the level, ignoring height.
pub(super) fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// The placements that mark the door of the exit whose trigger is
/// labelled `label` among `placed`, best first: the start an entry by that
/// door lands on (the one named as it is, else the closest below the
/// trigger), then the trigger. An exit's trigger box stands high over its
/// door, often further than `NEAR` above the floor (the Forest Temple's
/// 7 m, Ganon's Castle's 17 m).
pub(crate) fn exit_markers<'p>(placed: &[&'p Placement], label: &str) -> Vec<&'p Placement> {
    let is = |p: &&Placement, name: &crate::known::Name| p.name == name.get();
    let trigger = (placed.iter().copied())
        .filter(|p| is(p, field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR))
        .find(|p| p.label.as_deref() == Some(label));
    let Some(trigger) = trigger else {
        return vec![];
    };
    let starts = || (placed.iter().copied()).filter(|p| is(p, flag::START_POS));
    let named = starts().find(|s| s.label.as_deref() == Some(label));
    let below = starts()
        .filter(|s| s.pose.at[1] <= trigger.pose.at[1])
        .map(|s| (flat(s.pose.at, trigger.pose.at), s))
        .filter(|(d, _)| *d < NEAR)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, s)| s);
    named.or(below).into_iter().chain([trigger]).collect()
}

/// Places `map`'s exits and arrivals in `spots`, each in the room
/// `room_near` gives the placement marking it, and names in `exitless` the
/// exits nothing places. An arrival `floored` refuses, sealed under the
/// floor, lands nowhere: the frozen Zora's Domain's way in from the lake
/// stands on the pool's bed, under the ice, and locks Link in it.
#[allow(clippy::too_many_arguments)]
pub(in crate::derive) fn place(
    romfs: &Romfs,
    scope: &Scope,
    book: &Book,
    whole: &Whole,
    map: &str,
    level: &Level,
    room_near: impl Fn(&Placement) -> Option<u32>,
    floored: impl Fn(&Placement) -> bool,
    spots: &mut Spots,
    exitless: &mut Vec<String>,
) -> Result<()> {
    let name_of = |to: &str, start: &str| match start {
        NO_START_POS => words(to),
        _ => format!("{} {}", words(to), words(start)),
    };
    // An exit takes the room of its first marker ([`exit_markers`]) a
    // room holds. The Adult Jabu-Jabu setting copies his door, and Link's arrival
    // from his belly, into the adult fountain: placed where they stand.
    let jabu = match map == maps::ZORA_FOUNTAIN_ADULT.get() {
        true => (
            crate::adult_jabu::placed(romfs)?,
            Some(crate::adult_jabu::door()),
        ),
        false => (vec![], None),
    };
    let placed: Vec<&Placement> = level.placed.iter().chain(&jabu.0).collect();
    let starts: Vec<&Placement> = (placed.iter().copied())
        .filter(|p| p.name == flag::START_POS.get())
        .collect();
    let exit_placed = |label: &str| {
        exit_markers(&placed, label)
            .into_iter()
            .find_map(&room_near)
    };
    for e in (whole.exits.iter().chain(&jabu.1)).filter(|e| e.from == map) {
        let name = name_of(&e.to, &e.to_start);
        match e.name.as_deref().and_then(exit_placed) {
            Some(r) => drop(
                spots
                    .entry((r, "exit"))
                    .or_default()
                    .insert(rooms::spot(&e.to, &e.to_start), name),
            ),
            None => exitless.push(name),
        }
    }
    // A boss exit the rule files add leaves from the boss's own room,
    // and the Door of Time's (the Market's other age) from the Master
    // Sword's pedestal.
    let boss = (level.placed.iter())
        .find(|p| p.name.starts_with("Enemy") && p.name.contains("DungeonBoss"))
        .and_then(&room_near);
    let sword = (level.placed.iter())
        .find(|p| p.name == actor::OBJ_TIME_TEMPLE_MASTER_SWORD_A_01.get())
        .and_then(&room_near);
    let added = (book.exits.iter()).filter(|r| r.added && r.from == map);
    for rule in added {
        let name = name_of(&rule.to, NO_START_POS);
        let left = match scope.boss.as_ref().is_some_and(|b| *b == rule.to) {
            true => boss,
            false => sword.filter(|_| rooms::areas::area(&rule.to) == rooms::areas::area(map)),
        };
        match left {
            Some(r) => drop(
                spots
                    .entry((r, "exit"))
                    .or_default()
                    .insert(rooms::spot(&rule.to, NO_START_POS), name),
            ),
            None => exitless.push(name),
        }
    }
    for p in starts.iter().copied().filter(|p| floored(p)) {
        if let (Some(label), Some(r)) = (&p.label, room_near(p)) {
            let at = spots.entry((r, "arrival")).or_default();
            at.insert(rooms::spot(map, label), name_of(map, label));
        }
    }
    Ok(())
}

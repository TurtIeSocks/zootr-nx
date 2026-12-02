//! A dungeon's rooms from its navmesh: each face takes the room of the
//! nearest placement that names one (`DefaultDungeonRoomIndex`), by walking
//! distance, so a room never reaches across a wall or through a door. The
//! arcs between rooms become each room file's links.

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3, par_join};

use crate::known::{actor, field, flag, map as maps};
use crate::nav::graph::{Cross, Hop, dist};
use crate::nav::limits::limits;
use crate::rules::Book;
use crate::rules::kinds::{Kind, Sets};
use crate::rules::rooms::{self, folder};
use crate::warp::Placement;
use crate::world::NO_START_POS;

pub use derived::{Derived, Jump};
pub use files::each;
pub use inputs::Scope;
use inputs::Whole;

mod beans;
mod confirmed;
mod derived;
mod entries;
pub mod explain;
mod files;
mod floor;
mod grotto;
mod hand;
mod inputs;
mod label;
mod locks;
pub mod quests;
mod reach;
mod render;
mod ride;
mod seen;
mod tuning;
mod walks;

use entries::{past_shutters, past_shutters_from};
use floor::{Floor, catches};
use hand::{Taken, TakenBy, in_front, is_chest};
use label::{path_of, via_of};
use locks::{Lock, locks_in, room_in_name, side_of};
use reach::{
    REACH_MAX, Reach, Shows, UNDER_WATER, loose_reach, skulltula_part, skulltula_parts,
    skulltula_reach, switch_reach,
};
#[cfg(test)]
pub(crate) use render::NAMES_FILE;
pub use render::room_name;
use render::{CheckOut, Traced, room_files};
use tuning::{
    BESIDE, BREAKING_FLOORS, FALL_REACH, FLOOR_DEPTH, FLOWER_CARRY, FLOWER_RISE, HOLDER_NEAR, NEAR,
    PIERRE, PIERRE_BODY, WITH,
};

/// A straight path between two points, or a link's two ends.
pub type Segment = ([f32; 3], [f32; 3]);

/// `uses` joined: each kept once, more than one in brackets with `and`.
fn all_of(uses: &[&str]) -> String {
    let mut kept: Vec<&str> = vec![];
    for u in uses.iter().filter(|u| **u != super::ALWAYS) {
        if !kept.contains(u) {
            kept.push(u);
        }
    }
    match &kept[..] {
        [] => super::ALWAYS.to_owned(),
        [one] => (*one).to_owned(),
        many => many
            .iter()
            .map(|n| format!("({n})"))
            .collect::<Vec<_>>()
            .join(" and "),
    }
}

/// Each kind in `book` by its name's hash.
fn kinds_by_hash(book: &Book) -> HashMap<u32, &Kind> {
    book.kinds.iter().map(|k| (k.hash, k)).collect()
}

/// The room files of `scope`, from its navmeshes, its placements, its
/// logic graphs and `book`'s kinds and check names.
pub fn derive<G: Borrow<crate::flagmap::Graph> + Send>(
    romfs: &Romfs,
    game: &Path,
    scope: &Scope,
    book: &Book,
    flagmap: impl FnOnce() -> Result<G> + Send,
) -> Result<Derived> {
    let kind_of = kinds_by_hash(book);
    let kind_at = |p: &Placement| kind_of.get(&murmur3(p.name.as_bytes())).copied();
    let jump = limits().level_jump();
    // A scope's floors are its own work. The flag map and the rest of what
    // it reads of the whole game are every scope's: read beside them.
    let floors = || Floor::each(romfs, game, &scope.maps, &kind_of);
    let (floors, (whole, flagmap)) = par_join(floors, || par_join(|| Whole::of(romfs), flagmap));
    let (whole, flagmap) = (whole?, flagmap?);
    let flagmap: &crate::flagmap::Graph = flagmap.borrow();
    let chest_gate = |h: u64| whole.chest_gates.iter().find(|g| g.hash == h);
    let check_hashes: BTreeSet<u64> = whole.checks.iter().map(|c| c.hash).collect();
    let in_game = |h: u32| whole.game_data.entry(h).is_some();
    let confirmed = confirmed::Confirmed::of(&book.rooms, &folder(&scope.node), in_game)?;
    let mut warnings = vec![];
    let mut traced = Traced::default();
    // An area's quest steps add and take away placements, and its soils
    // grow bean rides (overworld reach spec, decisions 13 and 5).
    let (gated, soils) = match scope.is_area() {
        true => (
            quests::gated(romfs, scope)?,
            crate::beans::rides::soils(romfs)?,
        ),
        false => (vec![], vec![]),
    };
    let mut bean_links = 0;
    traced.gates = quests::gates(&gated);
    let mut gates_paid = BTreeSet::new();
    let mut roomless = vec![];
    let mut exitless = vec![];
    let mut numbered = BTreeSet::new();
    let mut floored = BTreeSet::new();
    let (mut faces, mut unplaced) = (0, 0);
    let mut auto_parts = BTreeMap::new();
    for ((map, seed), floor) in scope.maps.iter().zip(floors) {
        let (map, floor) = (map.as_str(), floor?);
        let (level, rooms_of, obstacles) = (&floor.level, &floor.rooms_of, &floor.obstacles);
        let gated = obstacles.iter().map(|(h, ..)| *h);
        gates_paid.extend(gated.filter(|h| traced.gates.contains_key(h)));
        let mut graph = level.graph();
        confirmed.wall(&mut graph);
        let graph = graph;
        numbered.extend(rooms_of.values().copied());
        let on = |a: [f32; 3], b: [f32; 3]| floor.on(a, b);
        let mut labels = floor.labels(&graph, |w| confirmed.cuts(w));
        confirmed.claim(&graph, &mut labels, |a, b| !floor.on(a, b).is_empty())?;
        confirmed.cut(&graph, &mut labels)?;
        if seed.is_some() {
            let mut kept = check_hashes.clone();
            kept.extend(obstacles.iter().map(|(h, ..)| *h));
            let held = walks::held(level, &kept);
            auto_parts.extend(walks::cut(&graph, &mut labels, &held));
        }
        let here = confirmed.locate(&graph, &labels)?;
        confirmed.place_flags(&graph, &labels)?;
        let room = &labels.room;
        faces += room.len();
        unplaced += room.iter().filter(|l| l.is_none()).count();
        floored.extend(room.iter().flatten().map(|&n| confirmed::split(n).0));
        // A placement's room, or the confirmed part of it the floor under it is in.
        let floor_at = |p: &Placement| room[graph.locate(p.pose.at)?.face];
        let room_at = |p: &Placement| {
            let floor = floor_at(p);
            (rooms_of.get(&p.hash?))
                .map(|&r| confirmed::in_part(r, floor))
                .or(floor)
        };
        // A placement off the floor (an exit's trigger box) takes the room
        // of the nearest floor within `near` of it.
        let room_within = |p: &Placement, near: f32| {
            room_at(p).or_else(|| {
                (0..room.len())
                    .filter(|&f| room[f].is_some())
                    .map(|f| (dist(graph.centers[f], p.pose.at), f))
                    .filter(|(d, _)| *d < near)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .and_then(|(_, f)| room[f])
            })
        };
        let room_near = |p: &Placement| room_within(p, NEAR);
        let setter_rooms = |h: u32| {
            let played = flagmap.played_by(&whole.game_data.bare(h)).into_iter();
            played
                .filter_map(|p| room_at(level.placement(p).ok()?))
                .collect()
        };
        confirmed.writers(setter_rooms, &mut warnings);
        let name_of = |to: &str, start: &str| match start {
            NO_START_POS => super::words(to),
            _ => format!("{} {}", super::words(to), super::words(start)),
        };
        // An exit's trigger box stands high over its door, often further
        // than `NEAR` above the floor (the Forest Temple's 7 m, Ganon's
        // Castle's 17 m). It takes the room of the spot an entry by that
        // door lands on: the one named as it is, else the closest flat.
        // The Adult Jabu-Jabu setting copies his door, and Link's arrival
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
        let flat = |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).hypot(a[2] - b[2]);
        let exit_placed = |label: &str| {
            let trigger = (placed.iter().copied())
                .filter(|p| p.name == field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR.get())
                .find(|p| p.label.as_deref() == Some(label))?;
            let named = starts.iter().find(|s| s.label.as_deref() == Some(label));
            let below = (starts.iter())
                .filter(|s| s.pose.at[1] <= trigger.pose.at[1])
                .map(|s| (flat(s.pose.at, trigger.pose.at), s))
                .filter(|(d, _)| *d < NEAR)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, s)| s);
            (named.or(below).and_then(|s| room_near(s))).or_else(|| room_near(trigger))
        };
        for e in (whole.exits.iter().chain(&jabu.1)).filter(|e| e.from == map) {
            let name = name_of(&e.to, &e.to_start);
            match e.name.as_deref().and_then(exit_placed) {
                Some(r) => drop(
                    traced
                        .spots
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
            .and_then(room_near);
        let sword = (level.placed.iter())
            .find(|p| p.name == actor::OBJ_TIME_TEMPLE_MASTER_SWORD_A_01.get())
            .and_then(room_near);
        let added = (book.exits.iter()).filter(|r| r.added && r.from == map);
        for rule in added {
            let name = name_of(&rule.to, NO_START_POS);
            let left = match scope.boss.as_ref().is_some_and(|b| *b == rule.to) {
                true => boss,
                false => sword.filter(|_| rooms::areas::area(&rule.to) == rooms::areas::area(map)),
            };
            match left {
                Some(r) => drop(
                    traced
                        .spots
                        .entry((r, "exit"))
                        .or_default()
                        .insert(rooms::spot(&rule.to, NO_START_POS), name),
                ),
                None => exitless.push(name),
            }
        }
        for p in starts.iter().copied() {
            if let (Some(label), Some(r)) = (&p.label, room_near(p)) {
                let at = traced.spots.entry((r, "arrival")).or_default();
                at.insert(rooms::spot(map, label), name_of(map, label));
            }
        }
        // The flag `name` and what sets it: the placements a graph names
        // (`setters`), or else those playing an event. Beating enemies or
        // playing an event clears the setters' room.
        let lock_of = |name: &str, mut setters: BTreeSet<u64>, side| -> (Lock, Vec<&Kind>) {
            let played = setters.is_empty();
            if played {
                let placed = flagmap.played_by(name).into_iter();
                setters.extend(placed.filter(|h| level.placement(*h).is_ok()));
            }
            let placed = || setters.iter().filter_map(|h| level.placement(*h).ok());
            let foes = !setters.is_empty()
                && placed().count() == setters.len()
                && placed().all(|p| p.name.starts_with(crate::enemies::ENEMY));
            let setter_room = placed().filter_map(room_at).next();
            let named = (setters.iter())
                .filter_map(|h| {
                    Some(format!(
                        "{} {h}",
                        super::words(&level.placement(*h).ok()?.name)
                    ))
                })
                .collect();
            let kinds: Vec<&Kind> = placed().filter_map(kind_at).collect();
            // A hit switch hung past a blade's reach needs a weapon that
            // gets there from its room's floor.
            let reaches: Vec<Reach> = placed()
                .filter(|p| kind_at(p).is_some_and(Kind::hit))
                .filter_map(|p| {
                    let r = room_at(p)?;
                    let stands = |f: usize| room[f] == Some(r) && !graph.deep(graph.centers[f]);
                    switch_reach(&graph, stands, p.pose.at)
                })
                .collect();
            let reach = (!reaches.is_empty()).then(|| Reach {
                needs: all_of(&reaches.iter().map(|r| r.needs.as_str()).collect::<Vec<_>>()),
                why: reaches
                    .iter()
                    .map(|r| r.why.as_str())
                    .collect::<Vec<_>>()
                    .join("; "),
                guess: reaches.iter().any(|r| r.guess),
            });
            let lock = Lock {
                room: setter_room.or_else(|| room_in_name(name)),
                name: name.to_owned(),
                setters,
                named,
                clears: played || foes,
                reach,
                side,
            };
            (lock, kinds)
        };
        // Each shutter's flags, and the rooms that set them.
        let gates = whole.shutters.iter().chain(&whole.lifts);
        for (gate, p) in gates.filter_map(|g| Some((g, level.placement(g.hash).ok()?))) {
            let mut found = BTreeMap::new();
            locks_in(&gate.expr, &mut found);
            for (name, setters) in found {
                let (lock, kinds) = lock_of(&name, setters, side_of(p, rooms_of));
                traced
                    .flags
                    .entry((name, map.to_owned()))
                    .or_insert((lock.clone(), kinds));
                traced.locks.entry(gate.hash).or_default().push(lock);
            }
        }
        // A shutter's leaves wait on its flags, but its frame carries none:
        // an obstacle with no locks of its own shares a locked one's that
        // stands with it.
        for (h, _, _) in obstacles {
            let Ok(p) = level.placement(*h) else { continue };
            if traced.locks.contains_key(h) {
                continue;
            }
            let shared: Vec<Lock> = (traced.locks.iter())
                .filter(|(g, _)| {
                    level
                        .placement(**g)
                        .is_ok_and(|q| dist(q.pose.at, p.pose.at) < WITH)
                })
                .flat_map(|(_, l)| l.iter().cloned())
                .collect();
            if !shared.is_empty() {
                traced.locks.insert(*h, shared);
            }
        }
        // A bomb flower Link lifts blasts what stands in reach of it, from
        // the flower's own room.
        let flowers: Vec<(u32, [f32; 3])> = (level.placed.iter())
            .filter(|p| p.name.contains(flag::BOMB_FLOWER.get()))
            .filter(|p| kind_at(p).is_some_and(|k| k.sets == Sets::Opens))
            .filter_map(|p| Some((room_at(p)?, p.pose.at)))
            .collect();
        for (h, _, _) in obstacles {
            let Ok(p) = level.placement(*h) else { continue };
            let at = p.pose.at;
            let rooms = (flowers.iter())
                .filter(|(_, f)| {
                    flat(*f, at) <= FLOWER_CARRY && (f[1] - at[1]).abs() <= FLOWER_RISE
                })
                .map(|(r, _)| *r);
            traced.flowers.entry(*h).or_default().extend(rooms);
        }
        // Where Link enters each room: (room, part) of each arrival spot,
        // and of the floor each arc from another room lands on.
        let mut entries: HashSet<(u32, usize)> = HashSet::new();
        // The rooms each entry is entered from: `None` for an arrival.
        let mut sources: HashMap<(u32, usize), BTreeSet<Option<u32>>> = HashMap::new();
        // Each arc between two parts of one room, and what stands on it.
        let mut crossings: Vec<hand::Crossing> = vec![];
        let cross = |a: usize, b: usize, path: Segment, via: rooms::Via| {
            let (pa, pb) = (labels.part[a], labels.part[b]);
            let own = pa != pb && room[a].is_some() && room[a] == room[b];
            (own && !here.takes_parts_arc(pa, pb, via)).then(|| hand::Crossing {
                from: pa,
                to: pb,
                on: floor.on_way(&[graph.centers[a], path.0, path.1, graph.centers[b]]),
                via,
                puzzle: None,
                blind: false,
            })
        };
        let starts = (level.placed.iter()).filter(|p| p.name == flag::START_POS.get());
        for p in starts {
            if let Some(snap) = graph.locate(p.pose.at)
                && let Some(r) = room[snap.face]
            {
                entries.insert((r, labels.part[snap.face]));
                (sources.entry((r, labels.part[snap.face])).or_default()).insert(None);
            }
        }
        // A hookshot target that asks more than the hookshot (Pierre, who
        // stands there once the Scarecrow's Song calls him) is paid on
        // each pull to it.
        let kind_at = |p: &Placement| kind_of.get(&murmur3(p.name.as_bytes())).copied();
        let paid: HashMap<u64, (u64, &Kind)> = (level.placed.iter())
            .filter_map(|p| Some((p.hash?, kind_at(p)?)))
            .filter(|(_, k)| k.sets == Sets::TargetHookshot)
            .filter(|(_, k)| Some(k.uses.as_str()) != rooms::Via::Hookshot.tool())
            .map(|(h, k)| (h, (h, k)))
            .collect();
        let mut note = |a: usize,
                        b: usize,
                        via: rooms::Via,
                        metric: f32,
                        by: Option<u64>,
                        path: Segment,
                        fall: f32| {
            let (Some(ra), Some(rb)) = (room[a], room[b]) else {
                return;
            };
            // A jump, drop or float through a confirmed wall: walks are
            // already cut from the graph.
            if confirmed.cuts(&[graph.centers[a], path.0, path.1, graph.centers[b]]) {
                return;
            }
            if ra != rb && !here.takes_room_arc(ra, rb, via) {
                // A pull from one of the room's own parts lands inside it:
                // not a way Link enters the room.
                let pull = matches!(via, rooms::Via::Hookshot | rooms::Via::Longshot);
                if !(pull && confirmed::split(ra).0 == rb) {
                    entries.insert((rb, labels.part[b]));
                    (sources.entry((rb, labels.part[b])).or_default()).insert(Some(ra));
                }
                let s = traced.seen.entry((ra, rb, via)).or_default();
                s.parts.insert(labels.part[a]);
                s.add(metric, by, path, level.on_terrain(a) || level.on_terrain(b));
                s.fall = s.fall.max(fall);
                let on = floor.on_way(&[graph.centers[a], path.0, path.1, graph.centers[b]]);
                let on = on.into_iter().chain(by.and_then(|h| paid.get(&h)).copied());
                // An area's edges are ways round its rocks; a dungeon door's
                // leaves and locks stand on different edges of one way.
                match scope.is_area() {
                    true => s.cross(on),
                    false => s.on.extend(on),
                }
            }
        };
        for (from, arcs) in graph.arcs.iter().enumerate() {
            for arc in arcs {
                let path = path_of(&graph, from, arc);
                let (via, by, metric) = match arc.cross {
                    Cross::Edge(_) => (rooms::Via::Walk, None, 0.0),
                    Cross::Link { via, from: f, to } => {
                        let (v, by) = via_of(via);
                        (v, by, (f[1] - to[1]).abs())
                    }
                };
                note(from, arc.to, via, metric, by, path, 0.0);
                crossings.extend(cross(from, arc.to, path, via));
            }
        }
        for Hop {
            from: a,
            to: b,
            leave: from,
            land: to,
        } in graph.plunges()
        {
            note(
                a,
                b,
                rooms::Via::Drop,
                from[1] - to[1],
                None,
                (from, to),
                0.0,
            );
            crossings.extend(cross(a, b, (from, to), rooms::Via::Drop));
        }
        // A floor that breaks drops Link to the floor under it. The navmesh
        // stops at its rim, so no arc crosses it: the fall runs from the
        // rim nearest it to the floor straight under it, through it. A
        // breaking floor on the way down holds until it's broken in turn:
        // Link lands on its rim (the Fire Temple's two face blocks, one
        // over the other).
        let breaking: Vec<[f32; 3]> = (obstacles.iter())
            .filter_map(|(h, _, _)| level.placement(*h).ok())
            .filter(|p| BREAKING_FLOORS.iter().any(|f| p.name.contains(f)))
            .map(|p| p.pose.at)
            .collect();
        for &at in &breaking {
            let placed = |f: usize| room[f].is_some();
            let Some(rim) = graph.nearest_floor(at, NEAR, placed) else {
                continue;
            };
            let below = [at[0], at[1] - FLOOR_DEPTH, at[2]];
            let under = graph.floor_under(below, FALL_REACH, placed);
            let low = under.map_or(at[1] - FALL_REACH, |u| u.at[1]);
            let Some(land) =
                catches(&breaking, at, low).map_or(under, |q| graph.nearest_floor(q, NEAR, placed))
            else {
                continue;
            };
            let over = [at[0], at[1] + FLOOR_DEPTH, at[2]];
            let height = rim.at[1] - land.at[1];
            note(
                rim.face,
                land.face,
                rooms::Via::Fall,
                height,
                None,
                (over, land.at),
                height,
            );
        }
        // A grotto's hole drops Link to its floor, past the hole's cover.
        for hop in grotto::holes(&graph, &level.placed, |f| room[f].is_some()) {
            let (path, height) = ((hop.leave, hop.land), hop.leave[1] - hop.land[1]);
            note(
                hop.from,
                hop.to,
                rooms::Via::Fall,
                height,
                None,
                path,
                height,
            );
            crossings.extend(cross(hop.from, hop.to, path, rooms::Via::Fall));
        }
        // Level jumps fall nothing; a leap falls from its edge to its floor.
        let gaps = graph.gaps(jump).into_iter().map(|g| (g, false));
        for (hop, leap) in gaps.chain(graph.leaps().into_iter().map(|g| (g, true))) {
            let Hop {
                from: a,
                to: b,
                leave: from,
                land: to,
            } = hop;
            let width = (from[0] - to[0]).hypot(from[2] - to[2]);
            let fall = if leap { from[1] - to[1] } else { 0.0 };
            note(a, b, rooms::Via::Jump, width, None, (from, to), fall);
            crossings.extend(cross(a, b, (from, to), rooms::Via::Jump));
        }
        // The Hover Boots carry Link level across a gap too wide to jump,
        // either way: the far edge may first meet floor in no room.
        for hop in graph.gaps(limits().hover()) {
            let (from, to) = (hop.leave, hop.land);
            let width = (from[0] - to[0]).hypot(from[2] - to[2]);
            if width <= jump {
                continue;
            }
            for (a, b, path) in [
                (hop.from, hop.to, (from, to)),
                (hop.to, hop.from, (to, from)),
            ] {
                note(a, b, rooms::Via::Hover, width, None, path, 0.0);
                crossings.extend(cross(a, b, path, rooms::Via::Hover));
            }
        }
        // A moving floor on a rail carries Link from the floor beside one of
        // its points to another's.
        let platform = |name: &str| {
            kind_of
                .get(&murmur3(name.as_bytes()))
                .is_some_and(|k| k.sets == Sets::Platform)
        };
        for r in ride::in_level(romfs, level, &graph, platform)? {
            let (path, rise) = ((r.leave, r.land), (r.leave[1] - r.land[1]).abs());
            note(r.from, r.to, rooms::Via::Ride, rise, Some(r.by), path, 0.0);
            crossings.extend(cross(r.from, r.to, path, rooms::Via::Ride));
        }
        // A hookshot pulls Link to the floor at a target's foot from floor
        // that sees it: within the hookshot's range, or the longshot's. In
        // an area he may drop from a target high over its ledge. Pierre is
        // struck in his body, over the marker he stands on.
        let range = &limits().range;
        let hooks = (level.placed.iter())
            .filter_map(|p| Some((p, kind_at(p).filter(|k| k.sets == Sets::TargetHookshot)?)));
        for (p, kind) in hooks {
            let [x, y, z] = p.pose.at;
            let at = match kind.uses == PIERRE {
                true => [x, y + PIERRE_BODY, z],
                false => p.pose.at,
            };
            for (hop, d) in graph.pulls(at, range.longshot.value, scope.is_area()) {
                let via = match d <= range.hookshot.value {
                    true => rooms::Via::Hookshot,
                    false => rooms::Via::Longshot,
                };
                let path = (hop.leave, hop.land);
                note(hop.from, hop.to, via, d, p.hash, path, 0.0);
                let target = p.hash.and_then(|h| paid.get(&h)).copied();
                crossings.extend(cross(hop.from, hop.to, path, via).map(|mut c| {
                    c.on.extend(target);
                    c
                }));
            }
        }
        // Gaps over floor the game data leaves out read as walks, each a
        // guess until a live run walks it.
        let mut floorless: HashMap<(u32, u32), usize> = HashMap::new();
        for hop in graph.blind_gaps() {
            let Hop {
                from: a,
                to: b,
                leave: from,
                land: to,
            } = hop;
            let width = (from[0] - to[0]).hypot(from[2] - to[2]);
            note(a, b, rooms::Via::Walk, width, None, (from, to), 0.0);
            let blind = cross(a, b, (from, to), rooms::Via::Walk);
            crossings.extend(blind.map(|c| hand::Crossing { blind: true, ..c }));
            if let (Some(ra), Some(rb)) = (room[a], room[b]) {
                *floorless.entry((ra, rb)).or_default() += 1;
            }
        }
        for ((ra, rb), n) in floorless {
            if let Some(s) = traced.seen.get_mut(&(ra, rb, rooms::Via::Walk)) {
                s.floorless += n;
            }
        }
        let on_floor = |p: [f32; 3]| graph.nearest_floor(p, NEAR, |f| room[f].is_some());
        for (soil, at) in beans::planted(&soils, map) {
            if let Some(n) = on_floor(at).and_then(|s| room[s.face]) {
                traced.beans.entry(n).or_default().insert(soil);
            }
        }
        // A bean ride from the soil's part to each landing's.
        let mut stops = vec![];
        for ride in beans::rides(romfs, game, &soils, map)? {
            traced.plants.insert(ride.plant, ride.soil);
            let Some(a) = on_floor(ride.from) else {
                continue;
            };
            for l in &ride.lands {
                let Some(land) = l.floor else { continue };
                stops.extend(room[a.face].map(|from| beans::Stop {
                    from,
                    plant: ride.plant,
                    soil: ride.soil,
                    at: l.stop.anchor.at,
                }));
                let Some(b) = on_floor(land) else { continue };
                let (Some(ra), Some(rb)) = (room[a.face], room[b.face]) else {
                    continue;
                };
                if ra == rb {
                    continue;
                }
                entries.insert((rb, labels.part[b.face]));
                (sources.entry((rb, labels.part[b.face])).or_default()).insert(Some(ra));
                let s = traced.seen.entry((ra, rb, rooms::Via::Ride)).or_default();
                s.parts.insert(labels.part[a.face]);
                let rise = (land[1] - ride.from[1]).abs();
                s.add(rise, Some(ride.plant), (ride.from, land), false);
                bean_links += 1;
            }
        }
        // The confirmed links, where the arcs they replace were.
        for p in &here.links {
            let ((ra, pa), (rb, pb)) = (p.from, p.to);
            if ra == rb {
                crossings.push(hand::Crossing {
                    from: pa,
                    to: pb,
                    on: vec![],
                    via: p.link.via,
                    puzzle: Some(p.link),
                    blind: false,
                });
                continue;
            }
            entries.insert((rb, pb));
            (sources.entry((rb, pb)).or_default()).insert(Some(ra));
            let s = traced.seen.entry((ra, rb, p.link.via)).or_default();
            s.parts.insert(pa);
            s.add(0.0, None, p.at, false);
            s.puzzle = Some(p.link);
        }
        // A shutter's two leaves stand a strip of floor apart: its flag is
        // paid on the link into the room, so the floor past the second leaf
        // is entered too.
        // A confirmed link that needs nothing, settled by a playtest, enters
        // the part it leads to too.
        let opens: Vec<(usize, usize)> = (crossings.iter())
            .filter(|c| match c.puzzle {
                Some(p) => confirmed::free(p) && !p.guess,
                None => {
                    c.tool().is_none()
                        && !c.on.is_empty()
                        && c.on.iter().all(|(_, k)| k.uses == super::ALWAYS)
                }
            })
            .map(|c| (c.from, c.to))
            .collect();
        // Each room's main part: the parts Link enters it by (rule 13). A
        // room nothing enters (the first one, with no arrival placed in
        // this map) falls back on the part with the most of its floor.
        let mut sizes: HashMap<(u32, usize), usize> = HashMap::new();
        for (f, r) in room.iter().enumerate() {
            if let Some(r) = r {
                *sizes.entry((*r, labels.part[f])).or_default() += 1;
            }
        }
        let largest = |r: u32| {
            (sizes.iter())
                .filter(|((sr, _), _)| *sr == r)
                .max_by_key(|(k, n)| (**n, std::cmp::Reverse(k.1)))
                .map(|((_, p), _)| *p)
        };
        let entries = past_shutters(entries, &opens);
        let entered: HashSet<u32> = entries.iter().map(|(r, _)| *r).collect();
        let main = |r: u32, part: usize| match entered.contains(&r) {
            true => entries.contains(&(r, part)),
            false => largest(r) == Some(part),
        };
        let has_main = |r: u32| sizes.keys().any(|&(sr, p)| sr == r && main(r, p));
        // A link leaving from a part Link reaches only across the room pays
        // the way there, from where he enters it by any door but the one
        // the link leads back through (the Ice Cavern's red ice walls).
        let sources = past_shutters_from(sources, &opens);
        // An obstacle free by kind may still wait on a flag (a tentacle).
        let locked: HashSet<u64> = traced.locks.keys().copied().collect();
        let pays = |(h, k): &&(u64, &Kind)| k.uses != super::ALWAYS || locked.contains(h);
        for (&(ra, rb, _), s) in traced.seen.iter_mut() {
            if s.puzzle.is_some() {
                continue;
            }
            let start = |p: usize| match entered.contains(&ra) {
                true => (sources.get(&(ra, p))).is_some_and(|f| f.iter().any(|&f| f != Some(rb))),
                false => main(ra, p),
            };
            let cost = |w: &Vec<&hand::Crossing>| w.iter().map(|c| c.cost()).sum::<usize>();
            let best = (s.parts.iter())
                .filter_map(|&d| hand::way(&crossings, start, d))
                .min_by_key(cost);
            let Some(way) = best else { continue };
            for c in way {
                (s.inside.on).extend(c.on.iter().filter(pays));
                s.inside.by.extend(c.tool().map(|_| c.via));
                if let Some(p) = c.puzzle.filter(|p| !confirmed::free(p)) {
                    s.inside.needs.push(p.needs.clone());
                    s.inside.guess |= p.guess;
                }
            }
            s.inside.guess |= s.inside.on.iter().any(|(_, k)| k.guess);
            s.inside.on.sort_by_key(|(h, _)| *h);
            s.inside.on.dedup_by_key(|(h, _)| *h);
        }
        // Floor Link shoots from: its room's main part, out of water too
        // deep to stand in. The rest is out of bounds or swum.
        let stands = |f: usize| {
            room[f].is_some_and(|r| main(r, labels.part[f])) && !graph.deep(graph.centers[f])
        };
        // Each check: what stands between it and its room's main part.
        for check in &whole.checks {
            let Ok(holder) = level.placement(check.hash) else {
                continue;
            };
            // A holder whose placement names no room (the Forest Temple's
            // Boss Key chest) takes the nearest floor's, as a guess.
            let named_room = check.room.or_else(|| rooms_of.get(&check.hash).copied());
            let unnamed = named_room.is_none();
            let in_game = named_room.map(|r| confirmed::in_part(r, floor_at(holder)));
            let Some(mut r) = in_game.or_else(|| room_within(holder, HOLDER_NEAR)) else {
                roomless.push(check.hash);
                continue;
            };
            let at = holder.pose.at;
            let skulltula = crate::pickups::SKULLTULAS.holds(check);
            let mut walled = None;
            if !floored.contains(&r) && !has_main(r) {
                // A gold skulltula on a floorless room's wall is hit from
                // the floor nearest it, whichever room that is.
                let near = skulltula
                    .then(|| graph.nearest_floor(at, REACH_MAX, stands))
                    .flatten();
                let Some(near) = near.and_then(|n| room[n.face]) else {
                    roomless.push(check.hash);
                    continue;
                };
                walled = Some(r);
                r = near;
            }
            // An area's gold skulltula or beehive over floor in no room (a
            // roof, an overhang) is hit from its map's nearest part.
            // Dungeons keep their rules.
            let area = scope.is_area();
            let hit = skulltula || crate::pickups::HIVES.holds(check);
            if area && hit && walled.is_none() && floor_at(holder).is_none() {
                let room_of = confirmed::split(r).0;
                r = skulltula_part(&graph, room, stands, room_of, at).unwrap_or(r);
            }
            // An area's rock that is itself a check (a maze boulder) is
            // broken with its own tool from any floor beside it, a part Link
            // enters before a pocket nothing leads into.
            let itself = (area.then(|| floor.obstacles.iter().find(|(h, ..)| *h == check.hash)))
                .flatten()
                .and_then(|(h, k, solids)| {
                    let base = confirmed::split(r).0;
                    let f = (floor::beside(&graph.centers, solids, BESIDE).into_iter())
                        .filter(|&f| room[f].is_some_and(|n| confirmed::split(n).0 == base))
                        .min_by(|&a, &b| {
                            let key = |f: usize| {
                                let n = room[f].unwrap_or(base);
                                (
                                    confirmed::split(n).1 != rooms::MAIN && !entered.contains(&n),
                                    dist(graph.centers[f], at),
                                )
                            };
                            let (ka, kb) = (key(a), key(b));
                            ka.0.cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
                        })?;
                    Some((room[f]?, (*h, *k)))
                });
            if let Some((beside, _)) = itself {
                r = beside;
            }
            let nearest = (0..room.len())
                .filter(|&f| room[f] == Some(r) && main(r, labels.part[f]))
                .map(|f| (dist(graph.centers[f], at), f))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, f)| f);
            let by_hand = (!skulltula && walled.is_none())
                .then(|| hand::holder(check))
                .flatten();
            let taken = match (itself, by_hand) {
                (Some((_, own)), _) => Taken {
                    guess: own.1.guess,
                    why: format!("broken from the floor beside it; {}", in_front(&[own])),
                    on: vec![own],
                    needs: vec![],
                },
                (None, Some(kind)) => {
                    let taken = TakenBy {
                        graph: &graph,
                        room,
                        part: &labels.part,
                        crossings: &crossings,
                    };
                    // A ledge with no floor of its room in reach, where a
                    // bean plant stops, is taken from the plant's soil.
                    match taken.hand(kind, r, at, &|p| main(r, p), &on) {
                        Ok(taken) => taken,
                        Err(why) => match beans::stop_near(&stops, at) {
                            Some((s, d)) => {
                                r = s.from;
                                Taken {
                                    on: vec![],
                                    needs: vec![format!("{}{}", rooms::BEAN, s.soil)],
                                    why: format!(
                                        "{why}; {d:.1} m from a stop of bean plant {}, which grows from soil {}",
                                        s.plant, s.soil
                                    ),
                                    guess: true,
                                }
                            }
                            None => Taken::guess(why),
                        },
                    }
                }
                (None, None) => {
                    let blocking = nearest
                        .map(|f| on(at, graph.centers[f]))
                        .unwrap_or_default();
                    let why = match &blocking[..] {
                        [] => "in reach from its room".to_owned(),
                        _ => in_front(&blocking),
                    };
                    Taken {
                        guess: blocking.iter().any(|(_, k)| k.guess),
                        on: blocking,
                        needs: vec![],
                        why,
                    }
                }
            };
            let Taken {
                on: blocking,
                needs,
                mut why,
                mut guess,
            } = taken;
            // A chest its logic graph raises or unlocks waits on the
            // graph's flags, set where their setters stand.
            let mut waits = vec![];
            if let Some(gate) = chest_gate(check.hash) {
                let mut found = BTreeMap::new();
                locks_in(&gate.expr, &mut found);
                if found.is_empty() && !gate.expr.atoms().is_empty() {
                    why.push_str("; a logic graph gates it that derive doesn't read");
                    guess = true;
                }
                for (name, setters) in found {
                    let (lock, kinds) = lock_of(&name, setters, None);
                    write!(why, "; its graph waits on flag #{:08x}", lock.hash()).unwrap();
                    guess |= lock.room.is_none();
                    waits.push(format!("flag:#{:08x}", lock.hash()));
                    traced
                        .flags
                        .entry((name, map.to_owned()))
                        .or_insert((lock, kinds));
                }
            }
            let mut uses: Vec<&str> = blocking.iter().map(|(_, k)| k.uses.as_str()).collect();
            uses.extend(needs.iter().map(String::as_str));
            uses.extend(waits.iter().map(String::as_str));
            if let Some(g) = traced.gates.get(&check.hash).copied() {
                gates_paid.insert(check.hash);
                match g.negated {
                    false => {
                        uses.push(g.word);
                        write!(why, "; it appears once {}", g.word).unwrap();
                    }
                    true => write!(why, "; it stands until {}: placed before it", g.word).unwrap(),
                }
            }
            let in_r = |f: usize| room[f] == Some(r) && stands(f);
            // An area's on a ladder or a climbing wall leaves its token
            // there, where Link climbs. Dungeons keep their rules.
            let shows = match floor.pops_out.contains(&check.hash) {
                true => Shows::PopsOut,
                false if area && level.climbs.iter().any(|c| c.holds(at)) => Shows::OnClimb,
                false => Shows::Hangs,
            };
            let reach = skulltula.then(|| skulltula_reach(&graph, in_r, at, shows));
            if let Some(reach) = &reach {
                uses.push(&reach.needs);
                why = match blocking.is_empty() {
                    true => reach.why.clone(),
                    false => format!("{why}; {}", reach.why),
                };
                guess |= reach.guess;
            }
            let loose = crate::pickups::LOOSE.holds(check);
            let high = loose
                .then(|| loose_reach(&graph, |f| room[f] == Some(r) && stands(f), at))
                .flatten();
            if let Some(high) = high {
                why = format!("{why}; {high}");
                guess = true;
            }
            if loose && graph.deep(at) {
                uses.push(UNDER_WATER);
                why.push_str("; under deep water");
            }
            if let Some(w) = walled {
                why = format!("on a wall of room {w}, which has no floor; {why}");
                guess = true;
            }
            if unnamed {
                why = format!("its placement names no room, so its nearest floor's; {why}");
                guess = true;
            }
            if nearest.is_none() && by_hand.is_none() {
                why = "its room has no floor to reach it from".into();
                guess = true;
            }
            let name = (book.check(check.hash).map(|c| c.name.clone()))
                .or_else(|| whole.named.get(&check.hash).cloned())
                .or_else(|| match is_chest(&check.holder) {
                    true => Some(format!(
                        "{} Chest",
                        super::words(check.item.trim_start_matches("Item_"))
                    )),
                    false => reach.is_none().then(|| super::words(&check.holder)),
                });
            // An area's fetched gold skulltula is taken from each part of
            // its map its weapons reach.
            let also = match &reach {
                Some(reach) if area && blocking.is_empty() && walled.is_none() => {
                    skulltula_parts(&graph, room, stands, r, at, &reach.needs)
                }
                _ => vec![],
            };
            for (part, d) in also {
                let here = traced.checks.entry(part).or_default();
                if !here.iter().any(|c| c.hash == check.hash) {
                    here.push(CheckOut {
                        hash: check.hash,
                        name: name.clone(),
                        needs: all_of(&uses),
                        why: format!("{d:.1} m from this part's floor: its token stays there, in each one's range"),
                        guess,
                    });
                }
            }
            let here = traced.checks.entry(r).or_default();
            if here.iter().any(|c| c.hash == check.hash) {
                continue;
            }
            here.push(CheckOut {
                hash: check.hash,
                name,
                needs: all_of(&uses),
                why,
                guess,
            });
        }
    }
    confirmed.finish()?;
    // A flag a confirmed entry places is set in its room, whatever derive
    // traced.
    let locks = traced.locks.values_mut().flatten();
    confirmed.place_locks(
        locks.chain(traced.flags.values_mut().map(|(l, _)| l)),
        &mut warnings,
    );
    let placed = confirmed.flags();
    traced.parts = confirmed.parts();
    traced.parts.extend(auto_parts);
    let maps: BTreeMap<u32, &str> = (scope.maps.iter())
        .filter_map(|(m, seed)| Some(((*seed)?, m.as_str())))
        .collect();
    let (files, jumps) = room_files(&folder(&scope.node), &numbered, &maps, traced, &placed);
    let floorless = numbered.difference(&floored).copied().collect();
    Ok(Derived {
        files,
        faces,
        unplaced,
        floorless,
        roomless,
        exitless,
        jumps,
        warnings,
        quest_gates: gates_paid.len(),
        bean_links,
    })
}

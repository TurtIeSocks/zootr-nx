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

use crate::known::{actor, flag};
use crate::nav::graph::{Cross, DROP_MIN, Graph, Hop, dist};
use crate::nav::limits::limits;
use crate::rules::Book;
use crate::rules::kinds::{Kind, Sets};
use crate::rules::rooms::{self, folder};
use crate::shape::{cached, distance, hook_faces, spread};
use crate::warp::Placement;

pub use derived::{Derived, Jump};

/// Each part's node, with its spot, why, and the hand region it stands for.
pub type Parts = BTreeMap<u32, (rooms::Point, String, Option<String>)>;
pub use files::each;
pub use inputs::Scope;
use inputs::Whole;

pub mod beans;
mod confirmed;
mod derived;
mod doors;
mod entries;
pub mod explain;
mod files;
mod flames;
mod floor;
mod grotto;
mod hand;
pub(crate) mod heat;
mod inputs;
mod label;
mod locks;
pub mod quests;
mod reach;
mod render;
mod ride;
mod scraps;
mod seen;
mod silver;
mod spots;
mod tuning;
mod walks;
pub mod watch;

use entries::{past_shutters, past_shutters_from};
use floor::{Floor, catches};
use hand::{Taken, TakenBy, in_front};
use label::{path_of, via_of};
use locks::{Setters, locks_in};
use reach::{
    REACH_MAX, Shows, UNDER_WATER, break_reach, loose_reach, paid_only, skulltula_part,
    skulltula_parts, skulltula_reach,
};
use render::scope_files;
use render::{CheckOut, Traced, all_of};
use spots::flat;
use tuning::{
    BREAKING_FLOORS, FALL_REACH, FLOOR_DEPTH, FLOWER_CARRY, FLOWER_RISE, HOLDER_NEAR, NEAR, PIERRE,
    PIERRE_BODY,
};

/// One placement for each small-key door among `placed`: the lock that
/// names it (`keys::doors`).
fn key_doors(placed: &[Placement]) -> Vec<Placement> {
    let doors = crate::keys::doors::doors(placed);
    (placed.iter())
        .filter(|p| p.hash.is_some_and(|h| doors.get(&h) == Some(&h)))
        .cloned()
        .collect()
}

/// A straight path between two points, or a link's two ends.
pub type Segment = ([f32; 3], [f32; 3]);

/// `map`'s level as derive reads an area's: with the collision floor
/// under its obstacles, refined round them.
pub fn area_level(romfs: &Romfs, game: &Path, map: &str) -> Result<crate::nav::Level> {
    let book = Book::load()?;
    Ok(Floor::of(romfs, game, map, Some(0), &kinds_by_hash(&book))?.level)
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
    // A place its landmarks cut keeps each walk, and how much floor each
    // part has, for its scraps.
    let every = scope.place(&book.places).is_some_and(|p| p.landmarks);
    let floors = || Floor::each(romfs, game, &scope.maps, &kind_of);
    let (floors, (whole, flagmap)) = par_join(floors, || par_join(|| Whole::of(romfs), flagmap));
    let (whole, flagmap) = (whole?, flagmap?);
    let flagmap: &crate::flagmap::Graph = flagmap.borrow();
    // A web burns to a Deku Stick lit at a flame in reach (blocks and webs spec, 2).
    let floors: Vec<Floor> = floors.into_iter().collect::<Result<_>>()?;
    let reach = flames::stick_reach(romfs)?;
    let flames = (floors.iter())
        .map(|f| flames::flames(romfs, &f.level, flagmap, kind_at))
        .collect::<Result<Vec<_>>>()?;
    let lit = flames::Lit::of(&floors, &flames)?;
    // A dungeon's small-key doors by name. An area's keep `small-key`: the
    // Gerudo Fortress's cells, whose keys the carpenters' logic counts.
    let named = match scope.is_area() {
        true => HashMap::new(),
        false => floor::named_locks(&floors)?,
    };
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
    let mut bean_rides = vec![];
    traced.gates = quests::gates(&gated);
    let mut gates_paid = BTreeSet::new();
    let mut roomless = vec![];
    let mut exitless = vec![];
    let mut numbered = BTreeSet::new();
    let mut floored = BTreeSet::new();
    let (mut faces, mut unplaced) = (0, 0);
    let mut auto_parts = BTreeMap::new();
    let sights = match every {
        true => zootr::sight::sights(romfs)?,
        false => Default::default(),
    };
    let mut areas: HashMap<u32, f32> = HashMap::new();
    for (((map, seed), mut floor), flames) in scope.maps.iter().zip(floors).zip(&flames) {
        let map = map.as_str();
        let (level, rooms_of) = (&floor.level, &floor.rooms_of);
        let gated = floor.obstacles.iter().map(|(h, ..)| *h);
        gates_paid.extend(gated.filter(|h| traced.gates.contains_key(h)));
        // A dungeon's small-key door joins its two sides as a door does,
        // whether or not the floor runs through its doorway: the navmesh
        // and the collision floor leave some doorways out (the Gerudo
        // Training Ground's maze).
        let small_doors = match scope.is_area() {
            true => vec![],
            false => key_doors(&level.placed),
        };
        let mut graph = level.graph().with_doors(&small_doors);
        if every {
            graph.swims_ashore();
        }
        let drawn = (floor.pictured.as_ref())
            .filter(|_| every)
            .map(|pic| graph.clip_to(pic, &level.placed, |h| check_hashes.contains(&h)));
        confirmed.wall(&mut graph);
        flames::light(&mut floor.obstacles, level, &graph, flames, reach, &lit);
        floor::name_locks(&mut floor.obstacles, &named);
        let obstacles = &floor.obstacles;
        numbered.extend(rooms_of.values().copied());
        let on = |a: [f32; 3], b: [f32; 3]| floor.on(a, b);
        // Where a guard sees Link, or Link swims, is no floor: no way runs
        // through it, and a swim crosses water by its own link.
        let watch = watch::Watch::of(romfs, &level.placed, &sights)?;
        if every {
            let walls = level.climbs.iter().filter(|c| !c.ladder);
            traced.climb_walls.extend(walls.filter_map(|c| c.hash));
        }
        let seen_on = |g: &Graph, p: [f32; 3]| every && (g.deep(p) || watch.sees(g, p));
        let mut labels = floor.labels(&graph, |w| {
            confirmed.cuts(w) || w.iter().any(|&p| seen_on(&graph, p))
        });
        confirmed.claim(&graph, &mut labels, |a, b| !floor.on(a, b).is_empty())?;
        confirmed.cut(&graph, &mut labels)?;
        for (r, kept) in labels.room.iter_mut().zip(drawn.iter().flatten()) {
            if !kept {
                *r = None;
            }
        }
        for (r, &c) in labels.room.iter_mut().zip(&graph.centers) {
            if seen_on(&graph, c) {
                *r = None;
            }
        }
        if seed.is_some() {
            let mut kept = check_hashes.clone();
            // A landmark's floor is a part only by what stands on it.
            if !every {
                kept.extend(obstacles.iter().map(|(h, ..)| *h));
            }
            let held = walks::held(level, &kept);
            let under = |at: [f32; 3]| floor.under(at);
            let every = every.then_some(&under as &dyn Fn([f32; 3]) -> bool);
            auto_parts.extend(walks::cut(&graph, &mut labels, &held, every));
        }
        // Once rooms are numbered: a small-key door one room holds both
        // sides of is walled, and cuts the room where its wall parts it.
        let (walls, cut) =
            doors::wall_and_cut(&mut graph, &mut labels, &floor, &small_doors, |w| {
                confirmed.cuts(w)
            });
        auto_parts.extend(cut);
        let graph = graph;
        let seen = |p: [f32; 3]| seen_on(&graph, p);
        let here = confirmed.locate(&graph, &labels)?;
        confirmed.place_flags(&graph, &labels)?;
        let room = &labels.room;
        if every {
            for (f, r) in room.iter().enumerate() {
                if let Some(r) = r {
                    *areas.entry(*r).or_default() += graph.mesh.flat_area(f);
                }
            }
        }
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
        spots::place(
            romfs,
            scope,
            book,
            &whole,
            map,
            level,
            room_near,
            |p| !graph.under_floor(p.pose.at),
            &mut traced.spots,
            &mut exitless,
        )?;
        let flags = Setters {
            flagmap,
            level,
            graph: &graph,
            room,
            whole: &whole,
            kind_at: &kind_at,
            room_at: &room_at,
        };
        flags.gates(romfs, map, &floor, scope.is_area(), &mut traced)?;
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
            let way = [graph.centers[a], path.0, path.1, graph.centers[b]];
            let open = !way.iter().any(|&p| seen(p));
            (own && open && !here.takes_parts_arc(pa, pb, via)).then(|| hand::Crossing {
                from: pa,
                to: pb,
                on: floor.on_way(&way),
                via,
                puzzle: None,
                blind: false,
                floored: via == rooms::Via::Jump && graph.floored(path.0, path.1),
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
            .filter(|(_, k)| Some(k.needs.as_str()) != rooms::Via::Hookshot.tool())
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
            let way = [graph.centers[a], path.0, path.1, graph.centers[b]];
            if confirmed.cuts(&way) || walls.cuts(&way, by) || way.iter().any(|&p| seen(p)) {
                return;
            }
            // In a place its landmarks cut, a lock nothing here sets (the
            // castle gate, opened by a scene played elsewhere) stays shut.
            let unset = |h: &u64| {
                (traced.locks.get(h)).is_some_and(|ls| {
                    ls.iter()
                        .all(|l| l.setters.is_empty() && l.room.is_none() && l.side.is_none())
                })
            };
            if every && floor.on_way(&way).iter().any(|(h, _)| unset(h)) {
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
                s.floored |= via == rooms::Via::Jump && graph.floored(path.0, path.1);
                // Only water breaks a fall past the safe drop.
                let deep = metric > limits().drop() || graph.deep(path.1);
                s.wet += usize::from(via == rooms::Via::Drop && deep);
                let on = floor.on_way(&[graph.centers[a], path.0, path.1, graph.centers[b]]);
                s.blocked_by((on.iter().map(|(h, _)| *h)).filter(|&h| floor.is_block(h)));
                let on = on.into_iter().chain(by.and_then(|h| paid.get(&h)).copied());
                // An area's edges are ways round its rocks; a dungeon door's
                // leaves and locks stand on different edges of one way.
                match scope.is_area() {
                    true => s.cross(on),
                    false => s.on.extend(on),
                }
            }
        };
        let bottoms = graph.bottoms();
        // Where a place's water is no floor, a way into it lands Link
        // swimming: he comes ashore where he swims to (the lane's edge
        // over the moat, to Talon's steps).
        let swum = |a: usize, b: usize, (leave, land): Segment| {
            let into = every && labels.room[b].is_none() && !graph.deep(leave) && graph.deep(land);
            let surface = into.then(|| graph.surface_over(land)).flatten()?;
            // From over the water: floor under it (left beneath a river's
            // bed) isn't where Link falls in from.
            if leave[1] + DROP_MIN < surface[1] {
                return None;
            }
            let (shore, swim) = graph.ashore(surface)?;
            (shore.face != a).then(|| (shore, label::via_of(swim)))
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
                let via = label::on_foot(via, &bottoms, from, arc.to);
                note(from, arc.to, via, metric, by, path, 0.0);
                if let Some((shore, (via, by))) = swum(from, arc.to, path) {
                    note(from, shore.face, via, metric, by, (path.0, shore.at), 0.0);
                }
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
            if let Some((shore, (via, by))) = swum(a, b, (from, to)) {
                note(
                    a,
                    shore.face,
                    via,
                    from[1] - to[1],
                    by,
                    (from, shore.at),
                    0.0,
                );
            }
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
        // A level gap with refused floor rising into it is no gap: the
        // floor stands in Link's way, though the line over it is clear.
        let open = |h: &Hop| !graph.risen(h.leave, h.land);
        // Level jumps fall nothing; a leap falls from its edge to its floor.
        let gaps = graph
            .gaps(jump)
            .into_iter()
            .filter(open)
            .map(|g| (g, false));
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
        for hop in graph.gaps(limits().hover()).into_iter().filter(open) {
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
        // that sees it: its tip sticks in the target's nearest face within
        // the hookshot's reach, or the longshot's. In an area he may drop
        // from a target high over its ledge. Pierre is struck in his own
        // body, standing on the marker.
        let hooks = (level.placed.iter())
            .filter_map(|p| Some((p, kind_at(p).filter(|k| k.sets == Sets::TargetHookshot)?)));
        let mut bodies = HashMap::new();
        for (p, kind) in hooks {
            let pierre = kind.needs == PIERRE;
            let [x, y, z] = p.pose.at;
            let at = match pierre {
                true => [x, y + PIERRE_BODY, z],
                false => p.pose.at,
            };
            let body = match pierre {
                true => actor::NPC_PIERRE.get(),
                false => p.name.as_str(),
            };
            let faces = cached(&mut bodies, body, || hook_faces(romfs, body))?;
            let far = |hand| distance(faces, &p.pose, hand).unwrap_or_else(|| dist(hand, at));
            let spread = spread(faces, &p.pose, at);
            let pulls = graph.pulls_to(at, limits().hook(true), scope.is_area(), spread, &far);
            for (hop, d) in pulls {
                let via = match d <= limits().hook(false) {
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
        for (flag, at) in beans::bugged(&soils, map) {
            if let Some(n) = on_floor(at).and_then(|s| room[s.face]) {
                traced.bugs.entry(n).or_default().insert(flag.to_owned());
            }
        }
        // A bean ride from the soil's part to each floor Link gets off its
        // leaf onto.
        let mut stops = vec![];
        for ride in beans::rides(&soils, map) {
            traced.plants.insert(ride.plant, ride.soil);
            let Some((a, ra)) = on_floor(ride.from).and_then(|a| Some((a, room[a.face]?))) else {
                continue;
            };
            let (offs, decks) = beans::offs(romfs, level, &graph, &ride)?;
            stops.extend(decks.into_iter().map(|at| beans::Stop {
                from: ra,
                plant: ride.plant,
                soil: ride.soil,
                at,
            }));
            for (b, path, landing) in offs {
                let Some(rb) = room[b].filter(|&rb| rb != ra) else {
                    continue;
                };
                entries.insert((rb, labels.part[b]));
                (sources.entry((rb, labels.part[b])).or_default()).insert(Some(ra));
                let s = traced.seen.entry((ra, rb, rooms::Via::Ride)).or_default();
                if s.count == 0 {
                    bean_rides.push((ra, rb));
                }
                s.parts.insert(labels.part[a.face]);
                s.add((path.0[1] - path.1[1]).abs(), Some(ride.plant), path, false);
                s.land(landing);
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
                    floored: false,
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
                        && c.on.iter().all(|(_, k)| k.needs == super::ALWAYS)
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
        let pays = |(h, k): &&(u64, &Kind)| k.needs != super::ALWAYS || locked.contains(h);
        let either = hand::ways_across(&crossings);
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
                s.inside.by.extend(c.tool().map(|_| either(c)));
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
        let linked: HashSet<u32> = (traced.seen.keys()).flat_map(|&(a, b, _)| [a, b]).collect();
        let hooks = silver::hooks(&level.placed, kind_at);
        // Each check: what stands between it and its room's main part.
        for check in &whole.checks {
            let placements = whole.placements(check.hash);
            let found = placements
                .iter()
                .find_map(|&h| Some((h, level.placement(h).ok()?)));
            let Some((placed, holder)) = found else {
                continue;
            };
            // A holder whose placement names no room (the Forest Temple's
            // Boss Key chest) takes the nearest floor's, as a guess. A
            // stand-in's room is its own, not the check's.
            let own = (placed == check.hash).then_some(check.room).flatten();
            let named_room = own.or_else(|| rooms_of.get(&placed).copied());
            let unnamed = named_room.is_none();
            // A shop slot over floor no link reaches (a counter) is bought from its main part.
            let in_game = named_room.map(|r| match confirmed::in_part(r, floor_at(holder)) {
                n if whole.sold(check.hash) && !linked.contains(&n) => r,
                n => n,
            });
            let Some(mut r) = in_game.or_else(|| room_within(holder, HOLDER_NEAR)) else {
                roomless.push(check.hash);
                continue;
            };
            let at = holder.pose.at;
            let skulltula = crate::pickups::SKULLTULAS.holds(check);
            let mut walled = None;
            if !floored.contains(&r) && !has_main(r) {
                // A gold skulltula on a floorless room's wall is hit from
                // the floor nearest it, whichever room that is, but past no
                // confirmed wall: the Well's east inner room's hangs a wall
                // away from the hall's middle.
                let seen = |f: usize| stands(f) && !confirmed.cuts(&[at, graph.centers[f]]);
                let near = skulltula
                    .then(|| graph.nearest_floor(at, REACH_MAX, seen))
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
            // An area's on a ladder or a climbing wall leaves its token
            // there, where Link climbs. Dungeons keep their rules.
            let shows = match floor.pops_out.contains(&check.hash) {
                true => Shows::PopsOut,
                false if area && level.climbs.iter().any(|c| c.holds(at)) => Shows::OnClimb,
                false => Shows::Hangs,
            };
            if area && hit && walled.is_none() && floor_at(holder).is_none() {
                let room_of = confirmed::split(r).0;
                r = skulltula_part(&graph, room, stands, room_of, at, shows).unwrap_or(r);
            }
            // An area's rock that is itself a check (a maze boulder) is
            // broken with its own tool from any floor beside it, a part Link
            // enters before a pocket nothing leads into.
            let itself = (area.then(|| floor.obstacles.iter().find(|(h, ..)| *h == check.hash)))
                .flatten()
                .and_then(|(h, k, solids)| {
                    let base = confirmed::split(r).0;
                    let n = floor::broken_from(&graph.centers, room, solids, (base, at), &entered)?;
                    Some((n, (*h, *k)))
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
            let by = TakenBy {
                graph: &graph,
                room,
                part: &labels.part,
                crossings: &crossings,
            };
            let taken = match (itself, by_hand) {
                (Some((_, own)), _) => Taken {
                    guess: own.1.guess,
                    why: format!("broken from the floor beside it; {}", in_front(&[own])),
                    on: vec![own],
                    needs: vec![],
                },
                (None, Some(kind)) => {
                    // A ledge with no floor of its room in reach, where a
                    // bean plant's leaf slows, is taken from the plant's soil.
                    match by.hand(kind, r, at, &|p| main(r, p), &on) {
                        Ok(taken) => taken,
                        Err(why) => match beans::taken(&stops, at, kind, &why) {
                            Some((from, taken)) => {
                                r = from;
                                taken
                            }
                            None => Taken::guess(why),
                        },
                    }
                }
                // One standing in a part closed off pays what closes it; a
                // gold skulltula is left to its token's reach.
                (None, None) => (by.stands(r, at, &|p| main(r, p), &on))
                    .filter(|_| !skulltula)
                    .unwrap_or_else(|| by.straight(nearest, at, &on)),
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
                    let (lock, kinds) = flags.lock(&name, setters, None);
                    write!(why, "; its graph waits on flag #{:08x}", lock.hash()).unwrap();
                    guess |= lock.room.is_none();
                    waits.push(format!("flag:#{:08x}", lock.hash()));
                    traced
                        .flags
                        .entry((name, map.to_owned()))
                        .or_insert((lock, kinds));
                }
            }
            let mut uses: Vec<&str> = blocking.iter().map(|(_, k)| k.needs.as_str()).collect();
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
            // A holder that breaks takes what breaks it from its room's
            // floor or from past the obstacles it pays (none other on the
            // way), or by hand from any part of its room within its reach.
            let own = |f: usize| room[f] == Some(r) && !graph.deep(graph.centers[f]);
            let past = |f: usize| own(f) && paid_only(&on(at, graph.centers[f]), &blocking);
            let floor = |f: usize| by_hand.map_or_else(|| in_r(f) || past(f), |_| own(f));
            let max = by_hand
                .and_then(|h| limits().hand(true, h))
                .unwrap_or(REACH_MAX);
            let broken = (itself.is_none() && crate::pickups::broken(&check.holder))
                .then(|| break_reach(&graph, floor, at, max, &whole.breaks, &check.holder))
                .flatten();
            if let Some(b) = &broken {
                uses.push(&b.needs);
                write!(why, "; {}", b.why).unwrap();
                guess |= b.guess;
            }
            let reach = skulltula.then(|| skulltula_reach(&graph, in_r, at, shows, &whole.kills));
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
            if let Some(high) = &high {
                why = format!("{why}; {high}");
                guess = true;
            }
            if loose && graph.deep(at) {
                uses.push(UNDER_WATER);
                why.push_str("; under deep water");
            }
            let rupee = whole.rupee(check.hash);
            let spot = rupee.and_then(|_| silver::reach(&graph, in_r, at, &hooks));
            if let Some(s) = &spot {
                uses.push(&s.needs);
                write!(why, "; {}", s.why).unwrap();
                guess |= s.guess;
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
            // An area's fetched gold skulltula is taken from each part of
            // its map its weapons reach.
            let also = match &reach {
                Some(reach) if area && blocking.is_empty() && walled.is_none() => {
                    skulltula_parts(&graph, room, stands, r, at, &reach.needs, &whole.kills)
                }
                _ => vec![],
            };
            for (part, d) in also {
                let here = traced.checks.entry(part).or_default();
                if !here.iter().any(|c| c.hash == check.hash) {
                    here.push(CheckOut {
                        hash: check.hash,
                        needs: all_of(&uses),
                        why: format!("{d:.1} m from this part's floor: its token stays there, in each one's range"),
                        guess,
                    });
                }
            }
            if let Some(rupee) = rupee {
                let to = (&mut traced.rupees, (book, scope.node.as_str()), &sources);
                silver::taken(to.0, to.1, to.2, rupee, r, (&all_of(&uses), &why, guess));
            }
            let here = traced.checks.entry(r).or_default();
            if !here.iter().any(|c| c.hash == check.hash) {
                here.push(CheckOut {
                    hash: check.hash,
                    needs: all_of(&uses),
                    why,
                    guess,
                });
            }
            // A bean leaf's deck where it slows that reaches it takes it
            // from the ride too: logic takes whichever way is open.
            let deck = (skulltula || loose)
                .then(|| {
                    let sees = |deck| beans::sees(&graph, deck, at);
                    beans::from_deck(&stops, at, skulltula, &whole.kills, sees)
                })
                .flatten();
            if let Some((part, needs, why)) = deck {
                beans::take(
                    traced.checks.entry(part).or_default(),
                    check.hash,
                    (needs, why),
                );
            }
        }
        grotto::trace(&graph, &level.placed, room, &mut traced);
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
    if every {
        scraps::fold(&mut traced, &mut auto_parts, &areas);
    }
    traced.parts = confirmed.parts();
    traced.parts.extend(auto_parts);
    let place_path = scope.place_path(&book.places);
    let (files, jumps) = scope_files(romfs, book, scope, &place_path, &numbered, traced, &placed)?;
    let floorless = numbered.difference(&floored).copied().collect();
    Ok(Derived {
        place: place_path,
        files,
        // `each` sets it: whether a scope is written is its call.
        written: false,
        faces,
        unplaced,
        floorless,
        roomless,
        exitless,
        jumps,
        warnings,
        quest_gates: gates_paid.len(),
        bean_links: bean_rides.len(),
        bean_rides: (bean_rides.into_iter())
            .map(|(a, b)| (confirmed::split(a).1, confirmed::split(b).1))
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect(),
    })
}

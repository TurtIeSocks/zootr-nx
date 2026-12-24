//! `zootr probe rooms`: a dungeon's rooms as the game's map draws them,
//! each floor's from its room mask, then a map's rooms as its navmesh
//! splits them at locked doors.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::or_dash;
use zootr_derive::map::rooms::{LOCK, Rooms};
use zootr_derive::nav::kinds;
use zootr_game::checks::xyz;
use zootr_game::known::MapName;
use zootr_game::warp;

/// Prints each room (the faces joined without a locked door) holding a
/// chest or a lock, and each locked door's two rooms.
pub(super) fn rooms(romfs: &Romfs, game: &Path, map: &MapName) -> Result<()> {
    drawn(romfs, game, map)?;
    links(romfs, game, map)?;
    doors(romfs, game, map)?;
    split(romfs, game, map)
}

/// Prints the links between the mask's rooms and each exit's room, then
/// the links test: the settled links between rooms against them.
fn links(romfs: &Romfs, game: &Path, map: &MapName) -> Result<()> {
    use zootr_derive::map::room_links::{links, score, settled};
    let Some(found) = links(romfs, game, map)? else {
        eprintln!("{map}: no links, with no drawn floors");
        return Ok(());
    };
    let rooms = zootr_seed::map::rooms::Lookup::of(romfs, game, map)?;
    // How far a link's ends stand off its rooms' painted floor.
    let off = |p, room| {
        let d = rooms.as_ref().and_then(|r| r.off(p, room, 20.0));
        d.map_or("far".to_string(), |d| format!("{d:.1}"))
    };
    for l in &found.links {
        let by = l.by.map_or(String::new(), |h| format!(" by {h}"));
        let gate = l.gate.map_or(String::new(), |g| format!(" gate {g}"));
        let (from, to, via) = (l.from, l.to, l.via.word());
        let (a, b) = (off(l.at, from), off(l.land, to));
        println!(
            "link {from:>2} -> {to:>2} {via:<5} at {} off {a}/{b}{gate}{by}",
            xyz(l.at)
        );
    }
    for (room, to) in &found.exits {
        println!("exit {room:>2} -> {to}");
    }
    let room = |p| {
        rooms
            .as_ref()?
            .near(p, zootr_derive::map::room_links::WIDEN)
    };
    let settled = settled(&zootr_logic::rules::Book::load()?, map, room);
    let score = score(&found.links, &settled);
    let line = |(from, to, via): &zootr_derive::map::room_links::Key| {
        format!("{from} -> {to} {}", via.word())
    };
    println!(
        "links test: {} of {} settled links found",
        score.found.len(),
        settled.len()
    );
    for k in &score.missing {
        println!("  missing {}", line(k));
    }
    Ok(())
}

/// Prints each door between the map's rooms, what holds it shut, and each
/// link logic has between its two rooms: `=` where it joins just what its
/// two sides stand in. Then each switch of its rooms, and where it stands.
fn doors(romfs: &Romfs, game: &Path, map: &MapName) -> Result<()> {
    let book = zootr_logic::rules::Book::load()?;
    let floors = zootr_derive::map::with_plans::floors(romfs, game)?;
    let floors = floors.get(map.get());
    let drawn = zootr_derive::map::outlines::outlines(romfs, game, map, &book, floors)?;
    let rooms = zootr_derive::nav::bounds::rooms_on(&book, map);
    println!("{} doors", drawn.doors.len());
    for d in &drawn.doors {
        let lock = (d.lock.as_ref()).map_or(String::new(), |l| format!(" lock:{l}"));
        let boss = if d.boss { " boss" } else { "" };
        println!("doorway {} {} {}{lock}{boss}", d.id, d.floor, xyz(d.at));
        let Some([a, b]) = &d.sides else {
            println!("  off the map");
            continue;
        };
        println!("  {}{} | {}{}", a.room, a.part, b.room, b.part);
        for (from, to) in [(a, b), (b, a)] {
            let leaving = rooms.iter().filter(|r| r.file.room == from.room);
            for l in leaving
                .flat_map(|r| &r.file.link)
                .filter(|l| l.to == to.room)
            {
                let (left, land) = (l.from.to_string(), l.to_part.to_string());
                let mark = if left == from.part && land == to.part {
                    "="
                } else {
                    "~"
                };
                println!(
                    "  {mark} {}{left} -> {}{land} {} {}",
                    from.room,
                    l.to,
                    l.via.word(),
                    l.needs
                );
            }
        }
    }
    let at: HashMap<u32, [f32; 3]> = (drawn.switches.iter()).map(|s| (s.hash, s.at)).collect();
    for r in &rooms {
        for f in &r.file.flag {
            let at = at.get(&f.hash).map_or("nowhere".to_owned(), |p| xyz(*p));
            println!("switch {:08x} room {} {at} {}", f.hash, r.file.room, f.name);
        }
    }
    Ok(())
}

/// Prints each floor's rooms from its mask, by size, with logic's name,
/// then the room test: each placement its data puts in a room, against
/// the room the mask holds under it, its misses listed.
fn drawn(romfs: &Romfs, game: &Path, map: &MapName) -> Result<()> {
    use zootr_seed::map::rooms as game_rooms;
    let (areas, floors) = game_rooms::drawn(romfs, game)?;
    let Some(area) = (areas.iter()).find(|a| a.maps[0].as_deref() == Some(map.get())) else {
        println!("{map}: no drawn floors");
        return Ok(());
    };
    let Some(frame) = area.frame else {
        println!("{map}: no frame");
        return Ok(());
    };
    let only = BTreeMap::from([(area.pictures[0].clone(), floors[&area.pictures[0]].clone())]);
    let masks = game_rooms::masks(romfs, game, &only)?;
    let masks = masks.get(&area.pictures[0]).cloned().unwrap_or_default();
    let mut named = game_rooms::rooms(romfs, game, &areas, &only)?;
    let named = named.remove(&area.pictures[0]).unwrap_or_default();
    for (label, mask) in &masks {
        let sizes = mask.sizes();
        println!("{label}:");
        for r in &named[label] {
            let name = r.name.as_deref().unwrap_or("-");
            let [x, z] = r.label;
            println!(
                "  room {:>2} {:>7} px  at {x:.1},{z:.1}  {name}",
                r.room, sizes[&r.room]
            );
        }
    }
    let heights = zootr_seed::map::pins::dungeon_floors(romfs, game)?;
    let Some(heights) = heights.get(map.get()) else {
        eprintln!("{map}: no room test, with no floor heights");
        return Ok(());
    };
    let landed = game_rooms::landings(romfs, map, frame, &masks, heights)?;
    let hits = landed.iter().filter(|l| l.lands()).count();
    println!("room test: {hits} of {} land in their room", landed.len());
    for l in landed.iter().filter(|l| !l.lands()) {
        let found = l.found.map_or("none".into(), |r| r.to_string());
        println!(
            "  miss {} {} room {} on {}: {found}",
            l.name, l.hash, l.room, l.floor
        );
    }
    Ok(())
}

/// The navmesh's rooms: see [`rooms`].
fn split(romfs: &Romfs, game: &Path, map: &MapName) -> Result<()> {
    let level = Rooms::load(romfs, game, map)?;
    let placed = &level.placed;
    let (graph, locked, roots) = level.split();
    let room = |at: [f32; 3]| graph.locate(at).map(|s| roots[s.face]);
    for p in placed {
        if !kinds::is_chest(&p.name) && !p.name.contains(LOCK) {
            continue;
        }
        let r = room(p.pose.at).map_or("off".into(), |r| r.to_string());
        let hash = or_dash(p.hash);
        println!("{r} {} {hash} {}", p.name, xyz(p.pose.at));
    }
    let rooms: BTreeSet<usize> = roots.iter().copied().collect();
    println!("{} rooms, {} locked doors", rooms.len(), locked.len());
    for door in placed
        .iter()
        .filter(|p| p.hash.is_some_and(|h| locked.contains(&h)))
    {
        let ahead = warp::landing_at(&door.pose, warp::Side::Front, 1.0);
        let behind = warp::landing_at(&door.pose, warp::Side::Back, 1.0);
        let (a, b) = (room(ahead), room(behind));
        println!(
            "door {} {}: {a:?} | {b:?}",
            door.hash.unwrap_or(0),
            xyz(door.pose.at)
        );
    }
    Ok(())
}

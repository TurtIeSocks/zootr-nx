//! `zootr probe parts`: a map's parts as the Rooms layer draws them, and
//! how many are left once parts joined both ways with no need merge.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, ensure};
use ounce_romfs::Romfs;

use zootr_derive::map::outlines::{RoomShape, outlines};
use zootr_derive::map::with_plans;
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::known::MapName;
use zootr_logic::area_volumes::footprint;
use zootr_logic::rules::rooms::room_part;
use zootr_logic::rules::{ALWAYS, Book};

use super::outline::{Piece, drawn};

/// Each group of `parts` that reach each other by links needing nothing.
fn merged(parts: &BTreeSet<String>, free: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    let reach = |from: &String| {
        let mut seen = BTreeSet::from([from.clone()]);
        let mut todo = vec![from.clone()];
        while let Some(p) = todo.pop() {
            for q in free.get(&p).into_iter().flatten() {
                if seen.insert(q.clone()) {
                    todo.push(q.clone());
                }
            }
        }
        seen
    };
    let all: BTreeMap<&String, BTreeSet<String>> = parts.iter().map(|p| (p, reach(p))).collect();
    let mut done = BTreeSet::new();
    let mut out = vec![];
    for p in parts {
        if done.contains(p) {
            continue;
        }
        let group: Vec<String> = (all[p].iter())
            .filter(|q| all.get(q).is_some_and(|r| r.contains(p)))
            .cloned()
            .collect();
        done.extend(group.iter().cloned());
        out.push(group);
    }
    out
}

/// A shape's floor, in m².
fn m2(shape: &RoomShape) -> f32 {
    shape.rings.iter().map(|r| footprint(r)).sum()
}

/// The outline round the parts `picked` of `shapes`, by the names
/// [`parts`] prints (`2b`), as `zootr logic zone` reads it.
fn outline(shapes: &[RoomShape], picked: &[String]) -> Result<serde_json::Value> {
    let (mut ours, mut rest) = (vec![], vec![]);
    let mut found = BTreeSet::new();
    for s in shapes {
        let name = room_part(s.room, s.part.parse()?);
        let piece = Piece {
            rings: &s.rings,
            label: s.label,
            area: m2(s),
            floor: s.floor.as_deref(),
        };
        match picked.contains(&name) {
            true => ours.push(piece),
            false => rest.push(piece),
        }
        found.insert(name);
    }
    for p in picked {
        ensure!(found.contains(p), "the map has no part {p}");
    }
    drawn(&ours, &rest)
}

/// Prints `map`'s parts (floor, label point, area, rings), then its links
/// by need, then the groups left once every two parts that reach each
/// other with no need merge. With `rings`, only the outline round those
/// parts, as JSON.
pub(super) fn parts(romfs: &Romfs, map: &MapName, rings: &[String]) -> Result<()> {
    let book = Book::load()?;
    let floors = with_plans::floors(romfs)?;
    let drawn = outlines(romfs, map, &book, floors.get(map.get()))?;
    if !rings.is_empty() {
        println!("{}", outline(&drawn.shapes, rings)?);
        return Ok(());
    }
    let mut parts = BTreeSet::new();
    let mut small = 0;
    for s in &drawn.shapes {
        let m2 = m2(s);
        let name = room_part(s.room, s.part.parse()?);
        small += usize::from(m2 < 25.0);
        println!(
            "part {name} floor {} at {:.0},{:.0},{:.0} {:.0} m² {} rings",
            s.floor.as_deref().unwrap_or("-"),
            s.label[0],
            s.label[1],
            s.label[2],
            m2,
            s.rings.len()
        );
        parts.insert(name);
    }
    let mut free: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut needs: BTreeMap<String, usize> = BTreeMap::new();
    for room in rooms_on(&book, map) {
        for l in &room.file.link {
            let (a, b) = (
                room_part(room.file.room, l.from),
                room_part(l.to, l.to_part),
            );
            *needs.entry(l.needs.clone()).or_default() += 1;
            parts.extend([a.clone(), b.clone()]);
            if l.needs == ALWAYS {
                free.entry(a).or_default().insert(b);
            }
        }
    }
    println!("links by need:");
    let mut by: Vec<_> = needs.into_iter().collect();
    by.sort_by_key(|b| std::cmp::Reverse(b.1));
    for (need, n) in by {
        println!("  {n:4} {need}");
    }
    let groups = merged(&parts, &free);
    let joined: Vec<String> = (groups.iter())
        .filter(|g| g.len() > 1)
        .map(|g| g.join("+"))
        .collect();
    println!(
        "{} shapes ({small} under 25 m²), {} parts, {} once parts joined both ways by `always` merge",
        drawn.shapes.len(),
        parts.len(),
        groups.len()
    );
    println!("merged: {}", joined.join(" "));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part of room 2 over a box `side` wide.
    fn shape(part: &str, side: f32) -> RoomShape {
        RoomShape {
            room: 2,
            part: part.into(),
            floor: None,
            rings: vec![vec![[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]]],
            label: [side / 2.0, 7.0, side / 2.0],
            drawn: false,
        }
    }

    /// The parts are picked by the names the probe prints, room and key.
    #[test]
    fn parts_are_named_by_room_and_key() {
        let shapes = [shape("b", 10.0), shape("c", 4.0)];
        let out = outline(&shapes, &["2c".into()]).unwrap();
        assert_eq!(out["at"], serde_json::json!([2.0, 7.0, 2.0]));
        let err = outline(&shapes, &["2z".into()]).unwrap_err();
        assert!(err.to_string().contains("no part 2z"), "{err}");
    }
}

//! `zootr probe parts`: a map's parts as the Rooms layer draws them, and
//! how many are left once parts joined both ways with no need merge.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_derive::map::{outlines::outlines, with_plans};
use zootr_derive::nav::bounds::rooms_on;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::room_part;

/// A ring's flat area, in m².
fn area(ring: &[[f32; 2]]) -> f32 {
    let n = ring.len();
    let twice: f32 = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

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

/// Prints `map`'s parts (floor, label point, area, rings), then its links
/// by need, then the groups left once every two parts that reach each
/// other with no need merge.
pub(super) fn parts(romfs: &Romfs, game: &Path, map: &str) -> Result<()> {
    let book = Book::load()?;
    let floors = with_plans::floors(romfs, game)?;
    let drawn = outlines(romfs, game, map, &book, floors.get(map))?;
    let mut parts = BTreeSet::new();
    let mut small = 0;
    for s in &drawn.shapes {
        let m2: f32 = s.rings.iter().map(|r| area(r)).sum();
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
            if l.needs == "always" {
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

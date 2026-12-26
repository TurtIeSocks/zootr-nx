//! Outlining a zone (hand-owned places spec, C4): its outline and floor
//! go on its `[[part]]`, then its room's checks, switches and exits are
//! sorted by where the map's data says they stand.

use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::{Edits, Origin, Undo, drawn, load, save, zone_at};
use crate::rules::rooms::{Key, MAIN, Point, part_of};
use crate::rules::set::quote;
use crate::shape::{Rings, a_point_in, encloses};

/// One of a room's entries an outline sorts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thing {
    Check(u64),
    /// A switch, with where its file says it's set.
    Switch(u32, Option<[f32; 3]>),
    Exit(u32),
}

/// Where an entry stands: x and z in the map's metres, and its floor's
/// label (none on a map with one floor, where every floor matches).
pub struct Stands {
    pub at: [f32; 2],
    pub floor: Option<String>,
}

/// A zone's outline as drawn.
pub struct Outline {
    /// A ring round each stretch of it and each hole, by corners, x and z.
    pub rings: Rings,
    /// The label of the floor it's drawn on (`B1`).
    pub floor: String,
    /// The ground's height there, when the map knows it: where the zone's
    /// spot moves when it lies outside the outline.
    pub ground: Option<f32>,
}

/// What a save of an outline moved.
pub struct Sorted {
    /// The entries that joined the zone.
    pub joined: Vec<Thing>,
    /// The zone's that went back to the room.
    pub left: Vec<Thing>,
    /// The entries with no position, left where they were.
    pub unplaced: Vec<String>,
    /// Puts the files back.
    pub undo: Undo,
}

/// Stores `outline` on zone `key` of the room at `leaf`, then sorts the
/// room's entries: each `stands` places on the outline's floor and inside
/// it joins the zone, each of the zone's outside it goes back to the
/// room. The zone's spot moves inside when it lies outside.
pub fn outline_zone(
    dir: &Path,
    leaf: &str,
    key: Key,
    outline: &Outline,
    stands: impl Fn(Thing) -> Option<Stands>,
) -> Result<Sorted> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    ensure!(key != MAIN, "the room itself isn't a zone");
    let part = (room.file.part.iter())
        .find(|p| p.key == key)
        .with_context(|| format!("{leaf} has no zone {key}"))?;
    let near = |n: f32| (n * 100.0).round() / 100.0;
    let rings: Rings = (outline.rings.iter())
        .map(|r| r.iter().map(|p| p.map(near)).collect())
        .collect();
    let closed = !rings.is_empty() && rings.iter().all(|r| r.len() >= 3);
    ensure!(closed, "an outline has three corners at least");
    let [x, y, z] = part.at.0;
    let at = match encloses(&rings, [x, z]) {
        true => None,
        false => {
            let [x, z] = a_point_in(&rings).context("no point inside the outline")?;
            Some(Point([x, outline.ground.unwrap_or(y), z]))
        }
    };
    let mut edits = Edits::default();
    let mut fields = vec![
        ("outline", written(&rings)),
        ("floor", quote(&outline.floor)),
    ];
    fields.extend(at.map(|at| ("at", quote(&at.to_string()))));
    edits.change(&part.origin, "[[part]]", fields, vec![]);
    let f = &room.file;
    let entries = (f.check.iter())
        .map(|c| {
            (
                Thing::Check(c.hash),
                c.part,
                &c.origin,
                "[[check]]",
                &c.name,
            )
        })
        .chain((f.flag.iter()).map(|s| {
            (
                Thing::Switch(s.hash, s.at.map(|a| a.0)),
                s.part,
                &s.origin,
                "[[flag]]",
                &s.name,
            )
        }))
        .chain(
            (f.exit.iter()).map(|e| (Thing::Exit(e.hash), e.part, &e.origin, "[[exit]]", &e.name)),
        );
    let (mut joined, mut left, mut unplaced) = (vec![], vec![], vec![]);
    let mut put = |o: &Origin, table: &'static str, to: Key| -> Result<()> {
        let (fields, drop) = zone_at(&book, room, o, to, at)?;
        edits.change(o, table, fields, drop);
        Ok(())
    };
    for (thing, part, origin, table, name) in entries {
        let Some(s) = stands(thing) else {
            unplaced.push(name.clone());
            continue;
        };
        let on_floor = s.floor.as_ref().is_none_or(|f| *f == outline.floor);
        match (on_floor && encloses(&rings, s.at), part_of(part) == key) {
            (true, false) => {
                put(origin, table, key)?;
                joined.push(thing);
            }
            (false, true) => {
                put(origin, table, MAIN)?;
                left.push(thing);
            }
            _ => {}
        }
    }
    let after = edits.apply(files.clone())?;
    save(dir, &files, &after)?;
    Ok(Sorted {
        joined,
        left,
        unplaced,
        undo: Undo {
            before: files,
            after,
        },
    })
}

/// An outline as a file writes it.
fn written(rings: &Rings) -> String {
    let list = |each: Vec<String>| format!("[{}]", each.join(", "));
    let corner = |[x, z]: &[f32; 2]| format!("[{x:?}, {z:?}]");
    let ring = |r: &Vec<[f32; 2]>| list(r.iter().map(corner).collect());
    list(rings.iter().map(ring).collect())
}

#[cfg(test)]
mod tests {
    use super::super::tests::deku;
    use super::*;
    use crate::rules::Book;
    use crate::rules::rooms::edit::room_at;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{Point, draw::add_zone};

    /// A check inside the outline joins the zone and one outside stays;
    /// redrawn away from it, it goes back to the room, and an entry with
    /// no position is named and left alone.
    #[test]
    fn an_outline_sorts_its_rooms_entries_both_ways() {
        needs_names!();
        let dir = deku_scratch("draw-outline", &[]);
        let book = Book::load_from(&dir).unwrap();
        let lobby = deku(&book, 0);
        let room = room_at(&book, &lobby).unwrap();
        let mut loose = (room.file.check.iter()).filter(|c| c.part.is_none());
        let (a, b) = (loose.next().unwrap().hash, loose.next().unwrap().hash);
        let key = add_zone(&dir, &lobby, "Fake Ledge", Point([50.0, 3.0, 50.0])).unwrap();
        let stands = |t: Thing| match t {
            Thing::Check(h) if h == a => Some(Stands {
                at: [1.0, 1.0],
                floor: Some("1F".into()),
            }),
            Thing::Check(_) => Some(Stands {
                at: [1.0, 1.0],
                floor: Some("2F".into()),
            }),
            _ => None,
        };
        let square = |far: f32| Outline {
            rings: vec![vec![
                [far, far],
                [far + 2.0, far],
                [far + 2.0, far + 2.0],
                [far, far + 2.0],
            ]],
            floor: "1F".into(),
            ground: Some(7.0),
        };
        let sorted = outline_zone(&dir, &lobby, key, &square(0.0), stands).unwrap();
        assert_eq!(sorted.joined, [Thing::Check(a)]);
        assert!(sorted.left.is_empty());
        assert!(!sorted.unplaced.is_empty(), "its switches and exits");
        let part_of = |dir: &Path, hash: u64| {
            let book = Book::load_from(dir).unwrap();
            let room = room_at(&book, &lobby).unwrap();
            room.file
                .check
                .iter()
                .find(|c| c.hash == hash)
                .unwrap()
                .part
        };
        assert_eq!((part_of(&dir, a), part_of(&dir, b)), (Some(key), None));
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &lobby).unwrap();
        let p = room.file.part.iter().find(|p| p.key == key).unwrap();
        assert_eq!(p.floor.as_deref(), Some("1F"));
        assert_eq!(p.outline, square(0.0).rings);
        assert_eq!(p.at.0, [1.0, 7.0, 1.0], "its spot moved inside");
        let sorted = outline_zone(&dir, &lobby, key, &square(10.0), stands).unwrap();
        assert!(sorted.joined.is_empty());
        assert_eq!(sorted.left, [Thing::Check(a)]);
        assert_eq!(part_of(&dir, a), None);
        sorted.undo.put_back(&dir).unwrap();
        assert_eq!(part_of(&dir, a), Some(key), "undone, it's in the zone");
    }
}

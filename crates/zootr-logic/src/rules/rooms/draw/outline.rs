//! Outlining a zone (hand-owned places spec, C4): its outline and floor
//! go on its `[[part]]`, then its room's checks, switches and exits are
//! sorted by where the map's data says they stand.

use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::{Edits, Origin, drawn, load, place, save, zone_at};
use crate::rules::rooms::{Key, MAIN, Point, RoomFile, part_of};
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

impl Stands {
    /// Whether it stands inside `rings`, drawn on `floor`.
    fn inside(&self, rings: &Rings, floor: &str) -> bool {
        self.floor.as_ref().is_none_or(|f| f == floor) && encloses(rings, self.at)
    }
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

/// Whether an entry standing at `s` is in zone `part` of `file` by hand and
/// not by an outline: in a grotto, whose place on the map is only its hole,
/// or in a zone whose outline as saved doesn't hold it, like the water
/// under a bridge that's a zone of its own.
fn placed_by_hand(file: &RoomFile, part: Key, s: &Stands) -> bool {
    let zone = file.part.iter().find(|p| p.key == part);
    let outside = zone.is_some_and(|p| {
        let floor = p.floor.as_deref().unwrap_or_default();
        !p.outline.is_empty() && !s.inside(&p.outline, floor)
    });
    outside || file.grotto.iter().any(|g| g.parts.contains(&part))
}

/// What a save of an outline moved.
pub struct Sorted {
    /// The entries that joined the zone.
    pub joined: Vec<Thing>,
    /// The zone's that went back to the room.
    pub left: Vec<Thing>,
    /// The entries with no position, left where they were.
    pub unplaced: Vec<String>,
}

/// Stores `outline` on zone `key` of the room at `leaf`, then sorts the
/// room's entries: each `stands` places on the outline's floor and inside
/// it joins the zone, each of the zone's outside it goes back to the
/// room. One that wasn't put in its zone by an outline ([`placed_by_hand`])
/// stays there. The zone's spot moves inside when it lies outside.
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
    place::follow(&mut edits, &book, room, key, (&part.outline, &rings));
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
        if placed_by_hand(&room.file, part_of(part), &s) {
            continue;
        }
        match (s.inside(&rings, &outline.floor), part_of(part) == key) {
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
    use crate::rules::rooms::draw::{Rule, add_zone, set_check};
    use crate::rules::rooms::edit::room_at;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{Check, Point};
    use oot_api::Area;

    /// A square two metres wide on 1F, from `far` on both axes.
    fn square(far: f32) -> Outline {
        let end = far + 2.0;
        Outline {
            rings: vec![vec![[far, far], [end, far], [end, end], [far, end]]],
            floor: "1F".into(),
            ground: Some(7.0),
        }
    }

    /// The zone check `hash` of the room at `leaf` is in.
    fn zone_of(dir: &Path, leaf: &str, hash: u64) -> Option<Key> {
        let book = Book::load_from(dir).unwrap();
        let room = room_at(&book, leaf).unwrap();
        room.file.check(hash, None).unwrap().part
    }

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
        let sorted = outline_zone(&dir, &lobby, key, &square(0.0), stands).unwrap();
        assert_eq!(sorted.joined, [Thing::Check(a)]);
        assert!(sorted.left.is_empty());
        assert!(!sorted.unplaced.is_empty(), "its switches and exits");
        assert_eq!(
            (zone_of(&dir, &lobby, a), zone_of(&dir, &lobby, b)),
            (Some(key), None)
        );
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &lobby).unwrap();
        let p = room.file.part.iter().find(|p| p.key == key).unwrap();
        assert_eq!(p.floor.as_deref(), Some("1F"));
        assert_eq!(p.outline, square(0.0).rings);
        assert_eq!(p.at.0, [1.0, 7.0, 1.0], "its spot moved inside");
        let sorted = outline_zone(&dir, &lobby, key, &square(10.0), stands).unwrap();
        assert!(sorted.joined.is_empty());
        assert_eq!(sorted.left, [Thing::Check(a)]);
        assert_eq!(zone_of(&dir, &lobby, a), None);
    }

    /// A check put by hand in a zone whose outline doesn't hold it, like a
    /// rupee in the water under a bridge, stays there when the zone over it
    /// is outlined and when its own is outlined again.
    #[test]
    fn an_outline_leaves_what_was_put_in_a_zone_by_hand() {
        needs_names!();
        let dir = deku_scratch("draw-outline-hand", &[]);
        let book = Book::load_from(&dir).unwrap();
        let lobby = deku(&book, 0);
        let room = room_at(&book, &lobby).unwrap();
        let c = room.file.check.iter().find(|c| c.part.is_none()).unwrap();
        let zone = |name| add_zone(&dir, &lobby, name, Point([50.0, 3.0, 50.0])).unwrap();
        let (water, bridge) = (zone("Fake Water"), zone("Fake Bridge"));
        let stands = |t: Thing| {
            (t == Thing::Check(c.hash)).then(|| Stands {
                at: [1.0, 1.0],
                floor: Some("1F".into()),
            })
        };
        let outline = |key, far| outline_zone(&dir, &lobby, key, &square(far), stands).unwrap();
        outline(water, 10.0);
        set_check(&dir, &lobby, c.hash, MAIN, &Rule::Kind, water).unwrap();
        for (key, far) in [(bridge, 0.0), (water, 20.0)] {
            let sorted = outline(key, far);
            assert!(sorted.joined.is_empty() && sorted.left.is_empty());
            assert_eq!(zone_of(&dir, &lobby, c.hash), Some(water));
        }
    }

    /// A check in a grotto stays there: its spot on the map is the hole's.
    #[test]
    fn an_outline_leaves_a_grottos_checks() {
        needs_names!();
        let dir = deku_scratch("draw-outline-grotto", &[Area::DeathMountainTrail]);
        let book = Book::load_from(&dir).unwrap();
        let (room, c) = (book.rooms.iter())
            .filter(|r| r.drawn)
            .find_map(|r| {
                let inside = |c: &&Check| {
                    let part = part_of(c.part);
                    r.file.grotto.iter().any(|g| g.parts.contains(&part))
                };
                Some((r, r.file.check.iter().find(inside)?))
            })
            .unwrap();
        let key = add_zone(&dir, &room.leaf, "Fake Ledge", Point([1.0, 3.0, 1.0])).unwrap();
        let stands = |_| {
            Some(Stands {
                at: [1.0, 1.0],
                floor: None,
            })
        };
        let sorted = outline_zone(&dir, &room.leaf, key, &square(0.0), stands).unwrap();
        assert!(!sorted.joined.contains(&Thing::Check(c.hash)));
        assert_eq!(zone_of(&dir, &room.leaf, c.hash), c.part);
    }
}

//! A house as two doors (total entrance spec, stage 5): its door leaves
//! from the field part before it, asking what its link asks (its lock, its
//! shop's hours), and lands in the house's part, and the way out leaves
//! from that part and lands outside ([`super::made`]). The house's part is
//! the one its room file calls `inside-` and its id.

use std::collections::{BTreeMap, BTreeSet};

use ounce_formats::vec3::flat;

use crate::entrances::{self, Kind, Role, interiors, interiors::INTERIORS};
use crate::known::MapName;
use crate::rules::rooms::{Link, Room, Via, spot};

use super::Part;
use super::made::Made;

/// Each link of a map's rooms, with the parts it joins.
type Joined<'a> = Vec<((Part, Part), &'a Link)>;

/// A house among a map's parts.
struct House<'a> {
    site: usize,
    /// The part its main door opens into.
    room: Part,
    /// The part before that door.
    field: Part,
    door: &'a Link,
    /// Every part outside it that `field` leads on to.
    out: BTreeSet<Part>,
    /// Every part inside it, `room` too.
    parts: BTreeSet<Part>,
}

/// The houses of map `node`'s live rooms. One whose part the files don't
/// have is left out, and logic leads its door nowhere.
pub(super) fn find(node: &str, rooms: &[&Room]) -> Vec<Made> {
    let links = joined(rooms);
    // Every link between the two, its second door's too: Link takes a
    // moved house's doors, never its old walls.
    let crossing = |from: &BTreeSet<Part>, to: &BTreeSet<Part>| {
        let ends = links.iter().map(|(ends, _)| *ends);
        ends.filter(|(f, t)| from.contains(f) && to.contains(t))
            .collect()
    };
    (houses(node, rooms, &links).into_iter())
        .map(|h| Made {
            into: Kind::Interior(Role::Into(h.site)),
            field: h.field,
            room: h.room,
            cover: h.door.expr.clone(),
            ins: crossing(&h.out, &h.parts),
            outs: crossing(&h.parts, &h.out),
        })
        .collect()
}

/// Each part inside a house of map `node`, with the one its door opens
/// into.
pub(crate) fn insides(node: &str, rooms: &[&Room]) -> BTreeMap<Part, Part> {
    (houses(node, rooms, &joined(rooms)).into_iter())
        .flat_map(|h| h.parts.into_iter().map(move |part| (part, h.room)))
        .collect()
}

/// Each link of `rooms`, with the parts it joins.
fn joined<'a>(rooms: &[&'a Room]) -> Joined<'a> {
    (rooms.iter())
        .flat_map(|r| r.file.link.iter().map(move |l| (r.file.room, l)))
        .map(|(room, l)| (((room, l.from), (l.to, l.to_part)), l))
        .collect()
}

fn houses<'a>(node: &str, rooms: &[&Room], links: &Joined<'a>) -> Vec<House<'a>> {
    let map = MapName::of(node);
    (here(node).filter(|&site| interiors::in_map(site, &map)))
        .filter_map(|site| {
            let room = inside(site, rooms)?;
            let doors = || {
                let doors = links.iter().filter(|(_, l)| l.via == Via::Door);
                doors.filter(|((_, to), _)| *to == room)
            };
            // A door between two rooms of a house asks for nothing, so of
            // several the one that asks leads in from outside.
            let asks = |l: &Link| l.needs != "always";
            let ((field, _), door) = (doors().find(|(_, l)| asks(l))).or_else(|| doors().next())?;
            let out = past(*field, links, &|part| part == room);
            let mut parts = past(room, links, &|part| out.contains(&part));
            parts.extend(named(site, rooms).map(|(part, _)| part));
            Some(House {
                site,
                room,
                field: *field,
                door,
                out,
                parts,
            })
        })
        .collect()
}

/// The keys of the spots outside the doors of the houses map `node` lacks:
/// where the age without the house lands, out in the map's own part.
pub(super) fn outside(node: &str) -> impl Iterator<Item = u32> {
    let map = MapName::of(node);
    (here(node).filter(move |&site| !interiors::in_map(site, &map)))
        .map(move |site| spot(node, interiors::name(Role::Into(site))))
}

/// The houses of `node`'s area, by index in [`INTERIORS`].
fn here(node: &str) -> impl Iterator<Item = usize> {
    let area = entrances::folder(node);
    (0..INTERIORS.len()).filter(move |&i| entrances::folder(INTERIORS[i].map) == area)
}

/// The parts of `rooms` named for house `site`, each with where it is.
fn named(site: usize, rooms: &[&Room]) -> impl Iterator<Item = (Part, [f32; 3])> {
    let region = format!("inside-{}", INTERIORS[site].id);
    (rooms.iter())
        .flat_map(|r| r.file.part.iter().map(move |p| (r.file.room, p)))
        .filter(move |(_, p)| p.region.as_ref() == Some(&region))
        .map(|(room, p)| ((room, p.key), p.at.0))
}

/// House `site`'s part in `rooms`: of several by its name, as the child's
/// potion shop has behind each door, the one nearest its main door.
fn inside(site: usize, rooms: &[&Room]) -> Option<Part> {
    let door = INTERIORS[site].at();
    let across = |p: [f32; 3]| flat(p, door);
    named(site, rooms)
        .min_by(|(_, a), (_, b)| across(*a).total_cmp(&across(*b)))
        .map(|(part, _)| part)
}

/// `from` and every part its `links` lead on to, whatever they ask, never
/// into one that is `shut`.
fn past(from: Part, links: &Joined, shut: &dyn Fn(Part) -> bool) -> BTreeSet<Part> {
    let mut seen = BTreeSet::from([from]);
    let mut left = vec![from];
    while let Some(part) = left.pop() {
        for ((_, to), _) in links.iter().filter(|((f, _), _)| *f == part) {
            if !shut(*to) && seen.insert(*to) {
                left.push(*to);
            }
        }
    }
    seen
}

#[cfg(test)]
mod tests {

    use super::super::live_maps as maps;
    use super::*;

    use crate::rules::Book;

    /// Every house stands behind its door in each of its maps, and no two
    /// take one part.
    #[test]
    fn each_house_has_a_part_behind_its_door_in_each_of_its_maps() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let mut missing = Vec::new();
        for (node, rooms) in maps(book) {
            let map = MapName::of(node);
            let houses = find(node, &rooms);
            let parts: BTreeSet<Part> = houses.iter().map(|h| h.room).collect();
            assert_eq!(parts.len(), houses.len(), "{node}: two houses, one part");
            for site in here(node).filter(|&i| interiors::in_map(i, &map)) {
                if !houses
                    .iter()
                    .any(|h| h.into == Kind::Interior(Role::Into(site)))
                {
                    missing.push(format!("{node} {}", INTERIORS[site].id));
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// Nothing but a door joins a house to its map. A moved house drops
    /// every link between the two, so any other is a wall derive's floor
    /// leaks through, or a way that starts on the wrong side of one.
    #[test]
    fn a_house_is_joined_to_its_map_only_by_doors() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let mut others = Vec::new();
        for (node, rooms) in maps(book) {
            for house in find(node, &rooms) {
                for (room, link) in rooms
                    .iter()
                    .flat_map(|r| r.file.link.iter().map(|l| (r.file.room, l)))
                    .filter(|(_, l)| l.via != Via::Door)
                {
                    let ends = ((room, link.from), (link.to, link.to_part));
                    if house.ins.contains(&ends) || house.outs.contains(&ends) {
                        others.push(format!("{node} {:?}: {}", house.into, link.why));
                    }
                }
            }
        }
        assert!(others.is_empty(), "{others:#?}");
    }
}

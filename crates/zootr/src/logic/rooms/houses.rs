//! A house as two doors (total entrance spec, stage 5): its door leaves
//! from the field part before it, asking what its link asks (its lock, its
//! shop's hours), and lands in the house's part, and the way out leaves
//! from that part and lands outside ([`super::made`]). The house's part is
//! the one its room file calls `inside-` and its id.

use std::collections::BTreeSet;

use crate::entrances::{self, Kind, Role, interiors, interiors::INTERIORS};
use crate::rules::rooms::{Link, Room, Via, spot};

use super::Part;
use super::made::Made;

/// Each link of a map's rooms, with the parts it joins.
type Joined<'a> = Vec<((Part, Part), &'a Link)>;

/// The houses of map `node`'s live rooms. One whose part the files don't
/// have is left out, and logic leads its door nowhere.
pub(super) fn find(node: &str, rooms: &[&Room]) -> Vec<Made> {
    let links: Joined = (rooms.iter())
        .flat_map(|r| r.file.link.iter().map(move |l| (r.file.room, l)))
        .map(|(room, l)| (((room, l.from), (l.to, l.to_part)), l))
        .collect();
    (here(node).filter(|&site| interiors::in_map(site, node)))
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
            let out = past(*field, &links, &|part| part == room);
            let mut house = past(room, &links, &|part| out.contains(&part));
            house.extend(named(site, rooms).map(|(part, _)| part));
            // Every link between the two, its second door's too: Link
            // takes a moved house's doors, never its old walls.
            let crossing = |from: &BTreeSet<Part>, to: &BTreeSet<Part>| {
                let ends = links.iter().map(|(ends, _)| *ends);
                ends.filter(|(f, t)| from.contains(f) && to.contains(t))
                    .collect()
            };
            Some(Made {
                into: Kind::Interior(Role::Into(site)),
                field: *field,
                room,
                cover: door.expr.clone(),
                ins: crossing(&out, &house),
                outs: crossing(&house, &out),
            })
        })
        .collect()
}

/// The keys of the spots outside the doors of the houses map `node` lacks:
/// where the age without the house lands, out in the map's own part.
pub(super) fn outside(node: &str) -> impl Iterator<Item = u32> {
    (here(node).filter(move |&site| !interiors::in_map(site, node)))
        .map(move |site| spot(node, interiors::name(Role::Into(site))))
}

/// The houses of `node`'s folder, by index in [`INTERIORS`].
fn here(node: &str) -> impl Iterator<Item = usize> {
    let folder = entrances::folder(node);
    (0..INTERIORS.len()).filter(move |&i| interiors::folder_of(Role::Into(i)) == folder)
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
    let across = |p: [f32; 3]| (p[0] - door[0]).hypot(p[2] - door[2]);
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
    use std::collections::BTreeMap;

    use oot_api::Check;

    use super::*;
    use crate::door_keys;
    use crate::known::{Name, map};
    use crate::logic::World;
    use crate::rules::vocab::{Beat, Item};
    use crate::rules::{Book, Have};
    use crate::settings::{NewGame, Setting, Settings};
    use crate::world::Era;

    /// Each live map's rooms, by node.
    fn maps(book: &Book) -> BTreeMap<&str, Vec<&Room>> {
        let mut out: BTreeMap<&str, Vec<&Room>> = BTreeMap::new();
        for room in book.rooms.iter().filter(|r| r.live) {
            out.entry(room.node.as_str()).or_default().push(room);
        }
        out
    }

    /// Every house stands behind its door in each of its maps, and no two
    /// take one part.
    #[test]
    fn each_house_has_a_part_behind_its_door_in_each_of_its_maps() {
        needs_names!();
        let book = Book::load().unwrap();
        let mut missing = Vec::new();
        for (node, rooms) in maps(&book) {
            let houses = find(node, &rooms);
            let parts: BTreeSet<Part> = houses.iter().map(|h| h.room).collect();
            assert_eq!(parts.len(), houses.len(), "{node}: two houses, one part");
            for site in here(node).filter(|&i| interiors::in_map(i, node)) {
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

    /// Each way into or out of a house besides its door, reviewed: a moved
    /// house drops them, so a new one here is a door or a wall to look at.
    /// The child's potion shop has a back door he only leaves by, and the
    /// lab's hookshot and the guard house's drop are links the files start
    /// indoors that Link takes outside.
    #[test]
    fn a_house_is_joined_to_its_map_only_by_its_door() {
        needs_names!();
        let book = Book::load().unwrap();
        let mut others = BTreeSet::new();
        for (node, rooms) in maps(&book) {
            for house in find(node, &rooms) {
                let Kind::Interior(way) = house.into else {
                    continue;
                };
                let id = INTERIORS[way.dungeon()].id;
                let doors = [(house.field, house.room), (house.room, house.field)];
                for (goes, links) in [("in", &house.ins), ("out", &house.outs)] {
                    if links.iter().any(|link| !doors.contains(link)) {
                        others.insert((node, id, goes));
                    }
                }
            }
        }
        let known = [
            (map::HYRULE_FIELD_ADULT.get(), "hylia-lab", "out"),
            (
                map::KAKARIKO_VILLAGE_CHILD.get(),
                "kakariko-potion-shop",
                "in",
            ),
            (
                map::KAKARIKO_VILLAGE_CHILD.get(),
                "kakariko-potion-shop",
                "out",
            ),
            (map::MARKET_ADULT.get(), "guard-house", "out"),
        ];
        assert_eq!(others, BTreeSet::from(known));
    }

    /// The world with rooms `a` and `b` swapped, each its door's id and its
    /// way out's, and the overworld's doors `locked`.
    fn swapped([a, b]: [[&str; 2]; 2], locked: bool) -> Option<World> {
        let romfs = crate::game::dev_dump()?;
        let table = crate::entrances::Table::read(&romfs).unwrap();
        let led = [(a[0], b[0]), (b[1], a[1]), (b[0], a[0]), (a[1], b[1])];
        let settings = Settings::from([(Setting::LockOverworldDoors, locked.into())]);
        let new_game = NewGame {
            interior_entrances: true,
            entrances: crate::entrances::Entrances::led(&table, &led),
            ..NewGame::from_settings(&settings, &[]).unwrap()
        };
        let checks = crate::roster::dealt(&romfs, &new_game).unwrap();
        let ctx = crate::rules::Ctx::new(&new_game);
        Some(World::build(&romfs, &Book::load().unwrap(), &ctx, &checks).unwrap())
    }

    /// Whether the child gets a chest of Mido's from map `from` with `items`.
    fn gets(world: &World, from: &Name, items: &[&str]) -> bool {
        let place = (from.get().to_owned(), Era::Child);
        let from = world.places.iter().position(|p| *p == place).unwrap();
        let mut have = Have::default();
        items.iter().for_each(|i| have.add(i));
        let seen = world.seen_in(&[from], &|_| true, &have);
        (world.locations.iter())
            .filter(|l| l.hash == Check::KFMidosTopLeftChest.hash())
            .any(|l| seen[l.place] && l.need.met(&have, Era::Child))
    }

    const MIDOS: [&str; 2] = ["kokiri-forest>midos-house", "midos-house>kokiri-forest"];

    /// Mido's house behind Impa's door: his chests ask for her key.
    #[test]
    fn a_moved_house_asks_the_key_of_the_door_it_stands_behind() {
        let impas = [
            "kakariko-village>impas-house",
            "impas-house>kakariko-village",
        ];
        let Some(world) = swapped([MIDOS, impas], true) else {
            return;
        };
        let mut buildings = door_keys::doors::BUILDINGS.iter();
        let key = buildings
            .position(|b| b.item == Item::ImpasHouseKey)
            .unwrap();
        let village = map::KAKARIKO_VILLAGE_CHILD;
        assert!(!gets(&world, map::KOKIRI_FOREST_CHILD, &[]), "his door");
        assert!(!gets(&world, village, &[]), "no key");
        assert!(gets(&world, village, &[door_keys::ACTORS[key].get()]));
    }

    /// The Bombchu Shop's door opens to nobody before King Dodongo falls,
    /// so neither does a house behind it.
    #[test]
    fn a_house_behind_the_bombchu_shops_door_waits_for_king_dodongo() {
        let shop = ["market>bombchu-shop", "bombchu-shop>market"];
        let Some(world) = swapped([MIDOS, shop], false) else {
            return;
        };
        let market = map::MARKET_CHILD;
        assert!(!gets(&world, market, &[]), "before he falls");
        assert!(gets(&world, market, &[&Beat::KingDodongo.id()]));
    }
}

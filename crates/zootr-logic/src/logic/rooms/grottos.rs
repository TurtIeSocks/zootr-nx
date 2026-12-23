//! A grotto as two doors (total entrance spec, stage 5): its hole leaves
//! from the field part beside it, asking for its cover, and lands in its
//! room's first part, and its leaf leaves from that part and lands beside
//! the hole ([`super::made`]).

use ounce_formats::vec3::flat;

use crate::entrances::{self, Kind, Role, grottos::GROTTOS};
use crate::rules::rooms::{Room, Via};

use super::Part;
use super::made::Made;

/// How far a derived grotto's mouth may stand from its hole's event actor,
/// across the floor, in m: Hyrule Field's storms grotto stands 9.2 m off,
/// every other one 5 m or less. Height is left out: Gerudo Valley's
/// octorok grotto's event actor stands 84 m under its mouth.
const MOUTH: f32 = 10.0;

/// The holes of [`GROTTOS`] in map `node`'s live rooms: each the grotto
/// whose mouth stands nearest its event actor, and that one's fall in. A
/// grotto derive found no room or fall for is left out, and logic leads
/// its hole and leaf nowhere.
pub(super) fn find(node: &str, rooms: &[&Room]) -> Vec<Made> {
    let folder = entrances::folder(node);
    let found = (rooms.iter()).flat_map(|r| r.file.grotto.iter().map(move |g| (r.file.room, g)));
    let found: Vec<_> = found.collect();
    let mut out = Vec::new();
    for (site, s) in GROTTOS.iter().enumerate() {
        if entrances::grottos::folder_of(Role::Into(site)) != folder {
            continue;
        }
        let across = |m: [f32; 3]| flat(m, s.mouth);
        let nearest = (found.iter())
            .map(|(room, g)| (across(g.mouth.0), room, g))
            .filter(|(d, _, _)| *d <= MOUTH)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, &room, grotto)) = nearest else {
            continue;
        };
        let parts: Vec<Part> = grotto.parts.iter().map(|&p| (room, p)).collect();
        let Some(&landing) = parts.first() else {
            continue;
        };
        let falls: Vec<_> = (rooms.iter())
            .flat_map(|r| r.file.link.iter().map(move |l| (r.file.room, l)))
            .filter(|(from, l)| {
                matches!(l.via, Via::Fall | Via::Drop)
                    && parts.contains(&(l.to, l.to_part))
                    && !parts.contains(&(*from, l.from))
            })
            .collect();
        let Some(&(from, first)) = falls.iter().find(|(_, l)| (l.to, l.to_part) == landing) else {
            continue;
        };
        out.push(Made {
            into: Kind::Grotto(Role::Into(site)),
            field: (from, first.from),
            room: landing,
            cover: first.expr.clone(),
            ins: (falls.iter())
                .map(|(from, l)| ((*from, l.from), (l.to, l.to_part)))
                .collect(),
            outs: vec![],
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use oot_api::Check;

    use super::*;
    use crate::rules::Book;
    use crate::settings::{Setting, Words};
    use crate::world::Era;

    /// Each live map's rooms, by node.
    fn maps(book: &Book) -> BTreeMap<&str, Vec<&Room>> {
        let mut out: BTreeMap<&str, Vec<&Room>> = BTreeMap::new();
        for room in book.rooms.iter().filter(|r| r.live) {
            out.entry(room.node.as_str()).or_default().push(room);
        }
        out
    }

    /// Every grotto both ages visit stands under its hole in each of its
    /// folder's live maps, and no two holes take one room.
    #[test]
    fn each_grotto_s_room_stands_under_its_hole_in_each_map() {
        needs_names!();
        let book = Book::load().unwrap();
        let folders: BTreeSet<&str> = (0..GROTTOS.len())
            .map(|i| entrances::grottos::folder_of(Role::Into(i)))
            .collect();
        let mut missing = Vec::new();
        for (node, rooms) in maps(&book) {
            if !folders.contains(entrances::folder(node)) {
                continue;
            }
            let holes = find(node, &rooms);
            let rooms: BTreeSet<Part> = holes.iter().map(|h| h.room).collect();
            assert_eq!(rooms.len(), holes.len(), "{node}: two holes, one room");
            for (site, s) in GROTTOS.iter().enumerate() {
                let here =
                    entrances::grottos::folder_of(Role::Into(site)) == entrances::folder(node);
                if here
                    && !holes
                        .iter()
                        .any(|h| h.into == Kind::Grotto(Role::Into(site)))
                {
                    missing.push(format!("{node} {}", s.label));
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// A grotto's room is a dead end but for its fall: no link leaves it,
    /// and none comes in but from the hole above. Else a moved hole would
    /// still lead into its own room.
    #[test]
    fn a_grotto_s_room_is_entered_only_by_its_fall() {
        needs_names!();
        let book = Book::load().unwrap();
        let mut wrong = Vec::new();
        for (node, rooms) in maps(&book) {
            for hole in find(node, &rooms) {
                let grotto = (rooms.iter())
                    .flat_map(|r| r.file.grotto.iter().map(move |g| (r.file.room, g)))
                    .find(|(room, g)| (*room, g.parts[0]) == hole.room)
                    .map(|(room, g)| g.parts.iter().map(|&p| (room, p)).collect::<Vec<Part>>())
                    .unwrap();
                for r in &rooms {
                    for l in &r.file.link {
                        let (from, to) = ((r.file.room, l.from), (l.to, l.to_part));
                        let (inside, into) = (grotto.contains(&from), grotto.contains(&to));
                        if inside != into && !hole.ins.contains(&(from, to)) {
                            wrong.push(format!("{node} {:?} to {:?} by {:?}", from, to, l.via));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Kakariko's two grottos swapped, open hole and covered hole: the
    /// child walks into the skulltula house grotto's room, and reaches the
    /// open grotto's only through the rock, which asks for a blast.
    #[test]
    fn a_moved_hole_leads_into_its_target_s_room_and_keeps_its_cover() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::known::item::{BOMB_BAG_SMALL, BOOMERANG};
        use crate::known::map::KAKARIKO_VILLAGE_CHILD;
        // The open grotto's chest, and the beehive over the skulltula house
        // grotto's room, which the Boomerang knocks down.
        const OPEN: u64 = Check::KakOpenGrottoChest.hash();
        const HIVE: u64 = Check::KakSkulltulaHouseGrottoChildBeehive1.hash();
        let table = crate::entrances::Table::read(&romfs).unwrap();
        let swapped = [
            (
                "kakariko-village>open-grotto",
                "kakariko-village>skulltula-house-grotto",
            ),
            (
                "skulltula-house-grotto>kakariko-village",
                "open-grotto>kakariko-village",
            ),
            (
                "kakariko-village>skulltula-house-grotto",
                "kakariko-village>open-grotto",
            ),
            (
                "open-grotto>kakariko-village",
                "skulltula-house-grotto>kakariko-village",
            ),
        ];
        let book = Book::load().unwrap();
        let reached = |led: &[(&str, &str)], items: &[&crate::known::ItemName]| {
            let new_game = crate::settings::NewGame {
                on: Words::of([Setting::ShuffleGrottoEntrances, Setting::Hives]),
                ..Default::default()
            };
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let doors = crate::entrances::Entrances::led(&table, led);
            let ctx = crate::rules::Ctx::new(&new_game, &doors);
            let world = crate::logic::World::build(&romfs, &book, &ctx, &checks).unwrap();
            let village = (world.places.iter())
                .position(|p| *p == (KAKARIKO_VILLAGE_CHILD.get().to_owned(), Era::Child))
                .unwrap();
            let mut have = crate::rules::Have::default();
            items.iter().for_each(|i| have.add(i.get()));
            let seen = world.seen_in(&[village], &|_| true, &have);
            [OPEN, HIVE].map(|hash| {
                (world.locations.iter())
                    .any(|l| l.hash == hash && seen[l.place] && l.need.met(&have, Era::Child))
            })
        };
        assert_eq!(reached(&[], &[BOOMERANG]), [true, false], "vanilla");
        assert_eq!(reached(&swapped, &[BOOMERANG]), [false, true]);
        assert_eq!(
            reached(&swapped, &[BOOMERANG, BOMB_BAG_SMALL]),
            [true, true]
        );
    }
}

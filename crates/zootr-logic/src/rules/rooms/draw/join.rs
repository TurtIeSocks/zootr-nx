//! Zones joined into one of them (auto paint spec, 3): what stands in any
//! stands in the one kept, the links between them go, and those to and from
//! elsewhere are the kept one's.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};

use super::ages::zones_in;
use super::homes::{Homes, map_rooms};
use super::{AgeZone, Edits, Files, drawn, stays};
use crate::rules::Book;
use crate::rules::rooms::{Key, Link, MAIN, Room, room_part};

/// The zone `picked`, each by its room's leaf and its key, have to be joined
/// into: the one logic names, whose name has to stay. None where any may be
/// kept. Refused, with why, where they can't be one zone.
pub fn joinable(book: &Book, picked: &[(String, Key)]) -> Result<Option<Key>> {
    let [(leaf, _), _, ..] = picked else {
        bail!("Pick two zones to join");
    };
    ensure!(
        picked.iter().all(|(l, _)| l == leaf),
        "They're in different rooms: a zone lies in one"
    );
    let room = drawn(book, leaf)?;
    let name = |key: &Key| zone_name(room, *key);
    let keys: BTreeSet<Key> = picked.iter().map(|p| p.1).collect();
    ensure!(keys.len() == picked.len(), "A zone is picked twice");
    ensure!(!keys.contains(&MAIN), "The room itself isn't a zone");
    let floors = (keys.iter())
        .map(|key| {
            let part = room.file.part.iter().find(|p| p.key == *key);
            let part = part.with_context(|| format!("{leaf} has no zone {key}"))?;
            ensure!(!part.outline.is_empty(), "{} has no outline", name(key));
            Ok(part.floor.as_deref().unwrap_or_default())
        })
        .collect::<Result<BTreeSet<&str>>>()?;
    ensure!(
        floors.len() == 1,
        "They're on {}: a zone lies on one floor",
        listed(floors.iter().map(|f| (*f).to_owned()))
    );
    let named: Vec<&Key> = keys.iter().filter(|key| stays(room, **key)).collect();
    ensure!(
        named.len() < 2,
        "Logic names {}: only one name can stay",
        listed(named.iter().map(|key| name(key)))
    );
    let mut ages = BTreeMap::new();
    for key in &keys {
        ages.insert(zones_in(book, leaf, *key)?.len(), key);
    }
    if let (Some(both), Some(own)) = (ages.get(&2), ages.get(&1)) {
        bail!(
            "{} is of both ages and {} isn't: share or part them first",
            name(both),
            name(own)
        );
    }
    Ok(named.first().map(|key| **key))
}

/// Zone `key` of `room` by its name, or by its number.
pub fn zone_name(room: &Room, key: Key) -> String {
    let named = room.file.part_names().get(&key).copied();
    named.map_or_else(
        || format!("Zone {}", room_part(room.file.room, key)),
        str::to_owned,
    )
}

/// The links of `room` between two of its zones `keys`, which go once
/// they're joined.
pub fn links_between<'b>(room: &'b Room, keys: &[Key]) -> impl Iterator<Item = &'b Link> {
    (room.file.link.iter()).filter(move |l| {
        l.to == room.file.room && keys.contains(&l.from) && keys.contains(&l.to_part)
    })
}

/// `all` in a sentence.
fn listed(all: impl Iterator<Item = String>) -> String {
    all.collect::<Vec<_>>().join(" and ")
}

/// `files`, which `book` was read from, with zones `gone` of `kept`'s room
/// joined into it. Its outline is as it was.
pub(super) fn joined(book: &Book, kept: &AgeZone, gone: &[Key], files: Files) -> Result<Files> {
    let n = drawn(book, &kept.leaf)?.file.room;
    let homes = Homes {
        rooms: map_rooms(book, &kept.map)?,
        homes: gone.iter().map(|key| ((n, *key), (n, kept.key))).collect(),
        clears: false,
    };
    homes.send(book, Edits::default(), files)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::outline::Thing;
    use super::super::outline::tests::{Fake, square};
    use super::super::tests::relinked;
    use super::super::{Batch, LinkEdit, NewLink, add_zone, load, outline_zone, save};
    use super::*;
    use crate::known::map;
    use crate::rules::rooms::edit::{LinkAt, room_at};
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{Point, Via, part_of};

    /// Hyrule Field's child map in a scratch folder, with two zones side by
    /// side and a third, each with an outline.
    struct Field {
        dir: scratch::Scratch,
        leaf: String,
        room: u32,
        ledge: Key,
        bank: Key,
        pool: Key,
    }

    impl Field {
        fn new(tag: &str, both: bool) -> Self {
            let dir = deku_scratch(tag, &[Area::HyruleField]);
            let book = Book::load_from(&dir).unwrap();
            let room = (book.rooms.iter())
                .find(|r| r.node == map::HYRULE_FIELD_CHILD.get())
                .unwrap();
            let leaf = room.leaf.clone();
            let mut batch = Batch::load(&dir).unwrap();
            let [ledge, bank, pool] = ["Fake Ledge", "Fake Bank", "Fake Pool"].map(|name| {
                batch
                    .add(&leaf, name, Point([1.0, 100.0, 1.0]), both)
                    .unwrap()
            });
            for (key, far) in [(ledge, 0.0), (bank, 2.0), (pool, 9.0)] {
                for z in batch.zones_of(&leaf, key).unwrap() {
                    let outline = square(far, Some(100.0));
                    batch
                        .outline(&z.leaf, z.key, &outline, &Fake::bridge())
                        .unwrap();
                }
            }
            batch.write(&dir).unwrap();
            Self {
                room: room.file.room,
                dir,
                leaf,
                ledge,
                bank,
                pool,
            }
        }

        /// A walk between two of the zones, both ways, that asks `needs`.
        fn link(&self, from: Key, to_part: Key, needs: &str) {
            relinked(
                &self.dir,
                LinkEdit::Add(NewLink {
                    at: self.at(from, to_part),
                    needs,
                    why: "Fake way",
                    both: true,
                }),
            );
        }

        fn at(&self, from: Key, to_part: Key) -> LinkAt<'_> {
            LinkAt {
                leaf: &self.leaf,
                from,
                to: self.room,
                to_part,
                via: Via::Walk,
            }
        }

        fn picked(&self, keys: &[Key]) -> Vec<(String, Key)> {
            keys.iter().map(|key| (self.leaf.clone(), *key)).collect()
        }

        fn book(&self) -> Book {
            load(&self.dir).unwrap().1
        }

        /// The ledge and the bank joined into the bank.
        fn joined(&self) -> Book {
            let mut batch = Batch::load(&self.dir).unwrap();
            let picked = self.picked(&[self.ledge, self.bank]);
            batch.join(&picked, self.bank).unwrap();
            batch.write(&self.dir).unwrap();
            self.book()
        }

        fn ways(&self, book: &Book) -> Vec<(Key, Key, String, bool)> {
            let own = [self.ledge, self.bank, self.pool];
            let of = |l: &&Link| own.contains(&l.from) || own.contains(&l.to_part);
            let room = room_at(book, &self.leaf).unwrap();
            let mut all: Vec<_> = (room.file.link.iter().filter(of))
                .map(|l| (l.from, l.to_part, l.needs.clone(), l.guess))
                .collect();
            all.sort();
            all
        }
    }

    /// The links between the two go. Two that come to join the same places
    /// ask for either rule, and are reviewed only if both were.
    #[test]
    fn joined_zones_links_become_one_that_asks_either() {
        needs_names!();
        let f = Field::new("join-links", false);
        f.link(f.ledge, f.bank, "hookshot");
        f.link(f.ledge, f.pool, "bombs");
        f.link(f.bank, f.pool, "bow");
        let (files, before) = load(&f.dir).unwrap();
        let room = room_at(&before, &f.leaf).unwrap();
        let two = [f.ledge, f.bank];
        let go = links_between(room, &two).map(|l| l.needs.as_str());
        assert!(go.eq(["hookshot"; 2]));
        let book = f.joined();
        let either = || "bow or bombs".to_owned();
        assert_eq!(
            f.ways(&book),
            [
                (f.bank, f.pool, either(), false),
                (f.pool, f.bank, either(), false)
            ]
        );
        let room = room_at(&book, &f.leaf).unwrap();
        let names = room.file.part_names().into_values();
        let ours: Vec<&str> = names.filter(|n| n.starts_with("Fake")).collect();
        assert_eq!(ours, ["Fake Bank", "Fake Pool"]);

        // One of them a guess.
        let mut marked = files.clone();
        let asks = "needs = \"bow\"\n";
        let (_, text) = marked.iter_mut().find(|(_, t)| t.contains(asks)).unwrap();
        *text = text.replacen(asks, "needs = \"bow\"\nguess = true\n", 1);
        save(&f.dir, &load(&f.dir).unwrap().0, &marked).unwrap();
        let guesses: Vec<bool> = f.ways(&f.joined()).into_iter().map(|w| w.3).collect();
        assert_eq!(guesses.iter().filter(|g| **g).count(), 1);
    }

    /// What stood in either stands in the one kept, and stays there once it's
    /// outlined, though it isn't where that one was.
    #[test]
    fn what_stood_in_either_stands_in_the_joined_one() {
        needs_names!();
        let f = Field::new("join-stands", false);
        let book = f.book();
        let room = room_at(&book, &f.leaf).unwrap();
        let loose = room.file.check.iter().find(|c| c.part.is_none()).unwrap();
        let map = Fake::with(vec![(Thing::Check(loose.hash), [1.0, 100.0, 1.0])]);
        outline_zone(&f.dir, &f.leaf, f.ledge, &square(0.0, Some(100.0)), &map).unwrap();
        let part = |book: &Book| {
            let room = room_at(book, &f.leaf).unwrap();
            let c = room.file.check.iter().find(|c| c.hash == loose.hash);
            part_of(c.unwrap().part)
        };
        assert_eq!(part(&f.book()), f.ledge);

        let mut batch = Batch::load(&f.dir).unwrap();
        batch.join(&f.picked(&[f.bank, f.ledge]), f.bank).unwrap();
        let mut whole = square(0.0, Some(100.0));
        whole.rings.extend(square(2.0, None).rings);
        whole.heights.push(vec![Some(100.0); 4]);
        batch.outline(&f.leaf, f.bank, &whole, &map).unwrap();
        batch.write(&f.dir).unwrap();
        assert_eq!(part(&f.book()), f.bank);
    }

    /// Zones of both ages are joined on both maps.
    #[test]
    fn zones_of_both_ages_are_joined_on_both() {
        needs_names!();
        let f = Field::new("join-both", true);
        let book = f.joined();
        let zones = zones_in(&book, &f.leaf, f.bank).unwrap();
        assert_eq!(zones.len(), 2);
        let there = room_at(&book, &zones[1].leaf).unwrap().file.part_names();
        assert!(there.values().any(|n| *n == "Fake Bank"), "{there:?}");
        assert!(!there.values().any(|n| *n == "Fake Ledge"), "{there:?}");
    }

    /// Why zones can't be one, and which the joined one has to be.
    #[test]
    fn zones_that_cant_be_one_are_refused() {
        needs_names!();
        let f = Field::new("join-refused", false);
        let why =
            |book: &Book, picked: &[(String, Key)]| joinable(book, picked).unwrap_err().to_string();
        let book = f.book();
        assert!(
            joinable(&book, &f.picked(&[f.ledge, f.pool]))
                .unwrap()
                .is_none()
        );
        assert!(why(&book, &f.picked(&[f.ledge])).contains("two zones"));
        let mut far = f.picked(&[f.ledge, f.bank]);
        far[1].0 = "elsewhere".into();
        assert!(why(&book, &far).contains("different rooms"));

        let up = add_zone(&f.dir, &f.leaf, "Fake Bridge", Point([1.0, 110.0, 1.0])).unwrap();
        let mut over = square(0.0, Some(110.0));
        over.floor = "2F".into();
        outline_zone(&f.dir, &f.leaf, up, &over, &Fake::bridge()).unwrap();
        let mut batch = Batch::load(&f.dir).unwrap();
        let at = Point([1.0, 100.0, 1.0]);
        let shared = batch.add(&f.leaf, "Fake Shore", at, true).unwrap();
        batch
            .outline(&f.leaf, shared, &square(4.0, Some(100.0)), &Fake::bridge())
            .unwrap();
        batch.write(&f.dir).unwrap();
        let book = f.book();
        assert!(why(&book, &f.picked(&[f.ledge, up])).contains("1F and 2F"));
        let ages = why(&book, &f.picked(&[f.ledge, shared]));
        assert_eq!(
            ages,
            "Fake Shore is of both ages and Fake Ledge isn't: share or part them first"
        );
    }

    /// The one logic names is the one kept, and two of them stay two.
    #[test]
    fn the_zone_logic_names_is_kept() {
        needs_names!();
        let f = Field::new("join-named", false);
        let named = |key: Key| {
            let (before, _) = load(&f.dir).unwrap();
            let mut after = before.clone();
            let zone = format!("[[part]]\nkey = \"{key}\"\n");
            let ours = |t: &str| t.contains("Fake Ledge") && t.contains(&zone);
            let (_, text) = after.iter_mut().find(|(_, t)| ours(t)).unwrap();
            let region = format!("{zone}region = \"Fake Region\"\n");
            *text = text.replacen(&zone, &region, 1);
            save(&f.dir, &before, &after).unwrap();
        };
        named(f.ledge);
        let picked = f.picked(&[f.bank, f.ledge]);
        assert_eq!(joinable(&f.book(), &picked).unwrap(), Some(f.ledge));
        let mut batch = Batch::load(&f.dir).unwrap();
        assert!(batch.join(&picked, f.bank).is_err());
        batch.join(&picked, f.ledge).unwrap();

        named(f.bank);
        let two = joinable(&f.book(), &picked).unwrap_err().to_string();
        assert!(two.starts_with("Logic names "), "{two}");
    }
}

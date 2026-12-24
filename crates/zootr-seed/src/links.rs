//! Saving an edit to a link in the checkout (draw the logic spec, 6): where
//! a small key's rule changed, its dungeon's key counts are worked out
//! again in the same save.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_logic::rules::chips::Chip;
use zootr_logic::rules::rooms::draw::{self, Files, LinkEdit};
use zootr_logic::rules::{Book, data};

use crate::key_counts::recount;

/// Makes `edit` in the logic folder `dir`, all of it or none. `romfs` opens
/// the game, which only a count of keys reads.
pub fn save(dir: &Path, edit: &LinkEdit, romfs: impl FnOnce() -> Result<Romfs>) -> Result<()> {
    let (before, book) = draw::load(dir)?;
    let after = edited(&before, &book, edit, romfs)?;
    draw::save(dir, &before, &after).map(drop)
}

/// `files`, which `book` was read from, with `edit` made and its keys
/// counted.
fn edited(
    files: &Files,
    book: &Book,
    edit: &LinkEdit,
    romfs: impl FnOnce() -> Result<Romfs>,
) -> Result<Files> {
    let node = &edit.room(book)?.node;
    let mut after = draw::relink(files.clone(), book, edit)?;
    if locks(book, node) != locks(&Book::from_tree(&data::pairs(&after))?, node) {
        recount(&romfs()?, book, &mut after, node)?;
    }
    Ok(after)
}

/// Each link of the map `node` that asks a small key: its two ends, its
/// rule and whether it's off.
fn locks(book: &Book, node: &str) -> Vec<(String, String, String, bool)> {
    let rooms = book.rooms.iter().filter(|r| r.node == node);
    let links = rooms.flat_map(|r| r.file.link.iter().map(move |l| (r, l)));
    (links.filter(|(_, l)| !Chip::named(&l.expr, |_| false).is_empty()))
        .map(|(r, l)| {
            let from = format!("{}{}", r.file.room, l.from);
            let to = format!("{}{}", l.to, l.to_part);
            (from, to, l.needs.clone(), l.off)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::vocab::Item;
    use anyhow::{Context, bail};
    use oot_api::Area;
    use zootr_logic::logic::World;
    use zootr_logic::rules::rooms::draw::{LinkChange, NewLink, add_zone, set_switch};
    use zootr_logic::rules::rooms::edit::LinkAt;
    use zootr_logic::rules::rooms::write::scratch;
    use zootr_logic::rules::rooms::{Link, MAIN, Point, Via};

    use super::*;
    use crate::bare::Bare;
    use crate::dungeon::Dungeon;

    /// The leaf of `place`'s room `n`.
    fn leaf(book: &Book, place: Area, n: u32) -> String {
        (book.rooms.iter())
            .find(|r| r.leaf.contains(place.word()) && r.file.room == n)
            .expect("the room")
            .leaf
            .clone()
    }

    /// The west door of Dodongo's Cavern's main hall opens by a switch on
    /// a ledge across it. With a zone round the ledge holding the switch,
    /// the staircase room behind the door waits for the way to that zone.
    #[test]
    fn a_door_waits_for_the_zone_its_switch_is_in() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let dir = scratch("west-door");
        let place = Area::DodongosCavern;
        let book = Book::load_from(&dir).unwrap();
        let ledge = leaf(&book, place, 9);
        let room = book.rooms.iter().find(|r| r.leaf == ledge).unwrap();
        let (hash, needs) = (room.file.flag[0].hash, room.file.flag[0].needs.clone());
        let zone = add_zone(&dir, &ledge, "Fake Ledge", Point([0.0; 3])).unwrap();
        set_switch(&dir, &ledge, hash, &needs, zone).unwrap();
        let way = LinkEdit::Add(NewLink {
            at: LinkAt {
                leaf: &ledge,
                from: MAIN,
                to: 9,
                to_part: zone,
                via: Via::Walk,
            },
            needs: "hover-boots",
            why: "",
            both: false,
        });
        save(&dir, &way, || bail!("no key is asked")).unwrap();

        let book = Book::load_from(&dir).unwrap();
        let bare = Bare::build(&romfs, &book).unwrap();
        let world: &World = &bare.world;
        let node = Dungeon::DodongosCavern.name().get().to_owned();
        let place = |region: &str| {
            let name = format!("{node}#{region}");
            (0..world.places.len())
                .filter(|&i| world.places[i].0 == name)
                .collect::<Vec<_>>()
        };
        // Only the hall's own way in counts: what the switch opens.
        let door = |boots: bool| {
            let mut have = bare.everything.clone();
            if !boots {
                have.items.remove(Item::HoverBoots.held().unwrap().get());
            }
            let play = world.play(&have, &Default::default());
            let (from, to) = (place("01"), place("10"));
            (world.edges.iter())
                .filter(|e| e.from.is_some_and(|f| from.contains(&f)) && to.contains(&e.to))
                .any(|e| e.need.met(&play.have, world.places[e.to].1))
        };
        assert!(!door(false), "the ledge's zone is out of reach");
        assert!(door(true), "the switch opens the door");
    }

    /// Link `l` of the room at `leaf` asked `needs`.
    fn asked<'a>(leaf: &'a str, l: &Link, needs: &'a str) -> LinkEdit<'a> {
        let at = LinkAt {
            leaf,
            from: l.from,
            to: l.to,
            to_part: l.to_part,
            via: l.via,
        };
        let change = LinkChange {
            needs: Some(needs.to_owned()),
            ..Default::default()
        };
        LinkEdit::Change(at, change)
    }

    /// A small key's rule taken off a door counts its dungeon's keys again
    /// in the same save, and put back leaves every file as it was.
    #[test]
    fn a_key_door_changed_counts_its_keys_again() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let (files, book) = draw::load(Path::new(zootr_logic::rules::LOGIC_DIR)).unwrap();
        let locked = |r: &&zootr_logic::rules::rooms::Room| {
            r.leaf.contains(Area::ForestTemple.word())
                && r.file.link.iter().any(|l| l.needs.starts_with("lock:"))
        };
        let room = book.rooms.iter().find(locked).unwrap();
        let l = (room.file.link.iter())
            .find(|l| l.needs.starts_with("lock:"))
            .unwrap();
        let keys = |files: &Files| -> String {
            let of = |(path, _): &&(String, String)| {
                path.contains(Area::ForestTemple.word()) && path.ends_with("keys.derived.toml")
            };
            files.iter().find(of).unwrap().1.clone()
        };
        let open = || zootr_game::game::dev_dump().context("the dump");
        let after = edited(&files, &book, &asked(&room.leaf, l, "always"), open).unwrap();
        assert_ne!(keys(&after), keys(&files), "one door fewer asks a key");
        let now = Book::from_tree(&data::pairs(&after)).unwrap();
        let back = edited(&after, &now, &asked(&room.leaf, l, &l.needs), open).unwrap();
        assert_eq!(keys(&back), keys(&files));
        // One that asks no key opens no game.
        let free = edited(&files, &book, &asked(&room.leaf, l, &l.needs), || {
            bail!("not needed")
        });
        assert!(free.is_ok());
    }
}

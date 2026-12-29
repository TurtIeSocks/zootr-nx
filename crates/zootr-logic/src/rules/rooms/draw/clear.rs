//! Clearing a map of its zones (draw the logic spec, part 5): what stands
//! in one goes back to its room, and its links with it, so a link between
//! two rooms stays, from room to room, unless it's a draft no one has
//! reviewed. A zone that stands for a place of
//! its own is kept: a grotto under its hole, a house behind its door, and
//! any place a rule file names. With none, logic leads the hole nowhere,
//! and a rule names a place there isn't. A kept one loses its shape, so the
//! map it's cleared from is empty to draw on.

use std::collections::BTreeSet;

use anyhow::Result;

use super::drafts::unread;
use super::homes::{Homes, map_rooms};
use super::{Edits, Files};
use crate::logic::insides;
use crate::rules::Book;
use crate::rules::rooms::{Key, LOCK, Link, MAIN, Room, part_of, spots};

/// What clearing a map takes away.
#[derive(Debug, Default, PartialEq)]
pub struct Clears {
    pub zones: usize,
    /// How many of them have an outline drawn by hand.
    pub drawn: usize,
    /// The links inside one room.
    pub links: usize,
    /// How many of them were reviewed.
    pub reviewed: usize,
    /// The other drafts no one has reviewed, as between two rooms.
    pub drafts: usize,
    /// The checks fetched from a zone that goes, once for each.
    pub fetched: usize,
    /// The small-key doors inside one room, which open with its zones gone.
    pub locks: usize,
    /// How many of the zones kept have an outline, which goes.
    pub shapes: usize,
    pub kept: Kept,
}

/// The zones a clear leaves, each a place of its own ([`stays`]).
#[derive(Debug, Default, PartialEq)]
pub struct Kept {
    /// How many grottos, one a hole.
    pub grottos: usize,
    /// The other places a rule file names, by the name yours gives the
    /// zone, else by the region's.
    pub regions: Vec<String>,
}

impl Kept {
    /// The grottos and regions of `room`, a map's of the place in `folder`.
    fn of(room: &Room, folder: Option<&str>) -> Self {
        let f = &room.file;
        let names = f.part_names();
        let regions = (f.part.iter())
            .filter(|p| !f.grotto.iter().any(|g| g.parts.contains(&p.key)))
            .filter_map(|p| Some((names.get(&p.key), p.region.as_deref()?)))
            .map(|(name, region)| name.map_or_else(|| words(region, folder), |n| (*n).to_owned()))
            .collect();
        Self {
            grottos: f.grotto.len(),
            regions,
        }
    }
}

/// A region's name in words, less its place's: `Upriver` for
/// `zora-river-upriver`.
fn words(region: &str, folder: Option<&str>) -> String {
    let own = folder
        .and_then(|f| region.strip_prefix(f)?.strip_prefix('-'))
        .unwrap_or(region)
        .replace('-', " ");
    let mut chars = own.chars();
    (chars.next()).map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// Whether part `key` of `room` is a place of its own, which a clear keeps.
pub fn stays(room: &Room, key: Key) -> bool {
    let f = &room.file;
    (f.grotto.iter()).any(|g| g.parts.contains(&key))
        || (f.part.iter()).any(|p| p.key == key && p.region.is_some())
}

/// The small-key doors a rule names.
fn locks(needs: &str) -> impl Iterator<Item = String> {
    (needs.split(|c: char| c.is_whitespace() || "()\"".contains(c)))
        .filter(|w| w.starts_with(LOCK))
        .map(str::to_owned)
}

/// The parts of `room` a clear keeps that have an outline.
fn shaped<'b>(map: &Homes, room: &'b Room) -> impl Iterator<Item = &'b spots::Part> {
    let n = room.file.room;
    (room.file.part.iter())
        .filter(move |p| !p.outline.is_empty() && !map.homes.contains_key(&(n, p.key)))
}

/// What clearing the map `node` would take away.
pub fn clears(book: &Book, node: &str) -> Result<Clears> {
    let map = homes(book, node)?;
    let place = book.places.iter().find(|p| p.holds(node));
    let folder = place.map(|p| p.folder.as_str());
    let mut out = Clears::default();
    let (mut had, mut has) = (BTreeSet::new(), BTreeSet::new());
    for r in &map.rooms {
        let n = r.file.room;
        for p in (r.file.part.iter()).filter(|p| map.homes.contains_key(&(n, p.key))) {
            out.zones += 1;
            out.drawn += usize::from(!p.outline.is_empty());
        }
        out.shapes += shaped(&map, r).count();
        let kept = Kept::of(r, folder);
        out.kept.grottos += kept.grottos;
        out.kept.regions.extend(kept.regions);
        for l in r.file.link.iter().filter(|l| map.within(n, l)) {
            out.links += 1;
            out.reviewed += usize::from(!l.guess);
        }
        let between = |l: &&Link| unread(l) && !map.within(n, l);
        out.drafts += r.file.link.iter().filter(between).count();
        out.fetched += (r.file.check.iter())
            .filter(|c| c.fetched && map.homes.contains_key(&(n, part_of(c.part))))
            .count();
        had.extend((r.file.link.iter()).flat_map(|l| locks(&l.needs)));
        for j in map.joins(r).0 {
            let (rule, _) = j.rule(&map, r)?;
            let now = rule.iter().find(|(key, _)| *key == "needs");
            has.extend(locks(now.map_or(&j.links[0].needs, |(_, needs)| needs)));
        }
    }
    out.locks = had.difference(&has).count();
    Ok(out)
}

/// Map `node` with each zone that isn't a place of its own sent home: to its
/// room, or out of a house to where its door opens.
fn homes<'b>(book: &'b Book, node: &str) -> Result<Homes<'b>> {
    let rooms = map_rooms(book, node)?;
    let inside = insides(node, &rooms);
    let homes = (rooms.iter())
        .flat_map(|r| {
            let gone = r.file.part.iter().filter(|p| !stays(r, p.key));
            gone.map(|p| (r.file.room, p.key))
        })
        .map(|part| (part, inside.get(&part).copied().unwrap_or((part.0, MAIN))))
        .collect();
    Ok(Homes {
        rooms,
        homes,
        clears: true,
    })
}

/// `files`, which `book` was read from, with the map `node` cleared.
/// Nothing is written.
pub fn clear(files: Files, book: &Book, node: &str) -> Result<Files> {
    let map = homes(book, node)?;
    let mut edits = Edits::default();
    for room in &map.rooms {
        for p in shaped(&map, room) {
            let shape = vec!["outline", "heights", "floor"];
            edits.change(&p.origin, "[[part]]", vec![], shape);
        }
    }
    map.send(book, edits, files)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use oot_api::Area;

    use super::super::drafts::{DRAFTED, DraftLink};
    use super::super::{LinkAt, LinkEdit, drawn, load, relink};
    use super::*;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::{ALWAYS, data};

    /// `files` as a book, the small-key counts left out: they name the
    /// parts there were.
    fn read(files: &Files) -> Book {
        let counts = |path: &str| crate::rules::rooms::tree::is_derived_keys(path);
        let tree: Files = files.iter().filter(|(p, _)| !counts(p)).cloned().collect();
        Book::from_tree(&data::pairs(&tree)).unwrap()
    }

    /// The Fire Temple's node, its book, and its book after a clear.
    fn cleared(tag: &str) -> (String, Book, Book) {
        cleared_after(tag, |_| {})
    }

    /// As [`cleared`], with `edit` made to the files first.
    fn cleared_after(tag: &str, edit: impl FnOnce(&mut Files)) -> (String, Book, Book) {
        let (mut files, _) = load(&deku_scratch(tag, &[Area::FireTemple])).unwrap();
        edit(&mut files);
        let book = read(&files);
        let of = format!("/{}/", Area::FireTemple);
        let room = book.rooms.iter().find(|r| r.leaf.contains(&of)).unwrap();
        let node = room.node.clone();
        let after = read(&clear(files, &book, &node).unwrap());
        (node, book, after)
    }

    /// A map clears to its rooms and the places kept, and loads. Every
    /// check, switch and exit is still there once, and every two rooms a
    /// link joined still are.
    #[test]
    fn a_map_clears_to_its_rooms() {
        needs_names!();
        let (node, book, after) = cleared("clear-map");
        type Things = BTreeSet<(u32, &'static str, String)>;
        let things = |book: &Book| -> Things {
            let rooms = book.rooms.iter().filter(|r| r.node == node);
            rooms
                .flat_map(|r| {
                    let (n, f) = (r.file.room, &r.file);
                    let checks = f.check.iter().map(|c| ("check", c.hash.to_string()));
                    let flags = f.flag.iter().map(|c| ("flag", c.word()));
                    let exits = f.exit.iter().map(|c| ("exit", c.hash.to_string()));
                    let lands = f.arrival.iter().map(|c| ("arrival", c.hash.to_string()));
                    let ways =
                        (f.link.iter().filter(|l| l.to != n)).map(|l| ("link", l.to.to_string()));
                    let all = checks.chain(flags).chain(exits).chain(lands).chain(ways);
                    all.map(|(what, id)| (n, what, id)).collect::<Vec<_>>()
                })
                .collect()
        };
        assert_eq!(things(&after), things(&book));
        let had = clears(&book, &node).unwrap();
        assert!(had.zones > 0, "{had:?}");
        let none = Clears {
            kept: had.kept,
            ..Clears::default()
        };
        assert_eq!(clears(&after, &node).unwrap(), none);
    }

    /// A check with an entry of yours over a drawn one goes back to the
    /// room with it, and neither names the zone that's gone.
    #[test]
    fn a_check_of_yours_goes_home_with_the_drawn_one() {
        needs_names!();
        let (mut files, book) = load(Path::new(data::LOGIC_DIR)).unwrap();
        let (room, c) = (book.rooms.iter().filter(|r| r.drawn))
            .flat_map(|r| r.file.check.iter().map(move |c| (r, c)))
            .find(|(r, c)| c.replaced.is_none() && c.part.is_some_and(|p| !stays(r, p)))
            .expect("a check in a zone that goes");
        let (path, hash) = (format!("{}/checks.toml", room.leaf), c.hash);
        let entry = format!("\n[[check]]\nhash = {hash}\nneeds = \"bow\"\nwhy = \"Fake shot\"\n");
        match files.iter_mut().find(|(p, _)| *p == path) {
            Some((_, text)) => text.push_str(&entry),
            None => files.push((path, format!("# Fake note.\n{entry}"))),
        }
        let book = read(&files);
        let after = read(&clear(files, &book, &room.node).unwrap());
        let room = drawn(&after, &room.leaf).unwrap();
        let c = room.file.check.iter().find(|c| c.hash == hash).unwrap();
        assert_eq!((part_of(c.part), c.needs.as_str()), (MAIN, "bow"));
        assert_eq!(part_of(c.replaced.as_ref().unwrap().part), MAIN);
    }

    /// A small-key door between two rooms stays locked, though its lock
    /// stood on a link inside one of them. One inside a room goes with
    /// the zones it stood between, and the count says so: the door to the
    /// mesh wall over the fire jet, once the block's ride up from there
    /// leaves from before it.
    #[test]
    fn a_door_between_two_rooms_stays_locked() {
        needs_names!();
        let (node, book, after) = cleared_after("clear-locks", |files| {
            let jet = "/room-21-block-push-room/links.drawn.toml";
            let (_, text) = files.iter_mut().find(|(p, _)| p.ends_with(jet)).unwrap();
            let ride = "from = \"b\"\nto = 4\n";
            assert!(text.contains(ride));
            *text = text.replace(ride, "to = 4\n");
        });
        // Each lock's word, with whether it's on a link between two rooms.
        let locks = |book: &Book| -> BTreeSet<(String, bool)> {
            let rooms = book.rooms.iter().filter(|r| r.node == node);
            let links = rooms.flat_map(|r| r.file.link.iter().map(|l| (l, l.to != r.file.room)));
            links
                .flat_map(|(l, two)| l.expr.words().map(move |w| (w.to_owned(), two)))
                .filter(|(w, _)| w.starts_with(LOCK))
                .collect()
        };
        let words = |locks: BTreeSet<(String, bool)>| -> BTreeSet<String> {
            locks.into_iter().map(|(w, _)| w).collect()
        };
        let (had, has) = (locks(&book), locks(&after));
        assert!(has.iter().all(|(_, two)| *two), "{has:?}");
        let (had, has) = (words(had), words(has));
        let gone = clears(&book, &node).unwrap().locks;
        assert_eq!(had.len(), has.len() + gone);
        assert_eq!((has.len(), gone), (7, 1));
    }

    /// A draft no one has read goes, even between two rooms, and leaves the
    /// link beside it, by the same way, the rule it had. One reviewed stays.
    #[test]
    fn a_draft_between_two_rooms_goes_unread() {
        needs_names!();
        let (files, book) = load(&deku_scratch("clear-drafts", &[Area::DekuTree])).unwrap();
        // A door by a zone's room, with no link of the zone's own there.
        let (room, door, zone) = (book.rooms.iter())
            .filter(|r| r.drawn && r.leaf.contains(&format!("/{}/", Area::DekuTree)))
            .find_map(|r| {
                let door = |l: &&Link| l.from == MAIN && l.to != r.file.room && l.needs != ALWAYS;
                let door = r.file.link.iter().find(door)?;
                let zone = r
                    .file
                    .part
                    .iter()
                    .map(|p| p.key)
                    .find(|&key| !stays(r, key))?;
                Some((r, door, zone))
            })
            .unwrap();
        let ends = [[1.0, 2.0], [3.0, 4.0]];
        let draft = DraftLink {
            at: LinkAt {
                leaf: &room.leaf,
                from: zone,
                to: door.to,
                to_part: door.to_part,
                via: door.via,
            },
            needs: ALWAYS,
            why: &format!("{DRAFTED}Fake gap"),
            ends,
        };
        let drafted = relink(files.clone(), &book, &LinkEdit::Draft(&[draft], &[])).unwrap();
        let links = |files: &Files| -> Vec<String> {
            let after = read(&clear(files.clone(), &read(files), &room.node).unwrap());
            let rooms = after.rooms.iter().filter(|r| r.node == room.node);
            (rooms.flat_map(|r| &r.file.link))
                .map(|l| format!("{l:?}"))
                .collect()
        };
        assert_eq!(links(&drafted), links(&files));
        let takes = |files: &Files| clears(&read(files), &room.node).unwrap();
        assert_eq!((takes(&files).drafts, takes(&drafted).drafts), (0, 1));

        // Reviewed, it's no draft: the two become one, by the easier rule.
        let mut reviewed = drafted;
        let guess = format!("{}\nguess = true\n", super::super::place::line(ends));
        let (_, text) = (reviewed.iter_mut())
            .find(|(_, t)| t.contains(&guess))
            .unwrap();
        *text = text.replace(&guess, &guess.replace("guess = true\n", ""));
        assert_ne!(links(&reviewed), links(&files));
        assert_eq!(takes(&reviewed).drafts, 0);
    }

    /// What stays is told by what keeps it: the river's grottos by their
    /// holes, and the place its rules name by that name or yours.
    #[test]
    fn what_stays_is_named() {
        needs_names!();
        let (mut files, book) = load(Path::new(data::LOGIC_DIR)).unwrap();
        let of = format!("/{}/map-child", Area::ZoraRiver);
        let room = book.rooms.iter().find(|r| r.leaf.contains(&of)).unwrap();
        let kept = clears(&book, &room.node).unwrap().kept;
        let named = ["Bean Seller", "Zora Loop"].map(String::from).to_vec();
        assert_eq!((kept.grottos, kept.regions), (3, named));
        // With no name of yours, its region's.
        let folder = Some(Area::ZoraRiver.to_string());
        assert_eq!(words("zora-river-upriver", folder.as_deref()), "Upriver");
        let upriver = room.file.part.iter().find(|p| p.region.is_some()).unwrap();
        let name = format!(
            "\n[[part-name]]\npart = \"{}\"\nname = \"Fake Bank\"\n",
            upriver.key
        );
        let path = format!("{}/spots.toml", room.leaf);
        match files.iter_mut().find(|(p, _)| *p == path) {
            Some((_, text)) => text.push_str(&name),
            None => files.push((path, format!("# Fake note.\n{name}"))),
        }
        let kept = clears(&read(&files), &room.node).unwrap().kept;
        assert_eq!(kept.regions, ["Fake Bank", "Zora Loop"]);
    }

    /// A place the rules name stays with its name and what stands in it, and
    /// its shape goes: the map is empty to draw on.
    #[test]
    fn a_kept_place_loses_its_shape() {
        needs_names!();
        let (files, book) = load(Path::new(data::LOGIC_DIR)).unwrap();
        let of = format!("/{}/map-child", Area::ZoraRiver);
        let room = book.rooms.iter().find(|r| r.leaf.contains(&of)).unwrap();
        assert_eq!(clears(&book, &room.node).unwrap().shapes, 2);
        let after = read(&clear(files, &book, &room.node).unwrap());
        let left = after.rooms.iter().find(|r| r.leaf == room.leaf).unwrap();
        assert!(left.file.part.iter().all(|p| p.outline.is_empty()));
        let named = |r: &Room| -> BTreeSet<String> {
            r.file
                .part
                .iter()
                .filter_map(|p| p.region.clone())
                .collect()
        };
        assert_eq!(named(left), named(room));
        assert_eq!(clears(&after, &room.node).unwrap().shapes, 0);
    }
}

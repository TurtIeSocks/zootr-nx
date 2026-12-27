//! A moved room's zones: adding and naming one, and taking it away with
//! all that stood in it put elsewhere.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use super::{Edits, Fields, Files, drawn, load};
use crate::rules::Book;
use crate::rules::data::Origin;
use crate::rules::rooms::tree::is_baseline;
use crate::rules::rooms::{Check, Key, MAIN, Point, Room, RoomFile, part_of, pins, room_part};
use crate::rules::set::quote;

pub(super) const CHECK: &str = "[[check]]";

impl Edits {
    /// Puts the entry at `o`, of `table`, in zone `to` of `room`.
    pub(super) fn stand(
        &mut self,
        book: &Book,
        room: &Room,
        (o, table): (&Origin, &'static str),
        to: Key,
    ) -> Result<()> {
        let (fields, drop) = zone(book, room, o, to)?;
        self.change(o, table, fields, drop);
        Ok(())
    }

    /// Puts check `c` in zone `to`. One of yours over a drawn one follows
    /// it there, so neither names the zone it leaves.
    pub(super) fn stand_check(
        &mut self,
        book: &Book,
        room: &Room,
        c: &Check,
        to: Key,
    ) -> Result<()> {
        let at = in_file(c);
        if *at != c.origin {
            self.change(&c.origin, CHECK, vec![], vec!["part", "part-at"]);
        }
        self.stand(book, room, (at, CHECK), to)
    }
}

/// Where the room's own file has check `c`, under any of yours.
pub(super) fn in_file(c: &Check) -> &Origin {
    c.replaced.as_ref().map_or(&c.origin, |drawn| &drawn.origin)
}

/// Adds a zone named `name` to the room at `leaf`, its spot `at`: the
/// next key after the room's highest, never a freed one between.
/// Returns its key.
pub fn add_zone(dir: &Path, leaf: &str, name: &str, at: Point) -> Result<Key> {
    let name = name.trim();
    ensure!(!name.is_empty(), "a zone's name says something");
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    let mut edits = Edits::default();
    let key = new_zone(&mut edits, room, Some(name), at, None);
    edits.write(dir, files)?;
    Ok(key)
}

/// Adds a zone to `room` in `edits`: the match of the other age's zone
/// `other_age`, if any. Returns its key.
pub(super) fn new_zone(
    edits: &mut Edits,
    room: &Room,
    name: Option<&str>,
    at: Point,
    other_age: Option<Key>,
) -> Key {
    let last = room.file.parts().into_iter().max().unwrap_or(MAIN);
    let key = Key(last.0 + 1);
    let lines = [
        format!("key = {}", quote(&key.to_string())),
        format!("at = {}", quote(&at.to_string())),
        format!("why = {}", quote("drawn in the editor")),
    ];
    let other = other_age.map(|k| format!("other-age = {}", quote(&k.to_string())));
    let lines = lines.into_iter().chain(other).collect();
    edits.add(&room.leaf, "spots", "[[part]]", lines);
    if let Some(name) = name {
        add_name(edits, &room.leaf, key, name);
    }
    key
}

/// Adds part `key`'s name to the room at `leaf`'s drawn spots.
fn add_name(edits: &mut Edits, leaf: &str, key: Key, name: &str) {
    let lines = vec![
        format!("part = {}", quote(&key.to_string())),
        format!("name = {}", quote(name)),
    ];
    edits.add(leaf, "spots", "[[part-name]]", lines);
}

/// Names part `key`, which has no name yet, of the moved room at `leaf`
/// in its drawn file. Returns the files written.
pub(in crate::rules::rooms) fn name_part(
    dir: &Path,
    files: Files,
    leaf: &str,
    key: Key,
    name: &str,
) -> Result<Vec<PathBuf>> {
    let mut edits = Edits::default();
    add_name(&mut edits, leaf, key, name);
    edits.write(dir, files)
}

/// Deletes zone `key` of the room at `leaf`: refused while a link names
/// it, or while it's all there is of a grotto. All that stands in it
/// goes back to the room, but a check the room holds a copy of already:
/// the room's stays. Returns the files written.
pub fn delete_zone(dir: &Path, leaf: &str, key: Key) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    ensure!(key != MAIN, "the room itself isn't a zone");
    let part = (room.file.part.iter())
        .find(|p| p.key == key)
        .with_context(|| format!("{leaf} has no zone {key}"))?;
    let n = room.file.room;
    let naming: Vec<String> = (book.rooms.iter())
        .filter(|r| r.node == room.node)
        .flat_map(|r| r.file.link.iter().map(move |l| (r, l)))
        .filter(|(r, l)| (r.file.room == n && l.from == key) || (l.to == n && l.to_part == key))
        .map(|(r, l)| {
            let (from, to) = (room_part(r.file.room, l.from), room_part(l.to, l.to_part));
            format!("{from} to {to} by {}", l.via.word())
        })
        .collect();
    ensure!(
        naming.is_empty(),
        "links name zone {key}: {}",
        naming.join(", ")
    );
    let mut edits = Edits::default();
    edits.remove(&part.origin, "[[part]]")?;
    for name in (room.file.part_name.iter()).filter(|p| room.file.part_named(p) == Some(key)) {
        edits.take(&name.origin, "[[part-name]]");
    }
    let f = &room.file;
    let twice = |hash: u64| (f.check.iter()).any(|c| c.hash == hash && part_of(c.part) == MAIN);
    for c in f.check.iter().filter(|c| part_of(c.part) == key) {
        match twice(c.hash) {
            true => edits.remove(in_file(c), CHECK)?,
            false => edits.stand_check(&book, room, c, MAIN)?,
        }
    }
    for (_, entry) in standing(f).filter(|(at, _)| *at == key) {
        edits.stand(&book, room, entry, MAIN)?;
    }
    for g in f.grotto.iter().filter(|g| g.parts.contains(&key)) {
        // With none left, logic would lead its hole nowhere.
        ensure!(
            g.parts.len() > 1,
            "zone {key} is all there is of the grotto under the hole at {}: \
             redraw or rename it instead",
            g.mouth
        );
        let rest: Vec<String> = (g.parts.iter())
            .filter(|&&p| p != key)
            .map(|p| quote(&p.to_string()))
            .collect();
        let parts = format!("[{}]", rest.join(", "));
        edits.change(&g.origin, "[[grotto]]", vec![("parts", parts)], vec![]);
    }
    edits.write(dir, files)
}

/// Every entry of `f` that stands in a part, but its checks: the part,
/// where it's written and its table.
pub(super) fn standing(f: &RoomFile) -> impl Iterator<Item = (Key, (&Origin, &'static str))> {
    let flags = f.flag.iter().map(|e| (e.part, &e.origin, "[[flag]]"));
    (flags.chain(f.bean.iter().map(|e| (e.part, &e.origin, "[[bean]]"))))
        .chain(f.rupee.iter().map(|e| (e.part, &e.origin, "[[rupee]]")))
        .chain(f.level.iter().map(|e| (e.part, &e.origin, "[[level]]")))
        .chain(f.exit.iter().map(|e| (e.part, &e.origin, "[[exit]]")))
        .chain(f.arrival.iter().map(|e| (e.part, &e.origin, "[[arrival]]")))
        .map(|(part, o, table)| (part_of(part), (o, table)))
}

/// Puts the entry at `o` in zone `zone` of `room` (the room itself for
/// [`MAIN`]): its fields set and its keys dropped. An entry of yours
/// pins the zone's spot beside its letter, and says the room: with no
/// part of its own, the drawn one's under it would hold.
pub(super) fn zone(
    book: &Book,
    room: &Room,
    o: &Origin,
    zone: Key,
) -> Result<(Fields, Vec<&'static str>)> {
    zone_at(book, room, o, zone, None)
}

/// [`zone`], the zone's spot `at` when the same save moves it.
pub(super) fn zone_at(
    book: &Book,
    room: &Room,
    o: &Origin,
    zone: Key,
    at: Option<Point>,
) -> Result<(Fields, Vec<&'static str>)> {
    if zone == MAIN && is_baseline(&o.path) {
        return Ok((vec![], vec!["part", "part-at"]));
    }
    if zone == MAIN {
        return Ok((vec![("part", quote(&MAIN.to_string()))], vec!["part-at"]));
    }
    ensure!(
        room.file.parts().contains(&zone),
        "{} has no zone {zone}",
        room.leaf
    );
    let mut fields = vec![("part", quote(&zone.to_string()))];
    if !is_baseline(&o.path) {
        let spot = match at {
            Some(at) => at,
            None => pins::spot(&book.rooms, room, room.file.room, zone)?,
        };
        fields.push(("part-at", quote(&spot.to_string())));
    }
    Ok((fields, vec![]))
}

/// Puts exit `hash` of the room at `leaf` in zone `zone_`. Returns the
/// files written.
pub fn set_exit_zone(dir: &Path, leaf: &str, hash: u32, zone_: Key) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    let e = (room.file.exit.iter())
        .find(|e| e.hash == hash)
        .with_context(|| format!("{leaf} has no exit {hash:08x}"))?;
    let (fields, drop) = zone(&book, room, &e.origin, zone_)?;
    let mut edits = Edits::default();
    edits.change(&e.origin, "[[exit]]", fields, drop);
    edits.write(dir, files)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{deku, relinked};
    use super::super::{LinkEdit, NewLink, Rule, set_check};
    use super::*;
    use crate::rules::data;
    use crate::rules::rooms::Via;
    use crate::rules::rooms::edit::{LinkAt, room_at};
    use crate::rules::rooms::tree::DRAWN;
    use crate::rules::rooms::write::deku_scratch;

    /// A zone takes the next key, is refused deletion while a link names
    /// it, and gives its checks back to the room when it goes.
    #[test]
    fn a_zone_is_added_and_deleted_once_no_link_names_it() {
        needs_names!();
        let dir = deku_scratch("draw-zone", &[]);
        let book = Book::load_from(&dir).unwrap();
        let lobby = deku(&book, 0);
        let room = room_at(&book, &lobby).unwrap();
        let last = room.file.parts().into_iter().max().unwrap();
        let check = (room.file.check.iter())
            .find(|c| c.part.is_none())
            .unwrap()
            .hash;
        let key = add_zone(&dir, &lobby, "Fake Ledge", Point([1.0, 2.0, 3.0])).unwrap();
        assert_eq!(key, Key(last.0 + 1));
        let at = LinkAt {
            leaf: &lobby,
            from: MAIN,
            to: 0,
            to_part: key,
            via: Via::Climb,
        };
        let new = NewLink {
            at: LinkAt { ..at },
            needs: "always",
            why: "Fake climb",
            both: false,
        };
        relinked(&dir, LinkEdit::Add(new));
        let own = Rule::Own {
            needs: "bow".into(),
            why: "Fake shot".into(),
        };
        set_check(&dir, &lobby, check, MAIN, &own, key).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &lobby).unwrap();
        assert_eq!(room.file.part_names().get(&key), Some(&"Fake Ledge"));
        let c = room.file.check.iter().find(|c| c.hash == check).unwrap();
        assert_eq!(
            (c.part, c.needs.as_str(), c.guess),
            (Some(key), "bow", false)
        );
        let err = delete_zone(&dir, &lobby, key).unwrap_err().to_string();
        assert!(err.contains("links name zone"), "{err}");
        relinked(&dir, LinkEdit::Delete(at));
        delete_zone(&dir, &lobby, key).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &lobby).unwrap();
        assert!(!room.file.parts().contains(&key) && !room.file.part_names().contains_key(&key));
        let c = room.file.check.iter().find(|c| c.hash == check).unwrap();
        assert_eq!((c.part, c.needs.as_str()), (None, "bow"));
        set_check(&dir, &lobby, check, MAIN, &Rule::Kind, MAIN).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &lobby).unwrap();
        let c = room.file.check.iter().find(|c| c.hash == check).unwrap();
        assert!(!c.own(), "its kind's need again");
    }

    /// Deletes every link of `leaf`'s map that names its zone `key`.
    fn unlink(dir: &Path, leaf: &str, key: Key) {
        loop {
            let book = Book::load_from(dir).unwrap();
            let room = room_at(&book, leaf).unwrap();
            let n = room.file.room;
            let named = (book.rooms.iter().filter(|r| r.node == room.node)).find_map(|r| {
                let l = (r.file.link.iter())
                    .find(|l| (r.leaf == leaf && l.from == key) || (l.to, l.to_part) == (n, key))?;
                Some((r.leaf.clone(), l.clone()))
            });
            let Some((leaf, l)) = named else { return };
            let at = LinkAt {
                leaf: &leaf,
                from: l.from,
                to: l.to,
                to_part: l.to_part,
                via: l.via,
            };
            relinked(dir, LinkEdit::Delete(at));
        }
    }

    /// A zone added and deleted again leaves the files as they were,
    /// whatever `stand` put in it in between.
    fn comes_and_goes(dir: &Path, leaf: &str, stand: impl Fn(&mut Edits, &Room, String)) {
        let before = data::read(dir).unwrap();
        let key = add_zone(dir, leaf, "Fake Ledge", Point([1.0, 2.0, 3.0])).unwrap();
        let (files, book) = load(dir).unwrap();
        let mut edits = Edits::default();
        let part = quote(&key.to_string());
        stand(&mut edits, room_at(&book, leaf).unwrap(), part);
        edits.write(dir, files).unwrap();
        assert!(data::read(dir).unwrap() != before);
        delete_zone(dir, leaf, key).unwrap();
        assert!(data::read(dir).unwrap() == before, "{leaf}: as it was");
    }

    /// A bean, a rupee and a level standing in a zone go back to the room
    /// with it, and so does a check, but one the room has a copy of: the
    /// zone's goes.
    #[test]
    fn a_deleted_zones_things_go_back_to_the_room() {
        needs_names!();
        let dir = deku_scratch("draw-zone-things", &[]);
        let place = dir.join("areas/deku-tree/place.toml");
        let text = std::fs::read_to_string(&place).unwrap();
        let water = "[water]\nlevels = [\"low\", \"high\"]\nstart = \"high\"\n";
        std::fs::write(&place, format!("{text}\n{water}")).unwrap();
        let (files, book) = load(&dir).unwrap();
        let lobby = deku(&book, 0);
        let mut edits = Edits::default();
        for (table, lines) in [
            ("[[bean]]", "soil = 1"),
            ("[[rupee]]", "rupee = 2\npuzzle = \"fake-puzzle\""),
            ("[[level]]", "level = \"low\"\nmarker = 3"),
        ] {
            let rule = ["needs = \"always\"", "why = \"Fake\""];
            let lines = lines.lines().chain(rule).map(String::from).collect();
            edits.add(&lobby, "flags", table, lines);
        }
        edits.write(&dir, files).unwrap();
        comes_and_goes(&dir, &lobby, |edits, room, part| {
            let file = &room.file;
            let (beans, rupees, levels) = (&file.bean, &file.rupee, &file.level);
            let things = (beans.iter().map(|e| (&e.origin, "[[bean]]")))
                .chain(rupees.iter().map(|e| (&e.origin, "[[rupee]]")))
                .chain(levels.iter().map(|e| (&e.origin, "[[level]]")));
            let mut moved = 0;
            for (o, table) in things {
                edits.change(o, table, vec![("part", part.clone())], vec![]);
                moved += 1;
            }
            assert_eq!(moved, 3);
            let c = (file.check.iter())
                .find(|c| c.part.is_none() && !c.own())
                .unwrap();
            let lines = vec![format!("hash = {}", c.hash), format!("part = {part}")];
            edits.add(&room.leaf, "checks", "[[check]]", lines);
        });
    }

    /// The Deku Tree's lobby with a new zone, and in it a check with an
    /// entry of yours over the drawn one: its leaf, the zone and the check.
    fn yours_in_a_zone(dir: &Path) -> (String, Key, u64) {
        let book = Book::load_from(dir).unwrap();
        let leaf = deku(&book, 0);
        let room = room_at(&book, &leaf).unwrap();
        let hash = (room.file.check.iter())
            .find(|c| c.part.is_none() && !c.own() && c.origin.path.ends_with(DRAWN))
            .unwrap()
            .hash;
        let key = add_zone(dir, &leaf, "Fake Ledge", Point([1.0, 2.0, 3.0])).unwrap();
        set_check(dir, &leaf, hash, MAIN, &Rule::Kind, key).unwrap();
        let path = dir.join(&leaf).join("checks.toml");
        let hand = std::fs::read_to_string(&path).unwrap_or_default();
        let entry = format!(
            "# Fake note.\n\n[[check]]\nhash = {hash}\nneeds = \"bow\"\nwhy = \"Fake shot\"\n"
        );
        std::fs::write(&path, format!("{hand}{entry}")).unwrap();
        (leaf, key, hash)
    }

    fn check(dir: &Path, leaf: &str, hash: u64) -> Check {
        let book = Book::load_from(dir).unwrap();
        let room = room_at(&book, leaf).unwrap();
        (room.file.check.iter().find(|c| c.hash == hash).unwrap()).clone()
    }

    /// A check with an entry of yours over the drawn one leaves the zone
    /// too, and neither entry names it after.
    #[test]
    fn a_check_of_yours_leaves_a_deleted_zone() {
        needs_names!();
        let dir = deku_scratch("draw-zone-yours", &[]);
        let (leaf, key, hash) = yours_in_a_zone(&dir);
        delete_zone(&dir, &leaf, key).unwrap();
        let c = check(&dir, &leaf, hash);
        assert_eq!((part_of(c.part), c.needs.as_str()), (MAIN, "bow"));
        assert_eq!(part_of(c.replaced.unwrap().part), MAIN);
    }

    /// Its card puts it back in the room: with the zone only dropped from
    /// yours, the drawn one's under it would hold.
    #[test]
    fn a_check_of_yours_goes_back_to_the_room() {
        needs_names!();
        let dir = deku_scratch("draw-zone-back", &[]);
        let (leaf, key, hash) = yours_in_a_zone(&dir);
        assert_eq!(part_of(check(&dir, &leaf, hash).part), key);
        let own = Rule::Own {
            needs: "bow".into(),
            why: "Fake shot".into(),
        };
        set_check(&dir, &leaf, hash, key, &own, MAIN).unwrap();
        assert_eq!(part_of(check(&dir, &leaf, hash).part), MAIN);
    }

    /// A grotto of two zones loses the one deleted. Its last is refused.
    #[test]
    fn a_grotto_keeps_a_zone() {
        needs_names!();
        let dir = deku_scratch("draw-zone-grotto", &[]);
        let book = Book::load_from(&dir).unwrap();
        let (leaf, key) = (book.rooms.iter().filter(|r| r.drawn))
            .find_map(|r| {
                let g = r.file.grotto.iter().find(|g| g.parts.len() == 1)?;
                Some((r.leaf.clone(), g.parts[0]))
            })
            .expect("a moved map with a grotto");
        comes_and_goes(&dir, &leaf, |edits, room, part| {
            let g = (room.file.grotto.iter())
                .find(|g| g.parts == [key])
                .unwrap();
            let parts = format!("[\"{key}\", {part}]");
            edits.change(&g.origin, "[[grotto]]", vec![("parts", parts)], vec![]);
        });
        unlink(&dir, &leaf, key);
        let err = delete_zone(&dir, &leaf, key).unwrap_err().to_string();
        assert!(err.contains("all there is of the grotto"), "{err}");
    }

    /// The lobby with a zone nothing names: its leaf and the zone.
    fn unnamed_zone(dir: &Path) -> (String, Key) {
        let leaf = deku(&Book::load_from(dir).unwrap(), 0);
        let key = add_zone(dir, &leaf, "Fake Ledge", Point([1.0, 2.0, 3.0])).unwrap();
        let (files, book) = load(dir).unwrap();
        let f = &room_at(&book, &leaf).unwrap().file;
        let name = f.part_name.iter().find(|p| f.part_named(p) == Some(key));
        let mut edits = Edits::default();
        edits.take(&name.unwrap().origin, "[[part-name]]");
        edits.write(dir, files).unwrap();
        (leaf, key)
    }

    /// What zone `key` is called.
    fn zone_name(dir: &Path, leaf: &str, key: Key) -> Option<String> {
        let book = Book::load_from(dir).unwrap();
        let f = &room_at(&book, leaf).unwrap().file;
        f.part_names().get(&key).map(|n| (*n).to_owned())
    }

    #[test]
    fn a_zone_named_after_it_was_drawn_goes_with_its_name() {
        needs_names!();
        let dir = deku_scratch("draw-zone-name", &[]);
        let before = data::read(&dir).unwrap();
        let (leaf, key) = unnamed_zone(&dir);
        let wrote = crate::rules::rooms::edit::set_part_name(&dir, &leaf, key, "Fake Shelf");
        assert!(wrote.unwrap().ends_with("spots.drawn.toml"));
        assert_eq!(zone_name(&dir, &leaf, key).as_deref(), Some("Fake Shelf"));
        delete_zone(&dir, &leaf, key).unwrap();
        assert!(data::read(&dir).unwrap() == before, "as it was");
    }

    /// The name is in a hand file from before the move.
    #[test]
    fn a_zone_goes_with_the_name_a_hand_file_gives_it() {
        needs_names!();
        let dir = deku_scratch("draw-zone-hand-name", &[]);
        let (leaf, key) = unnamed_zone(&dir);
        let path = dir.join(&leaf).join("spots.toml");
        let hand = std::fs::read_to_string(&path).unwrap_or_default();
        let entry = format!(
            "# Fake note.\n\n[[part-name]]\npart = \"{key}\"\nat = \"1,2,3\"\nname = \"Fake Shelf\"\n"
        );
        std::fs::write(&path, format!("{hand}{entry}")).unwrap();
        assert_eq!(zone_name(&dir, &leaf, key).as_deref(), Some("Fake Shelf"));
        delete_zone(&dir, &leaf, key).unwrap();
        let left = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(!left.contains("Fake Shelf"), "{left}");
    }
}

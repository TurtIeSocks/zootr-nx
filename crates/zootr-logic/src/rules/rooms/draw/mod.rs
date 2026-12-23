//! The editor's writes to a hand-owned place (hand-owned places spec,
//! C1). A moved place's rooms are its `.drawn.toml` files: each writer
//! edits an entry where it's written, or adds one to its room's drawn
//! file, which needs no pins. A save is her review: the entry it writes
//! loses its `guess` mark. Nothing is written unless the whole tree
//! still loads with it.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use super::edit::{LinkAt, room_at};
use super::tree::{DRAWN, is_baseline};
use super::{Key, Link, MAIN, Point, Room, Via, part_of, pins, room_part};
use crate::logic::reviewed::{cleared, guessed};
use crate::rules::Book;
use crate::rules::data::{self, Origin};
use crate::rules::set::{entry_at, file_at, quote, set_lines, write_checked};
use crate::rules::switches::Switches;

mod checks;
mod outline;

pub use checks::set_check;
pub(super) use checks::set_checks;
pub use outline::{Outline, Sorted, Stands, Thing, outline_zone};

/// The data's files, by path, with their text.
type Files = Vec<(String, String)>;

/// Fields an edit sets, each `key = value`.
type Fields = Vec<(&'static str, String)>;

/// A new drawn file's first line.
const NEW: &str = "# Drawn in the editor (hand-owned places spec).\n";

/// A link to add: from part `from` of the room at `leaf`.
pub struct NewLink<'a> {
    pub at: LinkAt<'a>,
    pub needs: &'a str,
    pub why: &'a str,
    /// Also the link back, from the far end.
    pub both: bool,
}

/// A change to a link: each field given is set, the rest kept.
#[derive(Default)]
pub struct LinkChange {
    pub needs: Option<String>,
    pub why: Option<String>,
    pub via: Option<Via>,
    pub off: Option<bool>,
}

/// A check's rule: its kind's, or one of its own with a note.
pub enum Rule {
    Kind,
    Own { needs: String, why: String },
}

/// One change to an entry.
enum Op {
    /// Each field set and each key dropped.
    Set(Fields, Vec<&'static str>),
    Remove,
}

/// The changes of one save, written together: entries where they're
/// written, new ones at the end of their file.
#[derive(Default)]
struct Edits {
    at: Vec<(Origin, &'static str, Op)>,
    new: Vec<(String, &'static str, Vec<String>)>,
}

impl Edits {
    fn change(&mut self, o: &Origin, table: &'static str, fields: Fields, drop: Vec<&'static str>) {
        self.at.push((o.clone(), table, Op::Set(fields, drop)));
    }

    fn remove(&mut self, o: &Origin, table: &'static str) -> Result<()> {
        ensure!(
            o.path.ends_with(DRAWN),
            "{o}: an entry of yours over a drawn one: delete it there by hand"
        );
        self.take(o, table);
        Ok(())
    }

    /// Removes the entry at `o`, whichever file it's in.
    fn take(&mut self, o: &Origin, table: &'static str) {
        self.at.push((o.clone(), table, Op::Remove));
    }

    fn add(&mut self, leaf: &str, kind: &str, table: &'static str, lines: Vec<String>) {
        self.new
            .push((format!("{leaf}/{kind}{DRAWN}"), table, lines));
    }

    /// Applies every change to `files` and writes the files changed.
    fn write(self, dir: &Path, mut files: Files) -> Result<Vec<PathBuf>> {
        let mut at = self.at;
        // Each file's last entry first: no line one still to come starts on moves.
        at.sort_by(|(a, ..), (b, ..)| (&a.path, Reverse(a.line)).cmp(&(&b.path, Reverse(b.line))));
        let mut changed = BTreeSet::new();
        for (o, table, op) in at {
            let i = file_at(&files, &o.path)?;
            let range = entry_at(&files[i].1, table, o.line)
                .with_context(|| format!("no {table} at {o}"))?;
            let mut lines: Vec<String> = files[i].1.lines().map(String::from).collect();
            match op {
                Op::Set(fields, drop) => {
                    let mut range = range;
                    for key in drop {
                        let prefix = format!("{key} = ");
                        while let Some(l) = range.clone().find(|&l| lines[l].starts_with(&prefix)) {
                            lines.remove(l);
                            range.end -= 1;
                        }
                    }
                    set_lines(&mut lines, range, fields);
                }
                Op::Remove => {
                    lines.drain(with_its_comment(&lines, range));
                }
            }
            files[i].1 = lines.join("\n") + "\n";
            changed.insert(i);
        }
        for (path, table, lines) in self.new {
            let i = file_at(&files, &path).unwrap_or_else(|_| {
                files.push((path, NEW.to_owned()));
                files.len() - 1
            });
            files[i].1 = super::write::append(&files[i].1, table, &lines);
            changed.insert(i);
        }
        write_checked(dir, &files, &changed.into_iter().collect::<Vec<_>>())
    }
}

/// An entry's lines with the comment over it and one blank line beside.
fn with_its_comment(lines: &[String], range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let (mut start, mut end) = (range.start, range.end);
    while start > 0 && lines[start - 1].trim_start().starts_with('#') {
        start -= 1;
    }
    let blank = |i: usize| lines.get(i).is_some_and(|l| l.trim().is_empty());
    if blank(end) {
        end += 1;
    } else if start > 0 && blank(start - 1) {
        start -= 1;
    }
    start..end
}

/// The tree under `dir` and the book it loads.
fn load(dir: &Path) -> Result<(Files, Book)> {
    let files = data::read(dir)?;
    let book = Book::from_tree(&data::pairs(&files))?;
    Ok((files, book))
}

/// `needs` as `room`'s files keep it: each switch named by its hash.
pub(super) fn kept(book: &Book, room: &Room, needs: &str) -> Result<String> {
    let place = book.places.iter().find(|p| p.holds(&room.node));
    Switches::of(book, place).store(needs)
}

/// The room at `leaf`, its place moved.
fn drawn<'b>(book: &'b Book, leaf: &str) -> Result<&'b Room> {
    let room = room_at(book, leaf)?;
    ensure!(room.drawn, "{leaf}: move this place first");
    Ok(room)
}

/// Room `n` of `room`'s map.
fn room_no<'b>(book: &'b Book, room: &Room, n: u32) -> Result<&'b Room> {
    (book.rooms.iter())
        .find(|r| r.node == room.node && r.file.room == n)
        .with_context(|| format!("{} has no room {n}", room.node))
}

/// The link `at` names.
fn link<'b>(room: &'b Room, at: &LinkAt) -> Result<&'b Link> {
    let key = (at.from, at.to, at.to_part, at.via);
    (room.file.link.iter())
        .find(|l| (l.from, l.to, l.to_part, l.via) == key)
        .with_context(|| {
            let to = room_part(at.to, at.to_part);
            format!("{} has no link to {to} by {}", at.leaf, at.via.word())
        })
}

/// The link back along `l` from `room`: from its far end to its near
/// one by the same way, with whether the two are a pair (one rule).
fn back<'b>(book: &'b Book, room: &Room, l: &Link) -> Result<(&'b Room, Option<(&'b Link, bool)>)> {
    let far = room_no(book, room, l.to)?;
    let key = (l.to_part, room.file.room, l.from, l.via);
    let found = (far.file.link.iter()).find(|b| (b.from, b.to, b.to_part, b.via) == key);
    Ok((
        far,
        found.map(|b| (b, b.needs == l.needs && b.off == l.off)),
    ))
}

/// A drawn link's lines.
fn link_lines(from: Key, to: u32, to_part: Key, via: Via, needs: &str, why: &str) -> Vec<String> {
    let to = match to_part {
        MAIN => to.to_string(),
        _ => quote(&room_part(to, to_part)),
    };
    let from = (from != MAIN).then(|| format!("from = {}", quote(&from.to_string())));
    (from.into_iter())
        .chain([
            format!("to = {to}"),
            format!("needs = {}", quote(needs)),
            format!("via = {}", quote(via.word())),
            format!("why = {}", quote(why)),
        ])
        .collect()
}

/// Adds a link, and the link back from its far end when `both`: a new
/// one, or the one there given this one's rule. Returns the files
/// written.
pub fn add_link(dir: &Path, new: &NewLink) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let at = &new.at;
    let room = drawn(&book, at.leaf)?;
    ensure!(
        room.file.parts().contains(&at.from),
        "{} has no part {}",
        at.leaf,
        at.from
    );
    let far = room_no(&book, room, at.to)?;
    ensure!(
        far.file.parts().contains(&at.to_part),
        "{} has no part {}",
        far.leaf,
        at.to_part
    );
    let n = room.file.room;
    ensure!(
        (n, at.from) != (at.to, at.to_part),
        "a link leads somewhere else"
    );
    let needs = &kept(&book, room, new.needs)?;
    let mut edits = Edits::default();
    let lines = link_lines(at.from, at.to, at.to_part, at.via, needs, new.why);
    edits.add(at.leaf, "links", "[[link]]", lines);
    if new.both {
        let key = (at.to_part, n, at.from, at.via);
        match (far.file.link.iter()).find(|b| (b.from, b.to, b.to_part, b.via) == key) {
            Some(b) => edits.change(&b.origin, "[[link]]", rule(needs, new.why), saved(&[])),
            None => {
                let lines = link_lines(at.to_part, n, at.from, at.via, needs, new.why);
                edits.add(&far.leaf, "links", "[[link]]", lines);
            }
        }
    }
    edits.write(dir, files)
}

/// A rule and its note as fields.
fn rule(needs: &str, why: &str) -> Fields {
    vec![("needs", quote(needs)), ("why", quote(why))]
}

/// The keys a save drops: `drop`, and the `guess` mark.
fn saved(drop: &[&'static str]) -> Vec<&'static str> {
    [drop, &["guess"]].concat()
}

/// Changes link `at`, and the link back with it while the two are a
/// pair. Returns the files written.
pub fn change_link(dir: &Path, at: &LinkAt, change: &LinkChange) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, at.leaf)?;
    let l = link(room, at)?;
    let mut fields = vec![];
    if let Some(needs) = &change.needs {
        fields.push(("needs", quote(&kept(&book, room, needs)?)));
    }
    fields.extend(change.why.as_deref().map(|w| ("why", quote(w))));
    fields.extend(change.via.map(|v| ("via", quote(v.word()))));
    fields.extend(change.off.filter(|&o| o).map(|_| ("off", "true".into())));
    let drop = saved(if change.off == Some(false) {
        &["off"]
    } else {
        &[]
    });
    let mut edits = Edits::default();
    edits.change(&l.origin, "[[link]]", fields.clone(), drop.clone());
    if let (_, Some((b, true))) = back(&book, room, l)? {
        edits.change(&b.origin, "[[link]]", fields, drop);
    }
    edits.write(dir, files)
}

/// Makes link `at` go both ways, writing the link back with its rule,
/// or one way, removing the link back while the two are a pair. Returns
/// the files written.
pub fn set_both(dir: &Path, at: &LinkAt, both: bool) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, at.leaf)?;
    let l = link(room, at)?;
    let mut edits = Edits::default();
    match (both, back(&book, room, l)?) {
        (true, (far, None)) => {
            let mut lines = link_lines(l.to_part, room.file.room, l.from, l.via, &l.needs, &l.why);
            lines.extend(l.off.then(|| "off = true".to_owned()));
            edits.add(&far.leaf, "links", "[[link]]", lines);
        }
        (true, (_, Some((b, _)))) => {
            let mut fields = rule(&l.needs, &l.why);
            fields.extend(l.off.then(|| ("off", "true".into())));
            edits.change(
                &b.origin,
                "[[link]]",
                fields,
                saved(if l.off { &[] } else { &["off"] }),
            );
        }
        (false, (_, Some((b, true)))) => edits.remove(&b.origin, "[[link]]")?,
        (false, (far, _)) => bail!("{} has no link back that pairs with it", far.leaf),
    }
    edits.write(dir, files)
}

/// Deletes link `at`, and the link back while the two are a pair.
/// Returns the files written.
pub fn delete_link(dir: &Path, at: &LinkAt) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, at.leaf)?;
    let l = link(room, at)?;
    let mut edits = Edits::default();
    edits.remove(&l.origin, "[[link]]")?;
    if let (_, Some((b, true))) = back(&book, room, l)? {
        edits.remove(&b.origin, "[[link]]")?;
    }
    edits.write(dir, files)
}

/// Adds a zone named `name` to the room at `leaf`, its spot `at`: the
/// next key after the room's highest, never a freed one between.
/// Returns its key.
pub fn add_zone(dir: &Path, leaf: &str, name: &str, at: Point) -> Result<Key> {
    let name = name.trim();
    ensure!(!name.is_empty(), "a zone's name says something");
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    let last = room.file.parts().into_iter().max().unwrap_or(MAIN);
    let key = Key(last.0 + 1);
    let mut edits = Edits::default();
    let part = format!("key = {}", quote(&key.to_string()));
    let lines = vec![
        part,
        format!("at = {}", quote(&at.to_string())),
        format!("why = {}", quote(name)),
    ];
    edits.add(leaf, "spots", "[[part]]", lines);
    add_name(&mut edits, leaf, key, name);
    edits.write(dir, files)?;
    Ok(key)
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
pub(super) fn name_part(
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
    let mut back = vec![];
    for c in f.check.iter().filter(|c| part_of(c.part) == key) {
        match twice(c.hash) {
            true => edits.remove(&c.origin, "[[check]]")?,
            false => back.push((&c.origin, "[[check]]", c.part)),
        }
    }
    back.extend(f.flag.iter().map(|e| (&e.origin, "[[flag]]", e.part)));
    back.extend(f.bean.iter().map(|e| (&e.origin, "[[bean]]", e.part)));
    back.extend(f.rupee.iter().map(|e| (&e.origin, "[[rupee]]", e.part)));
    back.extend(f.level.iter().map(|e| (&e.origin, "[[level]]", e.part)));
    back.extend(f.exit.iter().map(|e| (&e.origin, "[[exit]]", e.part)));
    back.extend(f.arrival.iter().map(|e| (&e.origin, "[[arrival]]", e.part)));
    for (o, table, _) in (back.into_iter()).filter(|(.., p)| part_of(*p) == key) {
        // An entry of yours says the room: with no part of its own, the
        // drawn one's under it holds.
        let (room, drop) = match o.path.ends_with(DRAWN) {
            true => (vec![], vec!["part", "part-at"]),
            false => (vec![("part", quote(&MAIN.to_string()))], vec!["part-at"]),
        };
        edits.change(o, table, room, drop);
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

/// Puts the entry at `o` in zone `zone` of `room` (the room itself for
/// [`MAIN`]): its fields set and its keys dropped. An entry of yours
/// pins the zone's spot beside its letter.
fn zone(book: &Book, room: &Room, o: &Origin, zone: Key) -> Result<(Fields, Vec<&'static str>)> {
    zone_at(book, room, o, zone, None)
}

/// [`zone`], the zone's spot `at` when the same save moves it.
fn zone_at(
    book: &Book,
    room: &Room,
    o: &Origin,
    zone: Key,
    at: Option<Point>,
) -> Result<(Fields, Vec<&'static str>)> {
    if zone == MAIN {
        return Ok((vec![], vec!["part", "part-at"]));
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

/// Sets switch `hash` of the room at `leaf`: its rule and its zone.
/// Returns the files written.
pub fn set_switch(
    dir: &Path,
    leaf: &str,
    hash: u32,
    needs: &str,
    zone_: Key,
) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    let f = (room.file.flag.iter())
        .find(|f| f.hash == hash)
        .with_context(|| format!("{leaf} has no switch {hash:08x}"))?;
    let (mut fields, drop) = zone(&book, room, &f.origin, zone_)?;
    fields.push(("needs", quote(&kept(&book, room, needs)?)));
    let mut edits = Edits::default();
    edits.change(&f.origin, "[[flag]]", fields, saved(&drop));
    edits.write(dir, files)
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

/// An entry the editor marks reviewed.
pub enum Entry<'a> {
    Link(LinkAt<'a>),
    Check {
        leaf: &'a str,
        hash: u64,
        part: Key,
    },
    Switch {
        leaf: &'a str,
        hash: u32,
    },
    /// Every entry of the room at its leaf.
    Room(&'a str),
}

/// Marks `entry` reviewed: it loses its `guess` mark. Returns the files
/// written.
pub fn review(dir: &Path, entry: &Entry) -> Result<Vec<PathBuf>> {
    let (mut files, book) = load(dir)?;
    let origins: Vec<&Origin> = match entry {
        Entry::Link(at) => vec![&link(drawn(&book, at.leaf)?, at)?.origin],
        Entry::Check { leaf, hash, part } => {
            let room = drawn(&book, leaf)?;
            let c = (room.file.check.iter())
                .find(|c| c.hash == *hash && part_of(c.part) == *part)
                .with_context(|| format!("{leaf} has no check {hash} in {part}"))?;
            vec![&c.origin]
        }
        Entry::Switch { leaf, hash } => {
            let room = drawn(&book, leaf)?;
            let f = (room.file.flag.iter())
                .find(|f| f.hash == *hash)
                .with_context(|| format!("{leaf} has no switch {hash:08x}"))?;
            vec![&f.origin]
        }
        Entry::Room(leaf) => guessed(drawn(&book, leaf)?),
    };
    let mut changed = vec![];
    for (path, text) in cleared(&files, &origins)? {
        let i = file_at(&files, &path)?;
        files[i].1 = text;
        changed.push(i);
    }
    write_checked(dir, &files, &changed)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::write::{derived_scratch, scratch};
    use super::*;

    /// The leaf of the moved Deku Tree's room `n`.
    pub(super) fn deku(book: &Book, n: u32) -> String {
        (book.rooms.iter())
            .find(|r| r.drawn && r.leaf.contains(Area::DekuTree.word()) && r.file.room == n)
            .expect("the Deku Tree moved")
            .leaf
            .clone()
    }

    fn found(book: &Book, leaf: &str, at: (Key, u32, Key, Via)) -> Option<Link> {
        let room = room_at(book, leaf).unwrap();
        (room.file.link.iter())
            .find(|l| (l.from, l.to, l.to_part, l.via) == at)
            .cloned()
    }

    #[test]
    fn a_place_not_moved_is_refused() {
        needs_names!();
        let dir = derived_scratch("draw-unmoved");
        let book = Book::load_from(&dir).unwrap();
        let leaf = (book.rooms.iter())
            .find(|r| r.live && !r.drawn)
            .unwrap()
            .leaf
            .clone();
        let err = add_zone(&dir, &leaf, "Fake Ledge", Point([0.0; 3])).unwrap_err();
        assert!(err.to_string().contains("move this place first"), "{err}");
    }

    /// A link added both ways is a pair: a change reaches both, one way
    /// takes the link back away, and deleting it leaves the files as
    /// they were.
    #[test]
    fn a_link_both_ways_changes_and_goes_as_a_pair() {
        needs_names!();
        let dir = scratch("draw-link");
        let before = data::read(&dir).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let (lobby, next) = (deku(&book, 0), deku(&book, 1));
        let at = LinkAt {
            leaf: &lobby,
            from: MAIN,
            to: 1,
            to_part: MAIN,
            via: Via::Ride,
        };
        let new = NewLink {
            at: LinkAt { ..at },
            needs: "bombs",
            why: "Fake ride",
            both: true,
        };
        add_link(&dir, &new).unwrap();
        let (there, back_) = ((MAIN, 1, MAIN, Via::Ride), (MAIN, 0, MAIN, Via::Ride));
        let pair = |dir: &Path| {
            let book = Book::load_from(dir).unwrap();
            (found(&book, &lobby, there), found(&book, &next, back_))
        };
        let (l, b) = pair(&dir);
        let (l, b) = (l.unwrap(), b.unwrap());
        assert_eq!((l.needs.as_str(), b.needs.as_str()), ("bombs", "bombs"));
        assert!(!l.guess && !b.guess);
        let change = LinkChange {
            needs: Some("bow".into()),
            off: Some(true),
            ..Default::default()
        };
        change_link(&dir, &at, &change).unwrap();
        let (l, b) = pair(&dir);
        let (l, b) = (l.unwrap(), b.unwrap());
        assert_eq!((l.needs.as_str(), b.needs.as_str()), ("bow", "bow"));
        assert!(l.off && b.off);
        set_both(&dir, &at, false).unwrap();
        assert!(matches!(pair(&dir), (Some(_), None)));
        set_both(&dir, &at, true).unwrap();
        let b = pair(&dir).1.unwrap();
        assert!(b.needs == "bow" && b.off);
        delete_link(&dir, &at).unwrap();
        assert!(
            data::read(&dir).unwrap() == before,
            "the files as they were"
        );
    }

    /// A zone takes the next key, is refused deletion while a link names
    /// it, and gives its checks back to the room when it goes.
    #[test]
    fn a_zone_is_added_and_deleted_once_no_link_names_it() {
        needs_names!();
        let dir = scratch("draw-zone");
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
        add_link(&dir, &new).unwrap();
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
        delete_link(&dir, &at).unwrap();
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
            delete_link(dir, &at).unwrap();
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
        let dir = scratch("draw-zone-things");
        let (files, book) = load(&dir).unwrap();
        // The data's one drawn bean stands in a zone already.
        let mut edits = Edits::default();
        let bean = ["soil = 1", "needs = \"always\"", "why = \"Fake bean\""];
        edits.add(
            &deku(&book, 0),
            "flags",
            "[[bean]]",
            bean.map(String::from).into(),
        );
        edits.write(&dir, files).unwrap();
        let book = Book::load_from(&dir).unwrap();
        type Things = fn(&Room) -> Vec<(&Origin, &'static str)>;
        let kinds: [Things; 3] = [
            |r| {
                let own = r.file.bean.iter().filter(|e| e.part.is_none());
                own.map(|e| (&e.origin, "[[bean]]")).collect()
            },
            |r| {
                let own = r.file.rupee.iter().filter(|e| e.part.is_none());
                own.map(|e| (&e.origin, "[[rupee]]")).collect()
            },
            |r| {
                let own = r.file.level.iter().filter(|e| e.part.is_none());
                own.map(|e| (&e.origin, "[[level]]")).collect()
            },
        ];
        for things in kinds {
            let room = (book.rooms.iter())
                .find(|r| r.drawn && !things(r).is_empty())
                .expect("a moved room with one of the kind");
            comes_and_goes(&dir, &room.leaf, |edits, room, part| {
                for (o, table) in things(room) {
                    edits.change(o, table, vec![("part", part.clone())], vec![]);
                }
            });
        }
        comes_and_goes(&dir, &deku(&book, 0), |edits, room, part| {
            let c = (room.file.check.iter())
                .find(|c| c.part.is_none() && !c.own())
                .unwrap();
            let lines = vec![format!("hash = {}", c.hash), format!("part = {part}")];
            edits.add(&room.leaf, "checks", "[[check]]", lines);
        });
    }

    /// A check with an entry of yours over the drawn one leaves the zone
    /// too.
    #[test]
    fn a_check_of_yours_leaves_a_deleted_zone() {
        needs_names!();
        let dir = scratch("draw-zone-yours");
        let book = Book::load_from(&dir).unwrap();
        let leaf = deku(&book, 0);
        let room = room_at(&book, &leaf).unwrap();
        let hash = (room.file.check.iter())
            .find(|c| c.part.is_none() && !c.own() && c.origin.path.ends_with(DRAWN))
            .unwrap()
            .hash;
        let key = add_zone(&dir, &leaf, "Fake Ledge", Point([1.0, 2.0, 3.0])).unwrap();
        set_check(&dir, &leaf, hash, MAIN, &Rule::Kind, key).unwrap();
        let path = dir.join(&leaf).join("checks.toml");
        let hand = std::fs::read_to_string(&path).unwrap_or_default();
        let entry = format!(
            "# Fake note.\n\n[[check]]\nhash = {hash}\nneeds = \"bow\"\nwhy = \"Fake shot\"\n"
        );
        std::fs::write(&path, format!("{hand}{entry}")).unwrap();
        delete_zone(&dir, &leaf, key).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &leaf).unwrap();
        let c = room.file.check.iter().find(|c| c.hash == hash).unwrap();
        assert_eq!((part_of(c.part), c.needs.as_str()), (MAIN, "bow"));
    }

    /// A grotto of two zones loses the one deleted. Its last is refused.
    #[test]
    fn a_grotto_keeps_a_zone() {
        needs_names!();
        let dir = scratch("draw-zone-grotto");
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

    /// A zone named after it was drawn, or in a hand file from before the
    /// move, is deleted with its name.
    #[test]
    fn a_zone_goes_with_its_name_whichever_file_has_it() {
        needs_names!();
        let dir = scratch("draw-zone-name");
        let book = Book::load_from(&dir).unwrap();
        let leaf = deku(&book, 0);
        let unnamed = |dir: &Path| {
            let key = add_zone(dir, &leaf, "Fake Ledge", Point([1.0, 2.0, 3.0])).unwrap();
            let (files, book) = load(dir).unwrap();
            let f = &room_at(&book, &leaf).unwrap().file;
            let name = f.part_name.iter().find(|p| f.part_named(p) == Some(key));
            let mut edits = Edits::default();
            edits.take(&name.unwrap().origin, "[[part-name]]");
            edits.write(dir, files).unwrap();
            key
        };
        let name = |dir: &Path, key: Key| {
            let book = Book::load_from(dir).unwrap();
            let f = &room_at(&book, &leaf).unwrap().file;
            f.part_names().get(&key).map(|n| (*n).to_owned())
        };
        let before = data::read(&dir).unwrap();
        let key = unnamed(&dir);
        let wrote = crate::rules::rooms::edit::set_part_name(&dir, &leaf, key, "Fake Shelf");
        assert!(wrote.unwrap().ends_with("spots.drawn.toml"));
        assert_eq!(name(&dir, key).as_deref(), Some("Fake Shelf"));
        delete_zone(&dir, &leaf, key).unwrap();
        assert!(data::read(&dir).unwrap() == before, "as it was");

        let key = unnamed(&dir);
        let path = dir.join(&leaf).join("spots.toml");
        let hand = std::fs::read_to_string(&path).unwrap_or_default();
        let entry = format!(
            "# Fake note.\n\n[[part-name]]\npart = \"{key}\"\nat = \"1,2,3\"\nname = \"Fake Shelf\"\n"
        );
        std::fs::write(&path, format!("{hand}{entry}")).unwrap();
        assert_eq!(name(&dir, key).as_deref(), Some("Fake Shelf"));
        delete_zone(&dir, &leaf, key).unwrap();
        assert_eq!(name(&dir, key), None);
    }

    /// A rule typed with a switch's name is kept by the switch's hash.
    #[test]
    fn a_switch_typed_by_name_is_kept_by_its_hash() {
        needs_names!();
        let dir = scratch("draw-switch");
        let book = Book::load_from(&dir).unwrap();
        let lobby = deku(&book, 0);
        let room = room_at(&book, &lobby).unwrap();
        let place = book.places.iter().find(|p| p.holds(&room.node));
        let (hash, name) = Switches::of(&book, place)
            .names()
            .next()
            .map(|(h, n)| (h, n.to_owned()))
            .unwrap();
        let at = LinkAt {
            leaf: &lobby,
            from: MAIN,
            to: 1,
            to_part: MAIN,
            via: Via::Ride,
        };
        let needs = format!("switch:{name}");
        let new = NewLink {
            at: LinkAt { ..at },
            needs: &needs,
            why: "Fake ride",
            both: false,
        };
        add_link(&dir, &new).unwrap();
        let l = found(
            &Book::load_from(&dir).unwrap(),
            &lobby,
            (MAIN, 1, MAIN, Via::Ride),
        )
        .unwrap();
        assert_eq!(l.needs, format!("flag:#{hash:08x}"));
    }

    /// One entry reviewed loses its mark alone; a room reviewed, all its
    /// entries'.
    #[test]
    fn review_clears_one_entrys_mark_or_a_rooms() {
        needs_names!();
        let dir = scratch("draw-review");
        let book = Book::load_from(&dir).unwrap();
        let room = (book.rooms.iter())
            .find(|r| r.drawn && r.file.link.iter().filter(|l| l.guess).count() > 1)
            .expect("a moved room with two links unreviewed");
        let leaf = room.leaf.clone();
        let l = room.file.link.iter().find(|l| l.guess).unwrap();
        let at = LinkAt {
            leaf: &leaf,
            from: l.from,
            to: l.to,
            to_part: l.to_part,
            via: l.via,
        };
        let marks =
            |dir: &Path| guessed(room_at(&Book::load_from(dir).unwrap(), &leaf).unwrap()).len();
        let had = marks(&dir);
        review(&dir, &Entry::Link(at)).unwrap();
        assert_eq!(marks(&dir), had - 1);
        review(&dir, &Entry::Room(&leaf)).unwrap();
        assert_eq!(marks(&dir), 0);
    }
}

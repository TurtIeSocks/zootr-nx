//! The editor's writes to a hand-owned place (hand-owned places spec,
//! C1). A moved place's rooms are its `.drawn.toml` files: each writer
//! edits an entry where it's written, or adds one to its room's drawn
//! file, which needs no pins. A save is her review: the entry it writes
//! loses its `guess` mark. Nothing is written unless the whole tree
//! still loads with it.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result, bail, ensure};
use zootr_game::lock;

use super::edit::{LinkAt, room_at};
use super::tree::DRAWN;
use super::{Ends, Key, Link, MAIN, Room, Via, room_part, rule as rule_of};
use crate::logic::reviewed::{cleared, guessed};
use crate::rules::Book;
use crate::rules::data::{self, Origin};
use crate::rules::set::{by_path_last_first, entry_at, file_at, file_or_new, quote, set_lines};
use crate::rules::switches::Switches;

mod ages;
mod batch;
mod checks;
mod clear;
mod covered;
mod cut;
mod drafts;
mod fetched;
mod heights;
mod homes;
mod join;
mod outline;
mod place;
mod save;
mod zones;

pub use ages::{
    AgeZone, link_both_ages, other_age, share_zone, split_zone, zone_both_ages, zones_of,
};
pub use batch::Batch;
pub use checks::set_check;
pub(super) use checks::set_checks;
pub use clear::{Clears, Kept, clear, clears, stays};
pub use covered::covered;
pub use cut::Half;
pub use drafts::{DRAFTED, DraftLink, linked};
pub use fetched::{DraftCheck, drop_fetched, fetches_covered, may_fetch};
pub use heights::Known;
pub use join::{joinable, links_between, zone_name};
pub use outline::{OnMap, Outline, Sorted, Stands, Thing, outline_zone};
pub use save::{Undo, recorded, save};
pub(super) use zones::name_part;
pub use zones::{add_zone, delete_zone, set_exit_zone};
use zones::{standing, zone, zone_at};

/// The data's files, by path, with their text.
pub type Files = Vec<(String, String)>;

/// Fields an edit sets, each `key = value`.
type Fields = Vec<(&'static str, String)>;

/// A new drawn file's first line.
const NEW: &str = "# Drawn in the editor (hand-owned places spec).\n";

/// A link to add: from part `from` of the room at `leaf`. A walk goes the
/// way its rule says ([`Via::after`]).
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
    /// None: the one its rule says, once that changes ([`Via::after`]).
    pub via: Option<Via>,
    pub off: Option<bool>,
    pub back: Back,
}

/// Whether a link's change is made to the link back too.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Back {
    /// While the two are a pair: one rule, and both on or both off.
    #[default]
    Paired,
    /// Whatever it says now.
    Too,
    Alone,
}

/// One edit to a map's links.
pub enum LinkEdit<'a> {
    /// A new link, and the link back from its far end when it's `both`: a
    /// new one, or the one there given this one's rule.
    Add(NewLink<'a>),
    Change(LinkAt<'a>, LinkChange),
    /// Whether the link goes both ways, writing the link back with its
    /// rule, or one way, removing the link back while the two are a pair.
    Both(LinkAt<'a>, bool),
    /// The link gone, and the link back while the two are a pair.
    Delete(LinkAt<'a>),
    /// Whether the link is of both ages, or each age's is its own.
    Ages(LinkAt<'a>, bool),
    /// Where its arrow is on the map, and that of the link back while the
    /// two are a pair, or none, where the map picks.
    Place(LinkAt<'a>, Option<Ends>),
    /// Drafts of one map, each a guess: at least one of the two.
    Draft(&'a [DraftLink<'a>], &'a [DraftCheck<'a>]),
}

impl LinkEdit<'_> {
    /// The room of `book` its link leaves from.
    pub fn room<'b>(&self, book: &'b Book) -> Result<&'b Room> {
        let at = match self {
            LinkEdit::Add(new) => &new.at,
            LinkEdit::Draft(links, checks) => {
                let checks = checks.first().map(|c| c.leaf);
                let leaf = links.first().map(|l| l.at.leaf).or(checks);
                return drawn(book, leaf.context("no drafts")?);
            }
            LinkEdit::Change(at, _)
            | LinkEdit::Both(at, _)
            | LinkEdit::Ages(at, _)
            | LinkEdit::Place(at, _)
            | LinkEdit::Delete(at) => at,
        };
        drawn(book, at.leaf)
    }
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
    /// The last key given a zone added, by its room's leaf.
    last: BTreeMap<String, Key>,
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

    /// Makes `more` after these.
    fn extend(&mut self, more: Edits) {
        self.at.extend(more.at);
        self.new.extend(more.new);
        self.last.extend(more.last);
    }

    /// The key the next zone added to `room` takes: the one after its
    /// highest.
    fn next_key(&self, room: &Room) -> Key {
        let had = room.file.parts().into_iter().max();
        let last = had.max(self.last.get(&room.leaf).copied());
        Key(last.unwrap_or(MAIN).0 + 1)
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
    fn write(self, dir: &Path, files: Files) -> Result<Vec<PathBuf>> {
        save(dir, &files, &self.apply(files.clone())?)
    }

    /// `files` with every change made.
    fn apply(self, mut files: Files) -> Result<Files> {
        let mut at = self.at;
        at.sort_by(|(a, ..), (b, ..)| by_path_last_first(a, b));
        for (o, table, op) in at {
            let i = file_at(&files, &o.path)?;
            let range = entry_at(&files[i].1, table, o.line)
                .with_context(|| format!("no {table} at {o}"))?;
            let mut lines: Vec<String> = files[i].1.lines().map(String::from).collect();
            match op {
                Op::Set(fields, drop) => {
                    let mut range = range;
                    for key in drop {
                        while let Some(value) = value_at(&lines, range.clone(), key) {
                            range.end -= value.len();
                            lines.drain(value);
                        }
                    }
                    set_lines(&mut lines, range, fields);
                }
                Op::Remove => {
                    lines.drain(with_its_comment(&lines, range));
                }
            }
            files[i].1 = lines.join("\n") + "\n";
        }
        for (path, table, lines) in self.new {
            let i = file_or_new(&mut files, path, NEW);
            files[i].1 = super::write::append(&files[i].1, table, &lines);
        }
        Ok(files)
    }
}

/// The lines `key`'s value takes in an entry's `range`: an array may run
/// over several.
fn value_at(lines: &[String], range: Range<usize>, key: &str) -> Option<Range<usize>> {
    let prefix = format!("{key} = ");
    let at = range.clone().find(|&l| lines[l].starts_with(&prefix))?;
    let end = match lines[at].ends_with('[') {
        true => range
            .clone()
            .skip(at - range.start)
            .find(|&l| lines[l] == "]")?,
        false => at,
    };
    Some(at..end + 1)
}

/// An entry's lines with the comment over it and one blank line beside.
fn with_its_comment(lines: &[String], range: Range<usize>) -> Range<usize> {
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
pub fn load(dir: &Path) -> Result<(Files, Book)> {
    let files = data::read(dir)?;
    let book = parsed(&files)?;
    Ok((files, book))
}

/// The tree last parsed, with its book.
static LAST: Mutex<Option<(Files, Book)>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    /// How many trees this thread has parsed.
    static PARSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The book `files` load. The last one is kept: a save of many zones asks
/// for the tree it just wrote before each next edit, and a parse takes far
/// longer than telling the files are the same.
pub(in crate::rules) fn parsed(files: &[(String, String)]) -> Result<Book> {
    if let Some((had, book)) = &*lock(&LAST)
        && had == files
    {
        return Ok(book.clone());
    }
    #[cfg(test)]
    PARSES.set(PARSES.get() + 1);
    let book = Book::from_tree(&data::pairs(files))?;
    *lock(&LAST) = Some((files.to_vec(), book.clone()));
    Ok(book)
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
pub(super) fn link<'b>(room: &'b Room, at: &LinkAt) -> Result<&'b Link> {
    (room.file.link((at.from, at.to, at.to_part, at.via))).with_context(|| {
        let to = room_part(at.to, at.to_part);
        format!("{} has no link to {to} by {}", at.leaf, at.via.word())
    })
}

/// The link back along `l` from `room`: from its far end to its near
/// one by the same way, with whether the two are a pair (one rule).
fn back<'b>(book: &'b Book, room: &Room, l: &Link) -> Result<(&'b Room, Option<(&'b Link, bool)>)> {
    let far = room_no(book, room, l.to)?;
    let found = far.file.link((l.to_part, room.file.room, l.from, l.via));
    Ok((
        far,
        found.map(|b| (b, b.needs == l.needs && b.off == l.off)),
    ))
}

/// A link's `to` as a drawn file writes it.
fn far_end(to: u32, to_part: Key) -> String {
    match to_part {
        MAIN => to.to_string(),
        _ => quote(&room_part(to, to_part)),
    }
}

/// A drawn link's lines.
fn link_lines(from: Key, to: u32, to_part: Key, via: Via, needs: &str, why: &str) -> Vec<String> {
    let from = (from != MAIN).then(|| format!("from = {}", quote(&from.to_string())));
    (from.into_iter())
        .chain([
            format!("to = {}", far_end(to, to_part)),
            format!("needs = {}", quote(needs)),
            format!("via = {}", quote(via.word())),
            format!("why = {}", quote(why)),
        ])
        .collect()
}

/// `files`, which `book` was read from, with `edit` made, on the other
/// age's map too for a link of both.
pub fn relink(files: Files, book: &Book, edit: &LinkEdit) -> Result<Files> {
    let new = match edit {
        LinkEdit::Add(new) => Some(LinkEdit::Add(NewLink {
            at: its_way(book, &new.at, new.needs)?,
            ..*new
        })),
        _ => None,
    };
    let edit = new.as_ref().unwrap_or(edit);
    let edits = match edit {
        LinkEdit::Add(new) => add_link(book, &new.at, new.needs, new.why, new.both),
        LinkEdit::Draft(links, checks) => drafts::draft_links(book, links).and_then(|mut edits| {
            edits.extend(fetched::draft_checks(book, checks)?);
            Ok(edits)
        }),
        LinkEdit::Change(at, change) => change_link(book, at, change),
        LinkEdit::Both(at, both) => set_both(book, at, *both),
        LinkEdit::Delete(at) => delete_link(book, at),
        LinkEdit::Ages(at, both) => ages::set_ages(book, at, *both),
        LinkEdit::Place(at, ends) => place::place(book, at, *ends),
    };
    let mut edits = edits?;
    if let Some(too) = ages::too(book, edit)? {
        edits.extend(too);
    }
    edits.apply(files)
}

/// New link `at` going the way its rule `needs` says.
fn its_way<'a>(book: &Book, at: &LinkAt<'a>, needs: &str) -> Result<LinkAt<'a>> {
    let needs = rule_of(&kept(book, drawn(book, at.leaf)?, needs)?)?;
    let via = at.via.after(&needs, &needs);
    Ok(LinkAt { via, ..*at })
}

/// Refuses a second link of `room` between the same two parts by the same
/// way: the two are one, and a room file keeps one of each.
fn only(room: &Room, from: Key, (to, to_part): (u32, Key), via: Via) -> Result<()> {
    ensure!(
        room.file.link((from, to, to_part, via)).is_none(),
        "there's a {} that way already: join the two rules with `or` in it",
        via.word()
    );
    Ok(())
}

/// Adds link `at` by the rule `needs` and its note, and with `both` the link
/// back.
fn add_link(book: &Book, at: &LinkAt, needs: &str, why: &str, both: bool) -> Result<Edits> {
    let room = drawn(book, at.leaf)?;
    ensure!(
        room.file.parts().contains(&at.from),
        "{} has no part {}",
        at.leaf,
        at.from
    );
    let far = room_no(book, room, at.to)?;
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
    only(room, at.from, (at.to, at.to_part), at.via)?;
    let needs = &kept(book, room, needs)?;
    let mut edits = Edits::default();
    let lines = link_lines(at.from, at.to, at.to_part, at.via, needs, why);
    edits.add(at.leaf, "links", "[[link]]", lines);
    if both {
        match far.file.link((at.to_part, n, at.from, at.via)) {
            Some(b) => edits.change(&b.origin, "[[link]]", rule(needs, why), saved(&[])),
            None => {
                let lines = link_lines(at.to_part, n, at.from, at.via, needs, why);
                edits.add(&far.leaf, "links", "[[link]]", lines);
            }
        }
    }
    Ok(edits)
}

/// A rule and its note as fields.
fn rule(needs: &str, why: &str) -> Fields {
    vec![("needs", quote(needs)), ("why", quote(why))]
}

/// The keys a save drops: `drop`, and the `guess` mark.
fn saved(drop: &[&'static str]) -> Vec<&'static str> {
    [drop, &["guess"]].concat()
}

fn change_link(book: &Book, at: &LinkAt, change: &LinkChange) -> Result<Edits> {
    let room = drawn(book, at.leaf)?;
    let l = link(room, at)?;
    let mut fields = vec![];
    let mut via = change.via.unwrap_or(l.via);
    if let Some(needs) = &change.needs {
        let needs = kept(book, room, needs)?;
        if change.via.is_none() && needs != l.needs {
            via = l.via.after(&rule_of(&l.needs)?, &rule_of(&needs)?);
        }
        fields.push(("needs", quote(&needs)));
    }
    fields.extend(change.why.as_deref().map(|w| ("why", quote(w))));
    if via != l.via {
        only(room, l.from, (l.to, l.to_part), via)?;
        fields.push(("via", quote(via.word())));
    }
    fields.extend(change.off.filter(|&o| o).map(|_| ("off", "true".into())));
    let drop = saved(if change.off == Some(false) {
        &["off"]
    } else {
        &[]
    });
    let mut edits = Edits::default();
    edits.change(&l.origin, "[[link]]", fields.clone(), drop.clone());
    if let (far, Some((b, paired))) = back(book, room, l)?
        && (change.back == Back::Too || (change.back == Back::Paired && paired))
    {
        if via != l.via {
            only(far, b.from, (b.to, b.to_part), via)?;
        }
        edits.change(&b.origin, "[[link]]", fields, drop);
    }
    Ok(edits)
}

fn set_both(book: &Book, at: &LinkAt, both: bool) -> Result<Edits> {
    let room = drawn(book, at.leaf)?;
    let l = link(room, at)?;
    let mut edits = Edits::default();
    match (both, back(book, room, l)?) {
        (true, (far, None)) => {
            let mut lines = link_lines(l.to_part, room.file.room, l.from, l.via, &l.needs, &l.why);
            lines.extend(l.off.then(|| "off = true".to_owned()));
            lines.extend(l.ends.map(|e| place::line(place::turned(e))));
            edits.add(&far.leaf, "links", "[[link]]", lines);
        }
        (true, (_, Some((b, _)))) => {
            let mut fields = rule(&l.needs, &l.why);
            fields.extend(l.off.then(|| ("off", "true".into())));
            fields.extend(l.ends.map(|e| ("ends", place::written(place::turned(e)))));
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
    Ok(edits)
}

fn delete_link(book: &Book, at: &LinkAt) -> Result<Edits> {
    let room = drawn(book, at.leaf)?;
    let l = link(room, at)?;
    let mut edits = Edits::default();
    edits.remove(&l.origin, "[[link]]")?;
    if let (_, Some((b, true))) = back(book, room, l)? {
        edits.remove(&b.origin, "[[link]]")?;
    }
    Ok(edits)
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
    let f = (room.file.switch(hash)).with_context(|| format!("{leaf} has no switch {hash:08x}"))?;
    let (mut fields, drop) = zone(&book, room, &f.origin, zone_)?;
    fields.push(("needs", quote(&kept(&book, room, needs)?)));
    let mut edits = Edits::default();
    edits.change(&f.origin, "[[flag]]", fields, saved(&drop));
    edits.write(dir, files)
}

/// Names switch `hash` of the room at `leaf` in words. A rule keeps its
/// hash, so none changes. Returns the files written.
pub fn name_switch(dir: &Path, leaf: &str, hash: u32, name: &str) -> Result<Vec<PathBuf>> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    let f = (room.file.switch(hash)).with_context(|| format!("{leaf} has no switch {hash:08x}"))?;
    ensure!(!name.trim().is_empty(), "a switch needs a name");
    let mut edits = Edits::default();
    let fields = vec![("name", quote(name.trim()))];
    edits.change(&f.origin, "[[flag]]", fields, vec![]);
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
    let (files, book) = load(dir)?;
    let origins: Vec<&Origin> = match entry {
        Entry::Link(at) => vec![&link(drawn(&book, at.leaf)?, at)?.origin],
        Entry::Check { leaf, hash, part } => {
            let room = drawn(&book, leaf)?;
            let c = (room.file.check(*hash, Some(*part)))
                .with_context(|| format!("{leaf} has no check {hash} in {part}"))?;
            vec![&c.origin]
        }
        Entry::Switch { leaf, hash } => {
            let room = drawn(&book, leaf)?;
            let f = (room.file.switch(*hash))
                .with_context(|| format!("{leaf} has no switch {hash:08x}"))?;
            vec![&f.origin]
        }
        Entry::Room(leaf) => guessed(drawn(&book, leaf)?),
    };
    let mut after = files.clone();
    for (path, text) in cleared(&files, &origins)? {
        let i = file_at(&after, &path)?;
        after[i].1 = text;
    }
    save(dir, &files, &after)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::write::{deku_scratch, derived_scratch};
    use super::*;
    use crate::rules::rooms::Point;

    /// The leaf of the moved Deku Tree's room `n`.
    pub(super) fn deku(book: &Book, n: u32) -> String {
        (book.rooms.iter())
            .find(|r| r.drawn && r.leaf.contains(Area::DekuTree.word()) && r.file.room == n)
            .expect("the Deku Tree moved")
            .leaf
            .clone()
    }

    /// Makes `edit` under `dir`.
    pub(super) fn relinked(dir: &Path, edit: LinkEdit) {
        let (files, book) = load(dir).unwrap();
        let after = relink(files.clone(), &book, &edit).unwrap();
        save(dir, &files, &after).unwrap();
    }

    /// The Deku Tree's lobby and the room after it, and the ride between
    /// them, edited with no file written.
    struct Ride {
        files: Files,
        book: Book,
        lobby: String,
        next: String,
    }

    impl Ride {
        /// The rooms with a ride added both ways, and the files before it.
        fn added(tag: &str) -> (Self, Files) {
            let (files, book) = load(&deku_scratch(tag, &[])).unwrap();
            let before = files.clone();
            let (lobby, next) = (deku(&book, 0), deku(&book, 1));
            let mut ride = Self {
                files,
                book,
                lobby: lobby.clone(),
                next,
            };
            ride.edit(LinkEdit::Add(NewLink {
                at: Self::at(&lobby),
                needs: "bombs",
                why: "Fake ride",
                both: true,
            }));
            (ride, before)
        }

        fn at(lobby: &str) -> LinkAt<'_> {
            LinkAt {
                leaf: lobby,
                from: MAIN,
                to: 1,
                to_part: MAIN,
                via: Via::Ride,
            }
        }

        fn edit(&mut self, edit: LinkEdit) {
            self.files = relink(self.files.clone(), &self.book, &edit).unwrap();
            self.book = Book::from_tree(&data::pairs(&self.files)).unwrap();
        }

        fn both(&mut self, on: bool) {
            let lobby = self.lobby.clone();
            self.edit(LinkEdit::Both(Self::at(&lobby), on));
        }

        fn change(&mut self, needs: Option<&str>, off: Option<bool>, back: Back) {
            let change = LinkChange {
                needs: needs.map(Into::into),
                off,
                back,
                ..Default::default()
            };
            let lobby = self.lobby.clone();
            self.edit(LinkEdit::Change(Self::at(&lobby), change));
        }

        /// The link there and the one back.
        fn pair(&self) -> [Option<&Link>; 2] {
            [(&self.lobby, 1), (&self.next, 0)].map(|(leaf, to)| {
                let room = room_at(&self.book, leaf).unwrap();
                room.file.link((MAIN, to, MAIN, Via::Ride))
            })
        }

        /// Each one's rule, and whether it's off.
        fn said(&self) -> [(&str, bool); 2] {
            self.pair().map(|l| {
                let l = l.unwrap();
                (l.needs.as_str(), l.off)
            })
        }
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

    /// A link added both ways is a pair, and deleting it leaves the files
    /// as they were.
    #[test]
    fn a_link_added_both_ways_goes_as_a_pair() {
        needs_names!();
        let (mut ride, before) = Ride::added("draw-link");
        assert!(ride.pair().iter().all(|l| !l.unwrap().guess));
        assert_eq!(ride.said(), [("bombs", false); 2]);
        // One way takes the link back away, and both ways copies this one.
        ride.both(false);
        assert!(matches!(ride.pair(), [Some(_), None]));
        ride.change(None, Some(true), Back::Paired);
        ride.both(true);
        assert_eq!(ride.said(), [("bombs", true); 2]);
        let lobby = ride.lobby.clone();
        ride.edit(LinkEdit::Delete(Ride::at(&lobby)));
        assert!(ride.files == before, "the files as they were");
    }

    #[test]
    fn a_change_reaches_the_link_back_while_they_are_a_pair() {
        needs_names!();
        let (mut ride, _) = Ride::added("draw-link-change");
        ride.change(Some("bow"), Some(true), Back::Paired);
        assert_eq!(ride.said(), [("bow", true); 2]);
        // One way on alone, then a rule that still reaches both.
        ride.change(None, Some(false), Back::Alone);
        assert_eq!(ride.said(), [("bow", false), ("bow", true)]);
        ride.change(Some("jump"), None, Back::Too);
        assert_eq!(ride.said(), [("jump", false), ("jump", true)]);
        // No pair now, so a change by itself stays on this side.
        ride.change(Some("bow"), None, Back::Paired);
        assert_eq!(ride.said(), [("bow", false), ("jump", true)]);
    }

    /// A switch named anew: each rule that asks it stays as it was.
    #[test]
    fn a_switch_named_anew_keeps_the_rules_that_ask_it() {
        needs_names!();
        let dir = deku_scratch("draw-name-switch", &[]);
        let asked = |book: &Book, hash: u32| {
            let links = book.rooms.iter().flat_map(|r| &r.file.link);
            links
                .filter(|l| {
                    l.expr
                        .words()
                        .any(|w| crate::rules::flag_named(w) == Some(hash))
                })
                .count()
        };
        let book = Book::load_from(&dir).unwrap();
        let (leaf, hash) = (book.rooms.iter().filter(|r| r.drawn))
            .flat_map(|r| r.file.flag.iter().map(|f| (r.leaf.clone(), f.hash)))
            .find(|(_, h)| asked(&book, *h) > 0)
            .expect("a switch some link asks");
        name_switch(&dir, &leaf, hash, " Fake Ledge ").unwrap();
        let after = Book::load_from(&dir).unwrap();
        let named = room_at(&after, &leaf).unwrap().file.switch(hash).unwrap();
        assert_eq!(named.name, "Fake Ledge");
        assert_eq!(asked(&after, hash), asked(&book, hash));
        let err = name_switch(&dir, &leaf, hash, " ").unwrap_err();
        assert!(err.to_string().contains("needs a name"), "{err}");
    }

    /// A rule typed with a switch's name is kept by the switch's hash.
    #[test]
    fn a_switch_typed_by_name_is_kept_by_its_hash() {
        needs_names!();
        let dir = deku_scratch("draw-switch", &[]);
        let book = Book::load_from(&dir).unwrap();
        let lobby = deku(&book, 0);
        let room = room_at(&book, &lobby).unwrap();
        let place = book.places.iter().find(|p| p.holds(&room.node));
        let (hash, name) = Switches::of(&book, place)
            .names()
            .next()
            .map(|(h, n)| (h, n.to_owned()))
            .unwrap();
        let needs = format!("switch:{name}");
        let new = NewLink {
            at: LinkAt {
                leaf: &lobby,
                from: MAIN,
                to: 1,
                to_part: MAIN,
                via: Via::Ride,
            },
            needs: &needs,
            why: "Fake ride",
            both: false,
        };
        relinked(&dir, LinkEdit::Add(new));
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &lobby).unwrap();
        let l = room.file.link((MAIN, 1, MAIN, Via::Ride)).unwrap();
        assert_eq!(l.needs, format!("flag:#{hash:08x}"));
    }

    /// One entry reviewed loses its mark alone; a room reviewed, all its
    /// entries'.
    #[test]
    fn review_clears_one_entrys_mark_or_a_rooms() {
        needs_names!();
        let dir = deku_scratch("draw-review", &[]);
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

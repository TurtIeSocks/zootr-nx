//! Many edits to zones as one: the files are read once and written once,
//! however many zones there are (auto paint spec, 1). Each edit is worked
//! out on the book as the ones before it left it, so the files come out as
//! if each had been saved by itself.

use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::ages::{AgeZone, counterpart, other_age, zones_in};
use super::join::{joinable, joined};
use super::outline::{OnMap, Outline, Outlined, Sorted, outlined};
use super::zones::new_zone;
use super::{Edits, Files, drawn, load, parsed, save};
use crate::rules::Book;
use crate::rules::data::Origin;
use crate::rules::rooms::edit::room_at;
use crate::rules::rooms::{Key, Point};

/// Edits not written yet.
pub struct Batch {
    /// The files as they were.
    had: Files,
    /// The files with every edit but `edits` made.
    files: Files,
    /// The book with every edit made, but for the zones added in `edits`.
    book: Book,
    edits: Edits,
    /// `edits` adds zones.
    added: bool,
}

impl Batch {
    pub fn load(dir: &Path) -> Result<Self> {
        let (files, book) = load(dir)?;
        Ok(Self {
            had: files.clone(),
            files,
            book,
            edits: Edits::default(),
            added: false,
        })
    }

    /// Adds a zone named `name` to the room at `leaf`, its spot `at`: the
    /// next key after the room's highest, never a freed one between. With
    /// `both` it's of both ages, where the other has a map of its own.
    /// Returns its key. Zones are best all added before the first is
    /// outlined: the files are parsed again between the two.
    pub fn add(&mut self, leaf: &str, name: &str, at: Point, both: bool) -> Result<Key> {
        let name = name.trim();
        ensure!(!name.is_empty(), "a zone's name says something");
        let room = drawn(&self.book, leaf)?;
        let other = both.then(|| other_age(&self.book, room)).flatten();
        let key = self.edits.next_key(room);
        let there =
            other.map(|other| counterpart(&mut self.edits, other, room, key, Some(name), at));
        new_zone(&mut self.edits, room, Some(name), at, there);
        self.added = true;
        Ok(key)
    }

    /// Makes the zones added ones the book has.
    fn settle(&mut self) -> Result<()> {
        match self.added {
            true => self.make(),
            false => Ok(()),
        }
    }

    /// Makes `edits` too, worked out on the book as it is.
    pub(super) fn also(&mut self, edits: Edits) {
        self.edits.extend(edits);
    }

    /// Changes the files by hand, and reads them again.
    pub(super) fn rewrite(&mut self, change: impl FnOnce(&mut Files)) -> Result<()> {
        change(&mut self.files);
        self.book = parsed(&self.files)?;
        Ok(())
    }

    /// Makes every edit in the files, and reads them again.
    pub(super) fn make(&mut self) -> Result<()> {
        self.added = false;
        let files = std::mem::take(&mut self.files);
        self.files = std::mem::take(&mut self.edits).apply(files)?;
        self.book = parsed(&self.files)?;
        Ok(())
    }

    /// Joins zones `picked`, each by its room's leaf and its key, into
    /// `keep`, one of them, and their matches on the other age's map into its
    /// own ([`joinable`]). Its outline is still its own.
    pub fn join(&mut self, picked: &[(String, Key)], keep: Key) -> Result<()> {
        self.make()?;
        let named = joinable(&self.book, picked)?;
        ensure!(
            named.unwrap_or(keep) == keep && picked.iter().any(|(_, key)| *key == keep),
            "zone {keep} can't be the one kept"
        );
        let leaf = &picked[0].0;
        let kept = zones_in(&self.book, leaf, keep)?;
        let gone = (picked.iter().filter(|(_, key)| *key != keep))
            .map(|(_, key)| zones_in(&self.book, leaf, *key))
            .collect::<Result<Vec<_>>>()?;
        for (age, kept) in kept.iter().enumerate() {
            let gone: Vec<Key> = gone.iter().map(|zones| zones[age].key).collect();
            let files = std::mem::take(&mut self.files);
            self.files = joined(&self.book, kept, &gone, files)?;
            self.book = parsed(&self.files)?;
        }
        Ok(())
    }

    /// The book with every edit made.
    pub fn book(&mut self) -> Result<&Book> {
        self.settle()?;
        Ok(&self.book)
    }

    /// Zone `key` of the room at `leaf`, then its match on the other age's
    /// map if it's of both.
    pub fn zones_of(&mut self, leaf: &str, key: Key) -> Result<Vec<AgeZone>> {
        self.settle()?;
        zones_in(&self.book, leaf, key)
    }

    /// Zone `key` of the room at `leaf`, as what draws it would draw it.
    pub fn outline_of(&mut self, leaf: &str, key: Key) -> Result<Outline> {
        self.settle()?;
        let parts = &room_at(&self.book, leaf)?.file.part;
        let part = parts.iter().find(|p| p.key == key);
        Outline::of(part.with_context(|| format!("{leaf} has no zone {key}"))?)
    }

    /// Outlines a zone, as [`super::outline_zone`] says.
    pub fn outline(
        &mut self,
        leaf: &str,
        key: Key,
        outline: &Outline,
        map: &impl OnMap,
    ) -> Result<Sorted> {
        self.settle()?;
        let Outlined {
            edits,
            sorted,
            part,
            moved,
            gone,
            ends,
        } = outlined(&self.book, leaf, key, outline, map)?;
        self.edits.extend(edits);
        let same = |a: &Origin, b: &Origin| (a.line, &a.path) == (b.line, &b.path);
        for r in &mut self.book.rooms {
            for l in &mut r.file.link {
                if let Some((_, to)) = ends.iter().find(|(o, _)| same(o, &l.origin)) {
                    l.ends = Some(*to);
                }
            }
            if r.leaf != leaf {
                continue;
            }
            let f = &mut r.file;
            f.part
                .iter_mut()
                .filter(|p| p.key == key)
                .for_each(|p| *p = part.clone());
            let to = |o: &Origin| moved.iter().find(|(m, _)| same(m, o)).map(|m| Some(m.1));
            f.check.retain(|c| !gone.iter().any(|o| same(o, &c.origin)));
            for c in &mut f.check {
                c.part = to(&c.origin).unwrap_or(c.part);
            }
            for s in &mut f.flag {
                s.part = to(&s.origin).unwrap_or(s.part);
            }
            for e in &mut f.exit {
                e.part = to(&e.origin).unwrap_or(e.part);
            }
        }
        Ok(sorted)
    }

    /// Writes the files changed under `dir`, only if the whole tree still
    /// loads.
    pub fn write(self, dir: &Path) -> Result<()> {
        save(dir, &self.had, &self.edits.apply(self.files)?).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::outline::Thing;
    use super::super::outline::tests::{Fake, square};
    use super::super::{PARSES, add_zone, outline_zone};
    use super::*;
    use crate::known::map;
    use crate::rules::data;
    use crate::rules::rooms::write::deku_scratch;

    /// Hyrule Field's child map in a scratch folder, its leaf, and a check on
    /// it in no zone.
    fn field(tag: &str) -> (scratch::Scratch, String, u64) {
        let dir = deku_scratch(tag, &[Area::HyruleField]);
        let book = Book::load_from(&dir).unwrap();
        let room = (book.rooms.iter())
            .find(|r| r.node == map::HYRULE_FIELD_CHILD.get())
            .unwrap();
        let loose = room.file.check.iter().find(|c| c.part.is_none());
        (dir, room.leaf.clone(), loose.unwrap().hash)
    }

    const AT: Point = Point([1.0, 100.0, 1.0]);

    /// Zones saved together leave the files as they'd be with each saved by
    /// itself, a check that two of them take and one lets go included.
    #[test]
    fn a_batch_saves_what_each_edit_would() {
        needs_names!();
        let (one, leaf, check) = field("batch-one");
        let (many, ..) = field("batch-many");
        let map = Fake::with(vec![(Thing::Check(check), [1.0, 100.0, 1.0])]);
        // Over each other, then the last away.
        let drawn = [("Fake Ledge", 0.0), ("Fake Bank", 0.5), ("Fake Pool", 9.0)];
        let keys: Vec<Key> = (drawn.iter())
            .map(|(name, _)| add_zone(&one, &leaf, name, AT).unwrap())
            .collect();
        for (key, (_, far)) in keys.iter().zip(drawn) {
            outline_zone(&one, &leaf, *key, &square(far, None), &map).unwrap();
        }
        outline_zone(&one, &leaf, keys[1], &square(12.0, None), &map).unwrap();

        let mut batch = Batch::load(&many).unwrap();
        for ((name, _), key) in drawn.iter().zip(&keys) {
            assert_eq!(batch.add(&leaf, name, AT, false).unwrap(), *key);
        }
        for (key, (_, far)) in keys.iter().zip(drawn) {
            batch
                .outline(&leaf, *key, &square(far, None), &map)
                .unwrap();
        }
        let left = batch.outline(&leaf, keys[1], &square(12.0, None), &map);
        assert_eq!(left.unwrap().left, [Thing::Check(check)]);
        batch.write(&many).unwrap();
        assert!(data::read(&one).unwrap() == data::read(&many).unwrap());
    }

    /// Thirty zones ask for no more parses than one: the files as they were,
    /// with the zones added, and as they're saved.
    #[test]
    fn a_batch_of_any_size_parses_the_files_three_times() {
        needs_names!();
        let (dir, leaf, _) = field("batch-parses");
        let before = PARSES.get();
        let mut batch = Batch::load(&dir).unwrap();
        let keys: Vec<Key> = (0..30)
            .map(|n| batch.add(&leaf, &format!("Fake {n}"), AT, false).unwrap())
            .collect();
        for (n, key) in keys.into_iter().enumerate() {
            let outline = square(n as f32 * 0.5, None);
            batch
                .outline(&leaf, key, &outline, &Fake::bridge())
                .unwrap();
        }
        batch.write(&dir).unwrap();
        // The first is free where the last parse was of the same files.
        assert!(PARSES.get() - before <= 3);
    }

    /// A zone added for both ages is each one's match.
    #[test]
    fn a_zone_is_added_for_both_ages() {
        needs_names!();
        let (dir, leaf, _) = field("batch-both");
        let mut batch = Batch::load(&dir).unwrap();
        let keys = ["Fake Ledge", "Fake Bank"].map(|n| batch.add(&leaf, n, AT, true).unwrap());
        batch
            .outline(&leaf, keys[1], &square(0.0, None), &Fake::bridge())
            .unwrap();
        let zones = batch.zones_of(&leaf, keys[1]).unwrap();
        let there = &zones[1];
        assert_eq!(there.map, map::HYRULE_FIELD_ADULT.get());
        let back = batch.zones_of(&there.leaf, there.key).unwrap();
        assert_eq!(back[1], zones[0]);
        let outline = batch.outline_of(&leaf, keys[1]).unwrap();
        assert_eq!(outline.heights, [[Some(100.0); 4]]);
        batch.write(&dir).unwrap();
        Book::load_from(&dir).unwrap();
    }
}

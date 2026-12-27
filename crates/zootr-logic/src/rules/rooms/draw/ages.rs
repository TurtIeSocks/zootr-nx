//! An area's zones and links that are of both ages (map debug tools spec,
//! "Both ages"). An area has a map for each age, with one set of
//! coordinates. A zone of both is a zone on each, and each names the
//! other: one named by a zone that doesn't name it back is alone, as after
//! a clear of one map. A link whose ends are of both ages is too, while
//! the two say the same and neither is marked `one-age`.

use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::zones::new_zone;
use super::{
    Edits, LinkEdit, NewLink, Outline, add_link, back, change_link, delete_link, drawn, link,
    link_lines, load, place, rule, saved, set_both,
};
use crate::rules::Book;
use crate::rules::rooms::edit::{LinkAt, room_at};
use crate::rules::rooms::{Key, Link, MAIN, Room};
use crate::rules::set::quote;

/// A zone on one age's map.
#[derive(Debug, PartialEq)]
pub struct AgeZone {
    /// The game's map.
    pub map: String,
    pub leaf: String,
    pub key: Key,
}

impl AgeZone {
    fn of(room: &Room, key: Key) -> Self {
        Self {
            map: room.node.clone(),
            leaf: room.leaf.clone(),
            key,
        }
    }
}

/// The map of `room`'s area for the other age, as its room: none where it
/// has one map for both, or isn't moved.
pub fn other_age<'b>(book: &'b Book, room: &Room) -> Option<&'b Room> {
    let ages = [("_Child", "_Adult"), ("_Adult", "_Child")];
    let node = (ages.iter())
        .find_map(|(own, other)| Some(format!("{}{other}", room.node.strip_suffix(own)?)))?;
    book.rooms.iter().find(|r| r.node == node && r.drawn)
}

/// Whether the room at `leaf` has a map for the other age.
pub fn has_other_age(dir: &Path, leaf: &str) -> Result<bool> {
    let (_, book) = load(dir)?;
    Ok(other_age(&book, drawn(&book, leaf)?).is_some())
}

/// Part `key` of `room` on `other`, the other age's map: a zone's match,
/// or the area itself.
fn matched(room: &Room, other: &Room, key: Key) -> Option<Key> {
    let named = |r: &Room, key: Key| r.file.part.iter().find(|p| p.key == key)?.other_age;
    if key == MAIN {
        return Some(MAIN);
    }
    named(room, key).filter(|&there| named(other, there) == Some(key))
}

/// Whether zone `key` of `room` is of both ages, none where the area has
/// one map for them.
pub fn zone_both_ages(book: &Book, room: &Room, key: Key) -> Option<bool> {
    let other = other_age(book, room)?;
    Some(key != MAIN && matched(room, other, key).is_some())
}

/// Zone `key` of the room at `leaf`, then its match on the other age's map
/// if it's of both: what a change to it changes.
pub fn zones_of(dir: &Path, leaf: &str, key: Key) -> Result<Vec<AgeZone>> {
    let (_, book) = load(dir)?;
    let room = room_at(&book, leaf)?;
    let there = other_age(&book, room)
        .filter(|_| key != MAIN)
        .and_then(|other| Some(AgeZone::of(other, matched(room, other, key)?)));
    Ok(std::iter::once(AgeZone::of(room, key))
        .chain(there)
        .collect())
}

/// Makes zone `key` of the room at `leaf` one of both ages: the other
/// age's map gets a zone of its name, or its own of that name is the
/// match. The links it has to others of both ages go along, where that map
/// has none between the two. Returns the zone there with the outline to save
/// on it, its corners as high as this one's.
pub fn share_zone(dir: &Path, leaf: &str, key: Key) -> Result<(AgeZone, Outline)> {
    let (files, book) = load(dir)?;
    let room = drawn(&book, leaf)?;
    let part = (room.file.part.iter())
        .find(|p| p.key == key)
        .with_context(|| format!("{leaf} has no zone {key}"))?;
    let floor = (part.floor.clone()).with_context(|| format!("zone {key} has no outline yet"))?;
    let other = other_age(&book, room).context("this map is the one for both ages")?;
    ensure!(
        matched(room, other, key).is_none(),
        "zone {key} is of both ages already"
    );
    let (names, theirs) = (room.file.part_names(), other.file.part_names());
    let name = names.get(&key).copied();
    let namesake = (other.file.part.iter()).find(|p| {
        name.is_some()
            && theirs.get(&p.key).copied() == name
            && matched(other, room, p.key).is_none()
    });
    let mut edits = Edits::default();
    let there = match namesake {
        Some(p) => {
            let fields = vec![("other-age", quote(&key.to_string()))];
            edits.change(&p.origin, "[[part]]", fields, vec![]);
            p.key
        }
        None => new_zone(&mut edits, other, name, part.at, Some(key)),
    };
    let fields = vec![("other-age", quote(&there.to_string()))];
    edits.change(&part.origin, "[[part]]", fields, vec![]);
    let (n, m) = (room.file.room, other.file.room);
    let end = |k: Key| match k == key {
        true => Some(there),
        false => matched(room, other, k),
    };
    let own = (room.file.link.iter())
        .filter(|l| l.to == n && !l.one_age && (l.from == key || l.to_part == key));
    for l in own {
        let (Some(from), Some(to)) = (end(l.from), end(l.to_part)) else {
            continue;
        };
        let linked = |o: &Link| (o.from, o.to, o.to_part) == (from, m, to);
        if !other.file.link.iter().any(linked) {
            edits.add(&other.leaf, "links", "[[link]]", lines_of(l, from, m, to));
        }
    }
    edits.write(dir, files)?;
    let outline = Outline {
        rings: part.outline.clone(),
        floor,
        heights: (part.corner_heights().into_iter())
            .map(|r| r.into_iter().map(Some).collect())
            .collect(),
        keeps: false,
    };
    Ok((AgeZone::of(other, there), outline))
}

/// Makes zone `key` of the room at `leaf` and its match on the other age's
/// map two zones, each where it is.
pub fn split_zone(dir: &Path, leaf: &str, key: Key) -> Result<()> {
    let zones = zones_of(dir, leaf, key)?;
    ensure!(zones.len() == 2, "zone {key} isn't of both ages");
    let (files, book) = load(dir)?;
    let mut edits = Edits::default();
    for z in &zones {
        let room = drawn(&book, &z.leaf)?;
        for p in room.file.part.iter().filter(|p| p.key == z.key) {
            edits.change(&p.origin, "[[part]]", vec![], vec!["other-age"]);
        }
    }
    edits.write(dir, files).map(drop)
}

/// Link `l` with its ends on another map, as a drawn file writes it.
fn lines_of(l: &Link, from: Key, to: u32, to_part: Key) -> Vec<String> {
    let mut lines = link_lines(from, to, to_part, l.via, &l.needs, &l.why);
    lines.extend(l.off.then(|| "off = true".to_owned()));
    lines.extend(l.ends.map(place::line));
    lines
}

/// The other age's map, and where a link between parts `from` and `to` of
/// `room` goes there: none unless both ends are of both ages.
fn ends<'b>(
    book: &'b Book,
    room: &Room,
    from: Key,
    (to, to_part): (u32, Key),
) -> Option<(&'b Room, Key, Key)> {
    let inside = to == room.file.room;
    let other = inside.then(|| other_age(book, room)).flatten()?;
    let [from, to] = [from, to_part].map(|k| matched(room, other, k));
    Some((other, from?, to?))
}

/// Where link `at` of `room` is on the other age's map.
fn there<'b>(book: &'b Book, room: &Room, at: &LinkAt) -> Option<(&'b Room, LinkAt<'b>)> {
    let (other, from, to_part) = ends(book, room, at.from, (at.to, at.to_part))?;
    let at = LinkAt {
        leaf: &other.leaf,
        from,
        to: other.file.room,
        to_part,
        via: at.via,
    };
    Some((other, at))
}

/// Whether link `l` of `room` is of both ages: none where its ends aren't.
pub fn link_both_ages(book: &Book, room: &Room, l: &Link) -> Option<bool> {
    let (other, from, to) = ends(book, room, l.from, (l.to, l.to_part))?;
    let their = other.file.link((from, other.file.room, to, l.via));
    Some(their.is_some_and(|o| !l.one_age && !o.one_age && (&o.needs, o.off) == (&l.needs, l.off)))
}

/// What `edit`, to a link of both ages, changes on the other age's map.
pub(super) fn too(book: &Book, edit: &LinkEdit) -> Result<Option<Edits>> {
    let room = edit.room(book)?;
    let at = match edit {
        LinkEdit::Add(new) => &new.at,
        LinkEdit::Change(at, _)
        | LinkEdit::Both(at, _)
        | LinkEdit::Place(at, _)
        | LinkEdit::Delete(at) => at,
        LinkEdit::Ages(..) => return Ok(None),
    };
    let Some((other, their)) = there(book, room, at) else {
        return Ok(None);
    };
    let f = &other.file;
    let there = f.link((their.from, their.to, their.to_part, their.via));
    if let LinkEdit::Add(new) = edit {
        // The one there says what it says.
        if there.is_some() {
            return Ok(None);
        }
        let back = f.link((their.to_part, their.to, their.from, their.via));
        let new = NewLink {
            at: their,
            both: new.both && back.is_none(),
            ..*new
        };
        return add_link(book, &new).map(Some);
    }
    if link_both_ages(book, room, link(room, at)?) != Some(true) {
        return Ok(None);
    }
    match edit {
        LinkEdit::Change(_, change) => change_link(book, &their, change).map(Some),
        LinkEdit::Both(_, false) if !paired(book, other, &their)? => Ok(None),
        LinkEdit::Both(_, on) => set_both(book, &their, *on).map(Some),
        LinkEdit::Place(_, ends) => place::place(book, &their, *ends).map(Some),
        _ => delete_link(book, &their).map(Some),
    }
}

/// Whether link `at` of `room` and the link back are a pair.
fn paired(book: &Book, room: &Room, at: &LinkAt) -> Result<bool> {
    let (_, back) = back(book, room, link(room, at)?)?;
    Ok(back.is_some_and(|(_, paired)| paired))
}

/// Makes link `at`, and the link back while the two are a pair, of both
/// ages, the other age's taking this one's way and rule, or each age's its
/// own.
pub(super) fn set_ages(book: &Book, at: &LinkAt, both: bool) -> Result<Edits> {
    let room = drawn(book, at.leaf)?;
    let l = link(room, at)?;
    let (_, back) = back(book, room, l)?;
    let back = back.filter(|(_, paired)| *paired).map(|(b, _)| b);
    let mut edits = Edits::default();
    for l in std::iter::once(l).chain(back) {
        let (other, from, to) = ends(book, room, l.from, (l.to, l.to_part))
            .context("a link is of both ages where its two ends are")?;
        let m = other.file.room;
        let same = other.file.link((from, m, to, l.via));
        if !both {
            for o in std::iter::once(l).chain(same) {
                let fields = vec![("one-age", "true".into())];
                edits.change(&o.origin, "[[link]]", fields, vec![]);
            }
            continue;
        }
        if l.one_age {
            edits.change(&l.origin, "[[link]]", vec![], vec!["one-age"]);
        }
        // One split off and then changed goes another way by now.
        let split = || {
            (other.file.link.iter())
                .find(|o| o.one_age && (o.from, o.to, o.to_part) == (from, m, to))
        };
        match same.or_else(split) {
            Some(o) => {
                let mut fields = rule(&l.needs, &l.why);
                fields.push(("via", quote(l.via.word())));
                fields.extend(l.ends.map(|e| ("ends", place::written(e))));
                fields.extend(l.off.then(|| ("off", "true".into())));
                let drop: &[&str] = if l.off {
                    &["one-age"]
                } else {
                    &["one-age", "off"]
                };
                edits.change(&o.origin, "[[link]]", fields, saved(drop));
            }
            None => edits.add(&other.leaf, "links", "[[link]]", lines_of(l, from, m, to)),
        }
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::outline::tests::Fake;
    use super::super::{Back, LinkChange, add_zone, delete_zone, outline_zone, relink, save};
    use super::*;
    use crate::known::map;
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{Point, Via};

    const FAKE: Point = Point([1.0, 2.0, 3.0]);

    /// Hyrule Field's two maps in a scratch folder, with a zone drawn on
    /// the child's.
    struct Field {
        dir: scratch::Scratch,
        child: String,
        adult: String,
        ledge: Key,
    }

    impl Field {
        fn new(tag: &str) -> Self {
            let dir = deku_scratch(tag, &[Area::HyruleField]);
            let book = Book::load_from(&dir).unwrap();
            let leaf = |map: &str| {
                let room = book.rooms.iter().find(|r| r.node == map).unwrap();
                room.leaf.clone()
            };
            let child = leaf(map::HYRULE_FIELD_CHILD.get());
            let adult = leaf(map::HYRULE_FIELD_ADULT.get());
            let ledge = Self::zone(&dir, &child, "Fake Ledge");
            Self {
                dir,
                child,
                adult,
                ledge,
            }
        }

        /// A zone with an outline, drawn on the map at `leaf`.
        fn zone(dir: &Path, leaf: &str, name: &str) -> Key {
            let key = add_zone(dir, leaf, name, FAKE).unwrap();
            let outline = Outline {
                rings: vec![vec![[0.0, 0.0], [4.0, 0.0], [4.0, 5.0]]],
                floor: "1F".into(),
                heights: vec![],
                keeps: false,
            };
            outline_zone(dir, leaf, key, &outline, &Fake::default()).unwrap();
            key
        }

        fn book(&self) -> Book {
            Book::load_from(&self.dir).unwrap()
        }

        /// The link from the area to `to` on the map at `leaf`.
        fn at<'a>(&self, book: &Book, leaf: &'a str, to: Key, via: Via) -> LinkAt<'a> {
            LinkAt {
                leaf,
                from: MAIN,
                to: room_at(book, leaf).unwrap().file.room,
                to_part: to,
                via,
            }
        }

        fn edit<'a>(&'a self, edit: impl FnOnce(&Book) -> LinkEdit<'a>) {
            let (files, book) = load(&self.dir).unwrap();
            let after = relink(files.clone(), &book, &edit(&book)).unwrap();
            save(&self.dir, &files, &after).unwrap();
        }

        fn add(&self, to: Key) {
            self.edit(|book| {
                LinkEdit::Add(NewLink {
                    at: self.at(book, &self.child, to, Via::Walk),
                    needs: "always",
                    why: "",
                    both: true,
                })
            });
        }

        fn change<'a>(&'a self, leaf: &'a str, to: Key, change: LinkChange) {
            self.edit(|book| LinkEdit::Change(self.at(book, leaf, to, Via::Walk), change));
        }

        /// The links between the area and part `key` on the map at `leaf`,
        /// there then back, each by its way and rule.
        fn links(&self, leaf: &str, key: Key) -> Vec<(Via, String)> {
            let book = self.book();
            let file = &room_at(&book, leaf).unwrap().file;
            [(MAIN, key), (key, MAIN)]
                .into_iter()
                .flat_map(|ends| {
                    (file.link.iter())
                        .filter(move |l| l.to == file.room && (l.from, l.to_part) == ends)
                })
                .map(|l| (l.via, l.needs.clone()))
                .collect()
        }

        fn both(&self, leaf: &str, key: Key) -> Option<bool> {
            let book = self.book();
            let room = room_at(&book, leaf).unwrap();
            let l = (room.file.link.iter())
                .find(|l| l.to == room.file.room && (l.from, l.to_part) == (MAIN, key))
                .unwrap();
            link_both_ages(&book, room, l)
        }
    }

    fn two(via: Via, needs: &str) -> Vec<(Via, String)> {
        vec![(via, needs.to_owned()); 2]
    }

    /// Shared, a zone goes to the other age's map with its name and its
    /// links, and each names the other. Split, the two stay.
    #[test]
    fn a_zone_is_shared_with_the_other_age_and_split() {
        needs_names!();
        let f = Field::new("ages-zone");
        f.add(f.ledge);
        assert_eq!(f.both(&f.child, f.ledge), None);
        let (there, outline) = share_zone(&f.dir, &f.child, f.ledge).unwrap();
        assert_eq!(
            (there.leaf.as_str(), outline.floor.as_str()),
            (f.adult.as_str(), "1F")
        );
        assert_eq!(outline.rings[0].len(), 3);
        assert_eq!(outline.heights, [[Some(2.0); 3]], "its spot's");
        let book = f.book();
        let adult = room_at(&book, &f.adult).unwrap();
        assert_eq!(adult.file.part_names()[&there.key], "Fake Ledge");
        assert_eq!(zone_both_ages(&book, adult, there.key), Some(true));
        assert_eq!(f.links(&f.adult, there.key), two(Via::Walk, "always"));
        assert_eq!(f.both(&f.child, f.ledge), Some(true));
        let zones = zones_of(&f.dir, &f.adult, there.key).unwrap();
        assert_eq!((&zones[0], zones[1].key), (&there, f.ledge));
        assert!(share_zone(&f.dir, &f.child, f.ledge).is_err());

        split_zone(&f.dir, &f.adult, there.key).unwrap();
        assert_eq!(zones_of(&f.dir, &f.child, f.ledge).unwrap().len(), 1);
        assert_eq!(f.links(&f.adult, there.key), two(Via::Walk, "always"));
        assert_eq!(f.both(&f.child, f.ledge), None);
    }

    /// The other age's zone of the same name is the match, and one that
    /// another zone names is alone.
    #[test]
    fn a_namesake_is_the_match_and_a_one_sided_match_is_none() {
        needs_names!();
        let f = Field::new("ages-namesake");
        let own = Field::zone(&f.dir, &f.adult, "Fake Ledge");
        let (there, ..) = share_zone(&f.dir, &f.child, f.ledge).unwrap();
        assert_eq!(there.key, own);
        delete_zone(&f.dir, &f.child, f.ledge).unwrap();
        let again = Field::zone(&f.dir, &f.child, "Fake Bridge");
        assert_eq!(again, f.ledge, "the freed key");
        assert_eq!(zones_of(&f.dir, &f.adult, own).unwrap().len(), 1);
        assert_eq!(zones_of(&f.dir, &f.child, again).unwrap().len(), 1);
    }

    /// A link of both ages is added, changed, made one way and deleted on
    /// both maps.
    #[test]
    fn a_link_of_both_ages_changes_on_both() {
        needs_names!();
        let f = Field::new("ages-link");
        let there = share_zone(&f.dir, &f.child, f.ledge).unwrap().0.key;
        f.add(f.ledge);
        assert_eq!(f.links(&f.adult, there), two(Via::Walk, "always"));
        let bombs = LinkChange {
            needs: Some("bombs".into()),
            ..Default::default()
        };
        f.change(&f.adult, there, bombs);
        assert_eq!(f.links(&f.child, f.ledge), two(Via::Walk, "bombs"));
        f.edit(|b| LinkEdit::Both(f.at(b, &f.child, f.ledge, Via::Walk), false));
        assert_eq!(f.links(&f.adult, there).len(), 1);
        f.edit(|b| LinkEdit::Delete(f.at(b, &f.child, f.ledge, Via::Walk)));
        assert!(f.links(&f.adult, there).is_empty());
    }

    /// Two rules that say the same way between two zones are one link.
    #[test]
    fn a_second_link_by_the_same_way_is_refused() {
        needs_names!();
        let f = Field::new("ages-twice");
        let link = |needs: &'static str| {
            let (files, book) = load(&f.dir).unwrap();
            let new = NewLink {
                at: f.at(&book, &f.child, f.ledge, Via::Walk),
                needs,
                why: "",
                both: false,
            };
            let after = relink(files.clone(), &book, &LinkEdit::Add(new))?;
            save(&f.dir, &files, &after).map(drop)
        };
        link("dive").unwrap();
        link("hover-jump").unwrap();
        let ways = [(Via::Dive, "dive"), (Via::Jump, "hover-jump")];
        assert_eq!(
            f.links(&f.child, f.ledge),
            ways.map(|(v, n)| (v, n.to_owned()))
        );
        let err = link("jump and bombs").unwrap_err().to_string();
        assert!(err.contains("a jump that way already"), "{err}");
        // A rule changed to say a way that's taken, too.
        let (files, book) = load(&f.dir).unwrap();
        let change = LinkChange {
            needs: Some("dive".into()),
            ..Default::default()
        };
        let at = f.at(&book, &f.child, f.ledge, Via::Jump);
        let err = relink(files, &book, &LinkEdit::Change(at, change)).unwrap_err();
        assert!(err.to_string().contains("a dive that way already"), "{err}");
    }

    /// Split off, a child's swim leaves the adult's walk as it was. Of both
    /// again, the other age's takes this one's.
    #[test]
    fn a_link_split_by_age_goes_each_its_own_way() {
        needs_names!();
        let f = Field::new("ages-split");
        let there = share_zone(&f.dir, &f.child, f.ledge).unwrap().0.key;
        f.add(f.ledge);
        f.edit(|b| LinkEdit::Ages(f.at(b, &f.child, f.ledge, Via::Walk), false));
        assert_eq!(f.both(&f.adult, there), Some(false));
        let swim = LinkChange {
            needs: Some("swim".into()),
            back: Back::Paired,
            ..Default::default()
        };
        f.change(&f.child, f.ledge, swim);
        assert_eq!(f.links(&f.child, f.ledge), two(Via::Swim, "swim"));
        assert_eq!(f.links(&f.adult, there), two(Via::Walk, "always"));
        f.edit(|b| LinkEdit::Ages(f.at(b, &f.child, f.ledge, Via::Swim), true));
        assert_eq!(f.links(&f.adult, there), two(Via::Swim, "swim"));
        assert_eq!(f.both(&f.adult, there), Some(true));
    }
}

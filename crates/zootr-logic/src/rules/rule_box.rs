//! The editor's rule box (hand-owned places spec, C2): the words a rule
//! may say in a place, and whether a rule reads there as the loader
//! would read it. A switch is typed by its short name, which a file
//! keeps as `flag:#hash` (`switches`).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail};

use super::rooms::{BEAN, LOCK, Place, Room, WATER, level_lacked, room_part, rule, says_small_key};
use super::switches::Switches;
use super::words::water_word;
use super::{Book, Ctx, flag_named, tricks};

/// A word a rule may say, with what it means.
pub struct Word {
    pub word: String,
    pub doc: String,
}

/// The place `folder`.
fn place<'b>(book: &'b Book, folder: &str) -> Result<&'b Place> {
    (book.places.iter())
        .find(|p| p.folder == folder)
        .with_context(|| format!("no place {folder}"))
}

/// The rooms of `place`.
fn rooms_of<'b>(book: &'b Book, place: &Place) -> Vec<&'b Room> {
    (book.rooms.iter())
        .filter(|r| place.holds(&r.node))
        .collect()
}

/// Each small-key door's word in `rooms`, with the rooms and parts it
/// joins.
fn doors<'r>(rooms: &[&'r Room]) -> BTreeMap<&'r str, BTreeSet<String>> {
    let mut doors: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for r in rooms {
        for l in &r.file.link {
            for w in l.expr.words().filter(|w| w.starts_with(LOCK)) {
                let joins = doors.entry(w).or_default();
                joins.extend([room_part(r.file.room, l.from), room_part(l.to, l.to_part)]);
            }
        }
    }
    doors
}

/// Each bean's word `rooms` plant, with where its soil is.
fn beans(rooms: &[&Room]) -> BTreeMap<String, String> {
    (rooms.iter())
        .flat_map(|r| r.file.bean.iter().map(|b| (b.word(), b.place())))
        .collect()
}

/// What a rule in place `folder` may say: `always`, the ages, each
/// ability with what it stands for, each item, boss and event word, the
/// place's switches by name, its small-key doors with the rooms each
/// joins, its beans and its water's levels.
pub fn words(book: &Book, folder: &str) -> Result<Vec<Word>> {
    let place = place(book, folder)?;
    let word = |(word, doc)| Word { word, doc };
    let mut out: Vec<Word> = super::schema::values::needs()
        .words()
        .into_iter()
        .map(word)
        .collect();
    let rooms = rooms_of(book, place);
    let flags: BTreeMap<u32, (&str, u32)> = (rooms.iter())
        .flat_map(|r| {
            r.file
                .flag
                .iter()
                .map(|f| (f.hash, (f.name.as_str(), r.file.room)))
        })
        .collect();
    for (hash, short) in Switches::of(book, Some(place)).names() {
        let (name, room) = flags.get(&hash).copied().unwrap_or_default();
        let doc = format!("{name}, set in room {room}");
        out.push(word((format!("switch:{short}"), doc)));
    }
    for (lock, joins) in doors(&rooms) {
        let joins = joins.into_iter().collect::<Vec<_>>().join(" and ");
        let doc = format!("The small-key door joining {joins}");
        out.push(word((lock.to_owned(), doc)));
    }
    for (bean, at) in beans(&rooms) {
        out.push(word((bean, format!("The bean planted at {at}"))));
    }
    for level in place.water.iter().flat_map(|w| &w.levels) {
        out.push(word((format!("{WATER}{level}"), water_word(level))));
    }
    Ok(out)
}

/// `text`, a rule typed in place `folder`, as its file keeps it: refused
/// with the first thing that doesn't read, as the loader would refuse it.
pub fn check(book: &Book, folder: &str, text: &str) -> Result<String> {
    let place = place(book, folder)?;
    let kept = Switches::of(book, Some(place)).store(text.trim())?;
    let mut expr = rule(&kept)?;
    tricks::scope(&mut expr, folder);
    book.need(&expr, &Ctx::for_checks())?;
    let rooms = rooms_of(book, place);
    let set: BTreeSet<u32> = (rooms.iter())
        .flat_map(|r| r.file.flag.iter().map(|f| f.hash))
        .collect();
    // A bean's ride may start in another place.
    let planted: BTreeSet<String> = (book.rooms.iter())
        .flat_map(|r| r.file.bean.iter().map(|b| b.word()))
        .collect();
    let doors = doors(&rooms);
    for w in expr.words() {
        if let Some(hash) = flag_named(w)
            && !set.contains(&hash)
        {
            bail!("no switch in {} sets flag #{hash:08x}", place.name);
        }
        if w.starts_with(BEAN) && !planted.contains(w) {
            bail!("no soil plants {w}");
        }
        if w.starts_with(LOCK) && !doors.contains_key(w) {
            bail!("no small-key door in {} is {w}", place.name);
        }
    }
    if let Some(level) = level_lacked(&expr, Some(place)) {
        bail!("the water of {} has no {WATER}{level}", place.name);
    }
    let keyed = (book.rooms.iter())
        .any(|r| place.holds(&r.node) && crate::keys::dungeon_in(&r.node).is_some());
    if keyed && says_small_key(&expr) {
        bail!("`small-key` says no door here: name its door, `{LOCK}` and its id");
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::*;
    use crate::settings::{TrickAt, tricks::ITEMS};

    /// The Deku Tree: moved in this branch's data, with switches.
    const DEKU: &str = Area::DekuTree.word();

    #[test]
    fn the_words_hold_the_abilities_and_the_places_switches() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let words = words(book, DEKU).unwrap();
        let has = |w: &str| words.iter().any(|x| x.word == w);
        assert!(has("always") && has("adult") && has("swim"));
        assert!(words.iter().any(|w| w.word.starts_with("item:")));
        let switch = words
            .iter()
            .find(|w| w.word.starts_with("switch:"))
            .expect("a switch");
        assert!(switch.doc.contains("set in room"), "{}", switch.doc);
    }

    #[test]
    fn a_rule_is_kept_by_hash_or_refused_with_why() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let words = words(book, DEKU).unwrap();
        let switch = &words
            .iter()
            .find(|w| w.word.starts_with("switch:"))
            .unwrap()
            .word;
        let kept = check(book, DEKU, &format!("swim and {switch}")).unwrap();
        assert!(kept.starts_with("swim and flag:#"), "{kept}");
        let refused = |text: &str| check(book, DEKU, text).unwrap_err().to_string();
        assert!(!refused("swim and (bombs").is_empty());
        assert!(refused("fake-word").contains("fake-word"));
        assert!(refused("switch:fake-nothing").contains("fake-nothing"));
        assert!(refused("flag:#0badf1a6").contains("0badf1a6"));
        assert!(refused("bean:fake-soil").contains("bean:fake-soil"));
    }

    /// An item's word is typed bare where its place has a toggle, and with
    /// another place's written out anywhere. The file keeps what was typed.
    #[test]
    fn an_items_word_needs_a_toggle_where_its_typed() {
        needs_names!();
        let book = Book::built_in().unwrap();
        for item in ITEMS {
            let err = check(book, DEKU, item.word).unwrap_err().to_string();
            let says = format!("`{}` is asked in {DEKU}", item.word);
            assert!(err.contains(&says), "{err}");
            assert!(check(book, DEKU, &format!("{}:{DEKU}", item.word)).is_err());
        }
        for at in TrickAt::ALL {
            let (word, scope) = (at.item().word, at.scope().word());
            let written = format!("{word}:{scope}");
            assert_eq!(check(book, DEKU, &written).unwrap(), written);
            if place(book, scope).is_ok() {
                assert_eq!(check(book, scope, word).unwrap(), word);
            }
        }
    }

    #[test]
    fn a_small_key_door_is_one_of_the_places_own() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let (folder, lock) = (book.places.iter())
            .find_map(|p| {
                let words = words(book, &p.folder).unwrap();
                let lock = words.into_iter().find(|w| w.word.starts_with(LOCK))?;
                Some((&p.folder, lock.word))
            })
            .unwrap();
        assert_eq!(check(book, folder, &lock).unwrap(), lock);
        let err = check(book, folder, "lock:42").unwrap_err().to_string();
        assert!(err.contains("lock:42"), "{err}");
        assert!(check(book, DEKU, &lock).is_err(), "another place's door");
    }

    /// Each bean and water level the check takes is offered.
    #[test]
    fn the_words_hold_the_places_beans_and_water() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let (mut beans, mut levels) = (0, 0);
        for place in &book.places {
            let offered = words(book, &place.folder).unwrap();
            let has = |w: &str| offered.iter().any(|x| x.word == w);
            let rooms = book.rooms.iter().filter(|r| place.holds(&r.node));
            for b in rooms.flat_map(|r| &r.file.bean) {
                assert!(has(&b.word()), "{}: {}", place.name, b.word());
                beans += 1;
            }
            for l in place.water.iter().flat_map(|w| &w.levels) {
                assert!(has(&format!("{WATER}{l}")), "{}: {l}", place.name);
                levels += 1;
            }
        }
        assert!(beans > 0 && levels > 0);
    }

    /// Only the Water Temple's water has levels, and only its own.
    #[test]
    fn a_level_is_one_of_the_places_water() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let (water, level) = (book.places.iter())
            .find_map(|p| Some((&p.folder, p.water.as_ref()?.levels.first()?)))
            .unwrap();
        let word = format!("water:{level}");
        assert_eq!(check(book, water, &word).unwrap(), word);
        for (place, text) in [(DEKU, word.as_str()), (water, "water:fake-high")] {
            let err = check(book, place, text).unwrap_err().to_string();
            assert!(err.contains(text), "{place}: {err}");
        }
    }
}

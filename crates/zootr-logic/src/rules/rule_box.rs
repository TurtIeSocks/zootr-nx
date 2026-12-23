//! The editor's rule box (hand-owned places spec, C2): the words a rule
//! may say in a place, and whether a rule reads there as the loader
//! would read it. A switch is typed by its short name, which a file
//! keeps as `flag:#hash` (`switches`).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail};

use super::rooms::{BEAN, LOCK, Place, WATER, level_lacked, room_part, rule, says_small_key};
use super::switches::Switches;
use super::{Book, Ctx, Expr, flag_hash};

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

/// Each word of `expr`.
fn each_word<'e>(expr: &'e Expr, out: &mut Vec<&'e str>) {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().for_each(|e| each_word(e, out)),
        Expr::Word(w) => out.push(w),
    }
}

/// What a rule in place `folder` may say: `always`, the ages, each
/// ability with what it stands for, each item, boss and event word, the
/// place's switches by name and its small-key doors with the rooms each
/// joins.
pub fn words(book: &Book, folder: &str) -> Result<Vec<Word>> {
    let place = place(book, folder)?;
    let word = |(word, doc)| Word { word, doc };
    let mut out: Vec<Word> = super::schema::values::needs()
        .words()
        .into_iter()
        .map(word)
        .collect();
    let rooms: Vec<_> = (book.rooms.iter())
        .filter(|r| place.holds(&r.node))
        .collect();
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
    let mut doors: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in &rooms {
        for l in &r.file.link {
            let mut words = vec![];
            each_word(&l.expr, &mut words);
            for w in words.into_iter().filter(|w| w.starts_with(LOCK)) {
                let joins = doors.entry(w.to_owned()).or_default();
                joins.extend([room_part(r.file.room, l.from), room_part(l.to, l.to_part)]);
            }
        }
    }
    for (lock, joins) in doors {
        let joins = joins.into_iter().collect::<Vec<_>>().join(" and ");
        out.push(word((lock, format!("The small-key door joining {joins}"))));
    }
    Ok(out)
}

/// `text`, a rule typed in place `folder`, as its file keeps it: refused
/// with the first thing that doesn't read, as the loader would refuse it.
pub fn check(book: &Book, folder: &str, text: &str) -> Result<String> {
    let place = place(book, folder)?;
    let kept = Switches::of(book, Some(place)).store(text.trim())?;
    let expr = rule(&kept)?;
    book.need(&expr, &Ctx::for_checks())?;
    let set: BTreeSet<u32> = (book.rooms.iter())
        .filter(|r| place.holds(&r.node))
        .flat_map(|r| r.file.flag.iter().map(|f| f.hash))
        .collect();
    let planted: BTreeSet<String> = (book.rooms.iter())
        .flat_map(|r| r.file.bean.iter().map(|b| b.word()))
        .collect();
    let mut words = vec![];
    each_word(&expr, &mut words);
    for w in words {
        if let Some(hash) = w.strip_prefix("flag:").and_then(flag_hash)
            && !set.contains(&hash)
        {
            bail!("no switch in {} sets flag #{hash:08x}", place.name);
        }
        if w.starts_with(BEAN) && !planted.contains(w) {
            bail!("no soil plants {w}");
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

    /// The Deku Tree: moved in this branch's data, with switches.
    const DEKU: &str = Area::DekuTree.word();

    #[test]
    fn the_words_hold_the_abilities_and_the_places_switches() {
        needs_names!();
        let book = Book::load().unwrap();
        let words = words(&book, DEKU).unwrap();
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
        let book = Book::load().unwrap();
        let words = words(&book, DEKU).unwrap();
        let switch = &words
            .iter()
            .find(|w| w.word.starts_with("switch:"))
            .unwrap()
            .word;
        let kept = check(&book, DEKU, &format!("swim and {switch}")).unwrap();
        assert!(kept.starts_with("swim and flag:#"), "{kept}");
        let refused = |text: &str| check(&book, DEKU, text).unwrap_err().to_string();
        assert!(!refused("swim and (bombs").is_empty());
        assert!(refused("fake-word").contains("fake-word"));
        assert!(refused("switch:fake-nothing").contains("fake-nothing"));
        assert!(refused("flag:#0badf1a6").contains("0badf1a6"));
        assert!(refused("bean:fake-soil").contains("bean:fake-soil"));
    }

    /// Only the Water Temple's water has levels, and only its own.
    #[test]
    fn a_level_is_one_of_the_places_water() {
        needs_names!();
        let book = Book::load().unwrap();
        let (water, level) = (book.places.iter())
            .find_map(|p| Some((&p.folder, p.water.as_ref()?.levels.first()?)))
            .unwrap();
        let word = format!("water:{level}");
        assert_eq!(check(&book, water, &word).unwrap(), word);
        for (place, text) in [(DEKU, word.as_str()), (water, "water:fake-high")] {
            let err = check(&book, place, text).unwrap_err().to_string();
            assert!(err.contains(text), "{place}: {err}");
        }
    }
}

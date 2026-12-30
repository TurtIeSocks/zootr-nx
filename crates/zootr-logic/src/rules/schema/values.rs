//! The values a field may hold, from the book and the game's names,
//! each with the words its hover shows.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::super::files::{self, Ability};
use super::super::{
    ALWAYS, Book, DOOR_SONG_HELD, DOOR_SONG_PLAYED, DOOR_SONG_UNASKED, RANDOMIZER, kinds, rooms,
};
use crate::logic::regions::bare_map;
use crate::vocab::{Beat, Deed, Event, Item, Place, place_word};

/// A field's values, each with its hover, in order.
#[derive(Default)]
pub(in crate::rules) struct Values(Vec<(Value, String)>);

impl Values {
    fn push(&mut self, value: impl Into<Value>, doc: impl Into<String>) {
        self.0.push((value.into(), doc.into()));
    }

    /// These values, then `more`'s.
    pub(super) fn extend(&mut self, more: Self) {
        self.0.extend(more.0);
    }

    /// Each value as a word, with its hover.
    pub(in crate::rules) fn words(self) -> Vec<(String, String)> {
        (self.0.into_iter())
            .filter_map(|(v, doc)| Some((v.as_str()?.to_owned(), doc)))
            .collect()
    }

    /// The schema of a field that holds one of them: Taplo completes each
    /// and hovers its words (`x-taplo.docs.enumValues`).
    pub(super) fn schema(&self) -> Value {
        let (values, docs): (Vec<&Value>, Vec<&String>) =
            self.0.iter().map(|(v, d)| (v, d)).unzip();
        json!({ "enum": values, "x-taplo": { "docs": { "enumValues": docs } } })
    }
}

/// Each check by its players' name, then each holder that is no check by
/// its label: what a `[[check]]` may name.
pub(super) fn checks(book: &Book) -> Values {
    let names = crate::check_names::all();
    let mut all: BTreeMap<u64, String> = names.clone();
    for (hash, label) in holders(book) {
        all.entry(hash).or_insert(label);
    }
    let mut out = Values::default();
    for (hash, name) in all {
        out.push(hash, name);
    }
    out
}

/// Every holder a room file names that players have no name for, by its
/// label, if it has one yet.
fn holders(book: &Book) -> BTreeMap<u64, String> {
    let names = crate::check_names::all();
    (book.rooms.iter())
        .flat_map(|r| &r.file.check)
        .filter(|c| !names.contains_key(&c.hash))
        .map(|c| (c.hash, c.name.clone()))
        .collect()
}

/// What `non-checks.toml` may label: every holder that is no check.
pub(super) fn undealt(book: &Book) -> Values {
    let mut out = Values::default();
    for (hash, label) in holders(book) {
        out.push(hash, label);
    }
    out
}

/// A `needs` of one word: `always`, an era, an ability word (hovering its
/// rule), or an item, boss or event word.
pub(in crate::rules) fn needs() -> Values {
    let mut out = Values::default();
    out.push(ALWAYS, "Always met");
    out.push("child", "Link is a child");
    out.push("adult", "Link is an adult");
    out.push(RANDOMIZER, "A randomizer, not a Vanilla+ game");
    out.push(
        DOOR_SONG_PLAYED,
        "A Closed Door of Time takes its song at the altar: no randomizer, or an old seed",
    );
    out.push(
        DOOR_SONG_HELD,
        "A Closed Door of Time asks for its song held",
    );
    out.push(
        DOOR_SONG_UNASKED,
        "A Closed Door of Time asks for no song: an old seed",
    );
    for file in [files::ABILITIES, crate::damage::breaks::FILE] {
        let mut built = super::super::data::tree().iter();
        let Some((_, text)) = built.find(|(p, _)| *p == file) else {
            continue;
        };
        let abilities: BTreeMap<String, Ability> =
            toml::from_str(text).expect("the ability words read");
        for (word, ability) in abilities {
            out.push(word, ability.needs);
        }
    }
    let mut items: Vec<_> = Item::all_held().collect();
    items.sort_by_key(|(item, _)| item.word());
    for (item, name) in items {
        let doc = crate::english::item(name).map_or_else(|| words(item.word()), str::to_owned);
        out.push(format!("item:{item}"), doc);
    }
    for &beat in Beat::ALL {
        let doc = format!("{} beaten", words(beat.word()));
        out.push(Deed::Beat(beat).to_string(), doc);
    }
    for &event in Event::ALL {
        let doc = format!("Story event: {}", words(event.word()));
        out.push(Deed::Event(event).to_string(), doc);
    }
    out
}

/// Each soil's bean a rule may ask for, planted.
pub(super) fn beans(book: &Book) -> Values {
    let mut out = Values::default();
    for bean in book.beans() {
        out.push(bean.word(), format!("Bean planted: {}", bean.place()));
    }
    out
}

/// A word's parts as a title: `king-dodongo` is "King Dodongo".
fn words(word: &str) -> String {
    let title = |part: &str| {
        let mut c = part.chars();
        c.next()
            .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
    };
    word.split('-').map(title).collect::<Vec<_>>().join(" ")
}

/// What a source gives: an item, boss or event word.
pub(super) fn items() -> Values {
    let mut out = Values::default();
    for (word, doc) in needs().0 {
        if word.as_str().is_some_and(|w| w.contains(':')) {
            out.push(word, doc);
        }
    }
    out
}

/// The place holding the map `node`, by its name, else its place word
/// as a title.
fn place_name(book: &Book, node: &str) -> String {
    match rooms::place_of(&book.places, node) {
        Some(place) => place.name.clone(),
        None => words(place_word(node)),
    }
}

/// Every place word, hovering the place that holds its map.
pub(super) fn places(book: &Book) -> Values {
    let mut out = Values::default();
    for place in Place::ALL {
        out.push(place.word(), place_name(book, place.name().get()));
    }
    out
}

/// A place word, or a folder of a place's maps: every map below it.
pub(super) fn froms(book: &Book) -> Values {
    let mut out = places(book);
    let mut folders: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for place in &book.places {
        for (dir, node) in &place.maps {
            let parts: Vec<&str> = dir.split('/').filter(|d| !d.is_empty()).collect();
            for n in 1..=parts.len() {
                let folder = format!("{}/{}", place.folder, parts[..n].join("/"));
                let word = place_word(node).to_owned();
                folders.entry(folder).or_default().insert(word);
            }
        }
    }
    for (folder, words) in folders {
        let words: Vec<String> = words.into_iter().collect();
        out.push(folder, format!("every map below: {}", words.join(", ")));
    }
    out
}

/// A place word, or a map's without its era where it has a copy per era:
/// where a check stands.
pub(super) fn copied(book: &Book) -> Values {
    let mut out = places(book);
    let words: BTreeSet<&str> = Place::ALL.iter().map(|p| p.word()).collect();
    for (word, place) in bare_words(book) {
        if !words.contains(&*word) {
            out.push(word, format!("{place}: every copy of the map"));
        }
    }
    out
}

/// A map's place word without its era: what a region's `map` names.
pub(super) fn bare_maps(book: &Book) -> Values {
    let mut out = Values::default();
    for (word, place) in bare_words(book) {
        out.push(word, place);
    }
    out
}

/// Every map's word without its era, with the place that holds it.
fn bare_words(book: &Book) -> BTreeMap<String, String> {
    let mut seen = BTreeMap::new();
    for map in Place::ALL {
        seen.entry(bare_map(map.word()).to_owned())
            .or_insert_with(|| place_name(book, map.name().get()));
    }
    seen
}

/// Every object kind, hovering its name and group.
pub(super) fn kinds(book: &Book) -> Values {
    let mut all: BTreeMap<u32, String> = BTreeMap::new();
    for kind in &book.kinds {
        let file = kind
            .origin
            .path
            .strip_prefix(kinds::DIR)
            .unwrap_or_default();
        let group = file.split('.').next().unwrap_or_default();
        all.insert(
            kind.hash,
            format!("{:#010x} {} ({group})", kind.hash, kind.name),
        );
    }
    let mut out = Values::default();
    for (hash, doc) in all {
        out.push(hash, doc);
    }
    out
}

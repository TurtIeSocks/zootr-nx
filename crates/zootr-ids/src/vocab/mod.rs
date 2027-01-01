//! The words the rule files use for the game's own names. Each word maps
//! to a `known` const, so no rule file spells a name out: `item:kokiri-sword`
//! is an item, `beat:gohma` a boss defeat, `event:carpenters-freed` a story
//! event, and a place is its node's word.
//! A word the table lacks is an error naming the word.
//!
//! Words are lowercase and hyphenated, as a player would say them. A place
//! keeps its era suffix, so the graph has the nodes the game's data does.
//!
//! Each table is a file of its own, and each knows only its own rows. `spell`
//! is the one that reads across them.

mod deeds;
mod items;
mod places;
mod spell;

pub use deeds::{BEAT, Beat, Deed, Done, EVENT, Event, IMPLIES, done, done_key, is_deed_id};
pub use items::{ITEM_PREFIXES, Item, MASKS};
pub use places::{Place, node, place_path, place_word};
pub use spell::{id, spelled};

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::known::{ItemName, Name};

    type Rows = Vec<(&'static str, &'static Name)>;

    fn every_table() -> [(&'static str, Rows); 5] {
        fn words(items: impl Iterator<Item = (Item, &'static ItemName)>) -> Rows {
            items
                .map(|(item, name)| (item.word(), name.name()))
                .collect()
        }
        let beats = Beat::ALL.iter().map(|b| (b.word(), b.name()));
        let events = Event::ALL.iter().map(|e| (e.word(), e.name()));
        let places = Place::ALL.iter().map(|p| (p.word(), p.name().name()));
        [
            ("item", words(Item::all_held())),
            ("slot", words(Item::all_slots())),
            ("beat", beats.collect()),
            ("event", events.collect()),
            ("place", places.collect()),
        ]
    }

    #[test]
    fn every_entry_resolves_against_the_dump() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let missing: Vec<_> = every_table()
            .into_iter()
            .flat_map(|(kind, table)| table.into_iter().map(move |(w, n)| (kind, w, n)))
            .filter(|(_, _, n)| n.get().starts_with('#'))
            .map(|(kind, word, _)| format!("{kind}:{word}"))
            .collect();
        assert!(missing.is_empty(), "not in the dump: {missing:?}");
    }

    #[test]
    fn no_two_words_share_a_const() {
        for (kind, table) in every_table() {
            let mut words = BTreeSet::new();
            let mut consts = BTreeSet::new();
            for (word, name) in table {
                assert!(words.insert(word), "{kind} word `{word}` twice");
                assert!(
                    consts.insert(name.0),
                    "{kind} word `{word}` repeats a const"
                );
            }
        }
        let items: BTreeSet<&str> = Item::ALL.iter().map(|i| i.word()).collect();
        assert_eq!(items.len(), Item::ALL.len(), "one word on two rows");
    }
}

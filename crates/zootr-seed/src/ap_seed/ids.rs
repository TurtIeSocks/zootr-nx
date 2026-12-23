//! AP ids, append-only: a check or item keeps its id for good, and an id
//! is never handed out twice.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::known::ItemName;

#[derive(Default, Serialize, Deserialize)]
pub struct Ids {
    /// By check hash.
    locations: BTreeMap<String, u64>,
    /// By our hash of the item's actor, so the file names no actor.
    items: BTreeMap<String, u64>,
}

/// The AP world's table, as the app ships it.
pub const IDS: &str = include_str!("../../../../ap/znx/data/ids.json");

impl Ids {
    pub fn load() -> anyhow::Result<Self> {
        Ok(serde_json::from_str(IDS)?)
    }

    pub fn location(&mut self, hash: u64) -> u64 {
        take(&mut self.locations, hash.to_string())
    }

    pub fn item(&mut self, actor: &str) -> u64 {
        self.item_as(actor, false)
    }

    /// `actor`'s id, or with `plain` its second: a line's first level goes
    /// by its line's name with progressive items on and its own with them
    /// off (`names::levels`), and a name keeps one id. The Magic Meter's two
    /// are the other way round: a release shipped its plain name under the
    /// first id (`ap::released`).
    pub fn item_as(&mut self, actor: &str, plain: bool) -> u64 {
        take(&mut self.items, item_key(actor, plain_form(plain)))
    }

    /// Ring copy `actor`'s second id, for its name where its keys come as
    /// a ring (`names::ring_name`).
    pub fn ring(&mut self, actor: &str) -> u64 {
        take(&mut self.items, item_key(actor, RING))
    }

    pub fn location_id(&self, hash: u64) -> Option<u64> {
        self.locations.get(&hash.to_string()).copied()
    }

    pub fn item_id(&self, actor: &str) -> Option<u64> {
        self.id_as(actor, "")
    }

    fn id_as(&self, actor: &str, form: &str) -> Option<u64> {
        self.items.get(&item_key(actor, form)).copied()
    }

    /// Each of `actors` the table has an id for, by that id, every id of
    /// one with more.
    pub fn actors(&self, actors: impl IntoIterator<Item = ItemName>) -> HashMap<u64, ItemName> {
        let ids = |a: ItemName| {
            ["", PLAIN, RING]
                .into_iter()
                .filter_map(move |f| self.id_as(&a, f))
        };
        actors
            .into_iter()
            .flat_map(|a| ids(a).map(move |id| (id, a)))
            .collect()
    }
}

/// The key suffixes of an actor's second ids: a line's first level by its
/// own name, a ring copy by its ring's.
const PLAIN: &str = "-plain";
const RING: &str = "-ring";

fn plain_form(plain: bool) -> &'static str {
    if plain { PLAIN } else { "" }
}

fn item_key(actor: &str, form: &str) -> String {
    format!("{:016x}{form}", crate::known::hash(actor))
}

/// `key`'s id, or the next one after every id the table has given.
fn take(table: &mut BTreeMap<String, u64>, key: String) -> u64 {
    let next = table.values().max().map_or(1, |m| m + 1);
    *table.entry(key).or_insert(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_stays_and_a_new_key_takes_the_next() {
        let mut ids = Ids::default();
        assert_eq!((ids.location(30), ids.location(10)), (1, 2));
        assert_eq!(ids.location(30), 1);
        let mut again: Ids = serde_json::from_str(&serde_json::to_string(&ids).unwrap()).unwrap();
        assert_eq!((again.location(10), again.location(20)), (2, 3));
    }

    #[test]
    fn an_item_s_plain_id_is_its_second_and_both_find_it() {
        let mut ids = Ids::default();
        let (id, plain) = (
            ids.item("Item_FakeLine"),
            ids.item_as("Item_FakeLine", true),
        );
        assert_ne!(id, plain);
        let actors = ids.actors([ItemName::of("Item_FakeLine")]);
        assert_eq!(
            (actors[&id].get(), actors[&plain].get()),
            ("Item_FakeLine", "Item_FakeLine")
        );
    }

    #[test]
    fn a_ring_copy_s_ring_id_is_its_own_and_finds_it() {
        let mut ids = Ids::default();
        let (id, ring) = (ids.item("Item_FakeRing"), ids.ring("Item_FakeRing"));
        assert_ne!(id, ring);
        let actors = ids.actors([ItemName::of("Item_FakeRing")]);
        assert_eq!(
            (actors[&id].get(), actors[&ring].get()),
            ("Item_FakeRing", "Item_FakeRing")
        );
    }

    #[test]
    fn a_retired_key_keeps_its_id_from_the_next() {
        let mut ids = Ids::default();
        ids.location(1);
        ids.location(2);
        ids.locations.retain(|k, _| k == "2");
        // The table still holds 2's id, so a new key takes 3, never 1.
        assert_eq!(ids.location(5), 3);
    }
}

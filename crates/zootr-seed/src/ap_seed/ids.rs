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

    pub fn item(&mut self, item: &ItemName) -> u64 {
        self.item_as(item, false)
    }

    /// `item`'s id, or with `plain` its second: a line's first level goes
    /// by its line's name with progressive items on and its own with them
    /// off (`names::levels`), and a name keeps one id. The Magic Meter's two
    /// are the other way round: a release shipped its plain name under the
    /// first id (`ap::released`).
    pub fn item_as(&mut self, item: &ItemName, plain: bool) -> u64 {
        take(&mut self.items, item_key(item, plain_form(plain)))
    }

    /// Ring copy `item`'s second id, for its name where its keys come as
    /// a ring (`names::ring_name`).
    pub fn ring(&mut self, item: &ItemName) -> u64 {
        take(&mut self.items, item_key(item, RING))
    }

    /// Ammo pack `item`'s second id, for its name where Pack Sizes counts
    /// it (`names::pack_name`).
    pub fn pack(&mut self, item: &ItemName) -> u64 {
        take(&mut self.items, item_key(item, PACK))
    }

    pub fn location_id(&self, hash: u64) -> Option<u64> {
        self.locations.get(&hash.to_string()).copied()
    }

    pub fn item_id(&self, item: &ItemName) -> Option<u64> {
        self.id_as(item, "")
    }

    fn id_as(&self, item: &ItemName, form: &str) -> Option<u64> {
        self.items.get(&item_key(item, form)).copied()
    }

    /// Each of `actors` the table has an id for, by that id, every id of
    /// one with more.
    pub fn actors(&self, actors: impl IntoIterator<Item = ItemName>) -> HashMap<u64, ItemName> {
        let ids = |a: ItemName| {
            ["", PLAIN, RING, PACK]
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
/// own name, a ring copy by its ring's, an ammo pack by one with no count.
const PLAIN: &str = "-plain";
const RING: &str = "-ring";
const PACK: &str = "-pack";

fn plain_form(plain: bool) -> &'static str {
    if plain { PLAIN } else { "" }
}

fn item_key(item: &ItemName, form: &str) -> String {
    format!("{:016x}{form}", item.0.0)
}

/// `key`'s id, or the next one after every id the table has given.
fn take(table: &mut BTreeMap<String, u64>, key: String) -> u64 {
    let next = table.values().max().map_or(1, |m| m + 1);
    *table.entry(key).or_insert(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two branches can each give out the next id, and git merges the lines.
    #[test]
    fn the_shipped_table_gives_each_id_once() {
        let ids = Ids::load().unwrap();
        for table in [&ids.locations, &ids.items] {
            let mut keys = HashMap::new();
            for (key, id) in table {
                assert_eq!(keys.insert(id, key), None, "{id} is {key}'s too");
            }
        }
    }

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
        let line = ItemName::of("Item_FakeLine");
        let (id, plain) = (ids.item(&line), ids.item_as(&line, true));
        assert_ne!(id, plain);
        let actors = ids.actors([line]);
        assert_eq!((actors[&id], actors[&plain]), (line, line));
    }

    #[test]
    fn a_ring_s_id_and_a_pack_s_are_their_own_and_find_it() {
        for second in [Ids::ring, Ids::pack] {
            let mut ids = Ids::default();
            let item = ItemName::of("Item_FakeRing");
            let (id, own) = (ids.item(&item), second(&mut ids, &item));
            assert_ne!(id, own);
            let actors = ids.actors([item]);
            assert_eq!((actors[&id], actors[&own]), (item, item));
        }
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

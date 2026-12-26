//! What each id a release shipped means. An id never changes meaning:
//! rooms and the client hold ids, and players' YAMLs (`exclude_locations`,
//! `start_inventory`, plando) hold the names that go with them.

use std::collections::{BTreeMap, BTreeSet};

use super::export::Class;
use super::ids::Ids;
use zootr_edits::pickups::variants;

use serde::Deserialize;

/// The last release's names, by id. Refreshed with each release: the
/// `world.json` and `items.json` of its tag, `git show vX.Y.Z:ap/znx/data/...`
/// (RELEASING.md).
const RELEASED: &str = include_str!("testdata/released.json");

/// Released locations renamed anyway, by id, with their new name: the
/// stable check names spec's exceptions, each one the maintainer's call.
/// Drop an entry once a release ships the new name.
const RENAMED: &[(u64, &str)] = &[
    // The four pots in the room past Dead Hand, named for the way in
    // before a play showed where they stand (the maintainer, 2026-12-25).
    (567, "BotW B1 After Dead Hand Pot 4"),
    (595, "BotW B1 After Dead Hand Pot 1"),
    (694, "BotW B1 After Dead Hand Pot 2"),
    (1046, "BotW B1 After Dead Hand Pot 3"),
];
/// Released locations taken out on purpose, by id: the Recovery Heart and
/// Green Rupee under each Deku Tree scrub, which are scrub drops, not
/// checks (#840, the scrub drops spec, 2026-12-02). Their ids stay reserved.
const DROPPED: &[u64] = &[1435, 1484, 1498, 1504, 1509, 1522];
const WORLD: &str = include_str!("../../../ap/znx/data/world.json");
const ITEMS: &str = include_str!("../../../ap/znx/data/items.json");

#[derive(Deserialize)]
struct Released {
    locations: BTreeMap<u64, String>,
    items: BTreeMap<u64, (String, Class)>,
}

#[derive(Deserialize)]
struct Named {
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct Item {
    id: u64,
    name: String,
    class: Class,
}

#[test]
fn a_released_id_keeps_its_name_and_class() {
    let released: Released = serde_json::from_str(RELEASED).unwrap();
    let world: serde_json::Value = serde_json::from_str(WORLD).unwrap();
    let checks: Vec<Named> = serde_json::from_value(world["checks"].clone()).unwrap();
    let locations: BTreeMap<u64, &str> = checks.iter().map(|c| (c.id, c.name.as_str())).collect();
    let items: Vec<Item> = serde_json::from_str(ITEMS).unwrap();
    let items: BTreeMap<u64, &Item> = items.iter().map(|i| (i.id, i)).collect();

    let ids = Ids::load().unwrap();
    let retired: BTreeSet<u64> = variants::EXCLUDED
        .iter()
        .copied()
        .chain(variants::LINKED.iter().map(|&(alternate, _)| alternate))
        .map(|hash| {
            ids.location_id(hash.hash())
                .expect("retired locations keep their reserved IDs")
        })
        .chain(DROPPED.iter().copied())
        .collect();
    for id in &retired {
        assert!(
            !locations.contains_key(id),
            "retired location {id} is active"
        );
    }

    let mut changed = Vec::new();
    for (id, name) in &released.locations {
        let name = RENAMED
            .iter()
            .find(|(renamed, _)| renamed == id)
            .map_or(name.as_str(), |&(_, new)| new);
        if !retired.contains(id) && locations.get(id) != Some(&name) {
            changed.push(format!(
                "location {id}: {name} is now {:?}",
                locations.get(id)
            ));
        }
    }
    for (id, (name, class)) in &released.items {
        match items.get(id) {
            // A trap asks no more of the fill than a filler does.
            Some(now) if now.name == *name && now.class.max(Class::Trap) >= *class => {}
            now => changed.push(format!(
                "item {id}: {name} ({class:?}) is now {:?}",
                now.map(|i| (&i.name, &i.class))
            )),
        }
    }
    assert!(
        changed.is_empty(),
        "released ids changed:\n{}",
        changed.join("\n")
    );
}

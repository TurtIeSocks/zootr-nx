//! What each check holds in the vanilla game, and the maps it's on: what
//! `oot-api`'s [`Check`] answers, by the table `zootr api lock` writes of this.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::Result;
use oot_api::Check;
use ounce_romfs::Romfs;

use super::{cows, roster, scrubs, shops};
use crate::checks::{actors, bancs, hash_of};
use crate::items;
use crate::known::{ItemName, MapName};
use crate::logic::regions::map_of;
use crate::rules::Book;
use crate::world::node_of;

/// What one check holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vanilla {
    /// `None` where the game has nothing Link can own: what a seed puts there
    /// instead is our choice, or an item of ours, like a silver rupee.
    pub item: Option<ItemName>,
    pub maps: BTreeSet<MapName>,
}

/// What every check holds. `book`'s rules say which map a gift is on.
pub fn all(romfs: &Romfs, book: &Book) -> Result<BTreeMap<Check, Vanilla>> {
    let owned: HashSet<ItemName> = items::scan(romfs)?.into_iter().map(|i| i.item).collect();
    let stands = stands(romfs)?;
    let mut found: BTreeMap<Check, Vanilla> = BTreeMap::new();
    for dealt in roster::every(romfs)? {
        // A placement of scenery has no name for players.
        let Some(check) = Check::from_hash(dealt.hash) else {
            continue;
        };
        let held = found.entry(check).or_default();
        if dealt.filler.is_none() && owned.contains(&dealt.item) {
            held.item = Some(dealt.item);
        }
        if dealt.file.starts_with("Banc/") {
            held.maps.insert(node_of(&dealt.file).0);
        } else if let Some(maps) = stands.get(&dealt.hash) {
            held.maps.extend(maps);
        } else if let Some(rule) = book.check(dealt.hash) {
            let maps = rule.places.iter().map(|(node, _)| map_of(node));
            held.maps.extend(maps.map(MapName::of));
        }
    }
    Ok(found)
}

/// The maps each scrub, shelf slot and cow stands on, by its check's hash. An
/// event gives what they hold, so their checks name that and no map.
fn stands(romfs: &Romfs) -> Result<HashMap<u64, BTreeSet<MapName>>> {
    let mut check_of: HashMap<u64, u64> = HashMap::new();
    for scrub in scrubs::checks().iter().filter_map(scrubs::of) {
        check_of.extend(scrub.hashes().map(|placed| (placed, scrub.hash())));
    }
    for slot in shops::slots(romfs)? {
        check_of.extend(slot.placements.iter().map(|placed| (*placed, slot.hash())));
    }
    for cow in cows::find(romfs)? {
        check_of.extend(cow.placements.iter().map(|p| (p.hash, cow.hash())));
    }
    let mut found: HashMap<u64, BTreeSet<MapName>> = HashMap::new();
    for (file, doc) in bancs(romfs)? {
        for actor in actors(&doc?.root)? {
            if let Some(check) = hash_of(actor).and_then(|placed| check_of.get(&placed)) {
                found.entry(*check).or_default().insert(node_of(&file).0);
            }
        }
    }
    Ok(found)
}

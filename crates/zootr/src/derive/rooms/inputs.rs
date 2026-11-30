//! What a dungeon's derive reads from the game: its maps, and every
//! check with its name in words.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use ounce_formats::Romfs;

use crate::checks::ItemCheck;
use crate::entrances::Dungeon;
use crate::known::{Name, actor};

/// The maps of `dungeon`: its own, by either age, never its boss's.
pub(super) fn maps(romfs: &Romfs, dungeon: &Dungeon) -> Result<BTreeSet<String>> {
    let node = dungeon.node.get();
    let files = crate::checks::banc_files(romfs)?;
    Ok((files.iter())
        .map(|rel| crate::warp::map_of(rel))
        .filter(|m| m.starts_with(node) && dungeon.boss.is_none_or(|b| !m.starts_with(b.get())))
        .map(str::to_owned)
        .collect())
}

/// A loose pickup's name in words, by what it is.
const LOOSE_NAMES: [(&Name, &str); 5] = [
    (actor::OBJ_RUPEE_GREEN, "Green Rupee"),
    (actor::OBJ_RUPEE_BLUE, "Blue Rupee"),
    (actor::OBJ_RUPEE_RED, "Red Rupee"),
    (actor::OBJ_RUPEE_PURPLE, "Purple Rupee"),
    (actor::OBJ_HEART, "Recovery Heart"),
];

/// Every check, every pickup kind included whatever the settings deal,
/// and each one's name in words, but a gold skulltula's, which takes its
/// room's name.
pub(super) fn checks_and_names(romfs: &Romfs) -> Result<(Vec<ItemCheck>, HashMap<u64, String>)> {
    let mut checks = crate::checks::all(romfs)?;
    checks.extend(crate::pickups::every(romfs)?);
    let by_room = |c: &ItemCheck| crate::pickups::SKULLTULAS.holds(c);
    // Named one at a time: an item Archipelago has no name for fails only its own.
    // Skulltulas take their room's name below, closer than Archipelago's.
    let mut named = (checks.iter())
        .filter(|c| !by_room(c))
        .filter_map(|c| {
            crate::ap::names::locations(romfs, std::slice::from_ref(c))
                .ok()?
                .pop_first()
        })
        .collect::<HashMap<_, _>>();
    for c in checks.iter().filter(|c| crate::pickups::LOOSE.holds(c)) {
        let name = LOOSE_NAMES.iter().find(|(a, _)| **a == *c.item);
        named.extend(name.map(|(_, n)| (c.hash, (*n).to_owned())));
    }
    Ok((checks, named))
}

//! What a derive reads from the game: its scope's maps, and every check
//! with its name in words.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use crate::checks::ItemCheck;
use crate::entrances::Dungeon;
use crate::known::{Name, actor};

/// What one derive covers: a dungeon's maps, or an overworld area's.
pub struct Scope {
    /// Its node, which names its folder and its confirmed files.
    pub node: String,
    pub label: String,
    /// Its maps, each with the room its placements seed when the game
    /// numbers none there: an overworld map is one room.
    pub maps: Vec<(String, Option<u32>)>,
    /// Its boss's map, whose exit the rule files add.
    pub boss: Option<String>,
}

impl Scope {
    /// `dungeon`'s own maps, by either age, never its boss's: the game
    /// numbers their rooms.
    pub fn dungeon(romfs: &Romfs, dungeon: &Dungeon) -> Result<Self> {
        let node = dungeon.node.get();
        let boss = dungeon.boss.map(|b| b.get().to_owned());
        let maps = (map_names(romfs)?.into_iter())
            .filter(|m| m.starts_with(node) && boss.as_ref().is_none_or(|b| !m.starts_with(b)))
            .map(|m| (m, None))
            .collect();
        Ok(Self {
            node: node.to_owned(),
            label: dungeon.label.to_owned(),
            maps,
            boss,
        })
    }

    /// A dungeon by its id (`deku-tree`), or an overworld area by its
    /// folder (`kokiri-forest`).
    pub fn of(romfs: &Romfs, id: &str) -> Result<Self> {
        if let Some(dungeon) = crate::entrances::DUNGEONS.iter().find(|d| d.id == id) {
            return Self::dungeon(romfs, dungeon);
        }
        let files = crate::checks::banc_files(romfs)?;
        let area = (files.iter())
            .filter_map(|rel| rel.strip_prefix("Banc/")?.split('/').next())
            .find(|a| crate::rules::rooms::folder(a) == id)
            .with_context(|| format!("no dungeon or area `{id}`"))?;
        Self::area(romfs, area)
    }

    /// Whether it's an overworld area, whose maps are one room each.
    pub fn is_area(&self) -> bool {
        self.maps.iter().any(|(_, seed)| seed.is_some())
    }

    /// The overworld `area` (its Banc folder, `KokiriForest`): each of its
    /// age maps is one room, numbered in name order. Demo maps (cutscene
    /// stages) are left out.
    pub fn area(romfs: &Romfs, area: &str) -> Result<Self> {
        let files = crate::checks::banc_files(romfs)?;
        let names: BTreeSet<String> = (files.iter())
            .filter(|rel| rel.strip_prefix("Banc/").and_then(|r| r.split('/').next()) == Some(area))
            .map(|rel| crate::warp::map_of(rel).to_owned())
            .filter(|m| m.starts_with(area))
            .collect();
        anyhow::ensure!(!names.is_empty(), "no maps in the area `{area}`");
        let maps = (names.into_iter().zip(1..))
            .map(|(m, n)| (m, Some(n)))
            .collect();
        Ok(Self {
            node: area.to_owned(),
            label: crate::derive::words(area),
            maps,
            boss: None,
        })
    }
}

/// Every map the Banc files place.
fn map_names(romfs: &Romfs) -> Result<BTreeSet<String>> {
    let files = crate::checks::banc_files(romfs)?;
    Ok((files.iter())
        .map(|rel| crate::warp::map_of(rel).to_owned())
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

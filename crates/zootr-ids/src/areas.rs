//! What we call each area, in English.

use anyhow::{Context, Result};

use crate::dungeon::Dungeon;
use crate::known::{MapName, map};

/// Each area that is no dungeon, by its folder. A dungeon says its own name
/// ([`Dungeon::label`]).
const AREAS: &[(&MapName, &str)] = &[
    (map::DEATH_MOUNTAIN_CRATER, "Death Mountain Crater"),
    (map::DEATH_MOUNTAIN_TRAIL, "Death Mountain Trail"),
    (map::DESERT_COLOSSUS, "Desert Colossus"),
    (map::DREAM_WORLD, "Dream World"),
    (map::GERUDO_FORTRESS, "Gerudo's Fortress"),
    (map::GERUDO_VALLEY, "Gerudo Valley"),
    (map::GORON_CITY, "Goron City"),
    (map::GRAVEYARD, "Graveyard"),
    (map::HOUNTED_WASTELAND, "Haunted Wasteland"),
    (map::GANON_CASTLE, "Outside Ganon's Castle"),
    (map::HYRULE_CASTLE, "Hyrule Castle"),
    (map::HYRULE_FIELD, "Hyrule Field"),
    (map::KAKARIKO_VILLAGE, "Kakariko Village"),
    (map::KOKIRI_FOREST, "Kokiri Forest"),
    (map::LOST_WOOD, "Lost Woods"),
    (map::MARKET, "Market"),
    (map::SACRED_FOREST_MEADOW, "Sacred Forest Meadow"),
    (map::ZORA_DOMAIN, "Zora's Domain"),
    (map::ZORA_FOUNTAIN, "Zora's Fountain"),
    (map::ZORA_RIVER, "Zora's River"),
];

/// Every area's folder and name, the dungeons first.
pub fn all() -> impl Iterator<Item = (&'static MapName, &'static str)> {
    let dungeons = (Dungeon::ALL.iter()).map(|d| (d.name(), d.label()));
    dungeons.chain(AREAS.iter().copied())
}

/// The name of the area `folder` holds.
pub fn area(folder: &str) -> Result<&'static str> {
    // By text: with no dump a name is a stand-in, which its hash isn't of.
    let named = all().find(|(f, _)| f.get() == folder);
    (named.map(|(_, name)| name)).with_context(|| format!("no English name for area {folder}"))
}

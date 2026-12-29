//! What we call each area, in English.

use anyhow::{Context, Result};

use crate::dungeon::Dungeon;
use crate::known::{AreaName, area};

/// Each area that is no dungeon. A dungeon says its own name
/// ([`Dungeon::label`]).
const AREAS: &[(&AreaName, &str)] = &[
    (area::DEATH_MOUNTAIN_CRATER, "Death Mountain Crater"),
    (area::DEATH_MOUNTAIN_TRAIL, "Death Mountain Trail"),
    (area::DESERT_COLOSSUS, "Desert Colossus"),
    (area::DREAM_WORLD, "Dream World"),
    (area::GERUDO_FORTRESS, "Gerudo's Fortress"),
    (area::GERUDO_VALLEY, "Gerudo Valley"),
    (area::GORON_CITY, "Goron City"),
    (area::GRAVEYARD, "Graveyard"),
    (area::HOUNTED_WASTELAND, "Haunted Wasteland"),
    (area::GANON_CASTLE, "Outside Ganon's Castle"),
    (area::HYRULE_CASTLE, "Hyrule Castle"),
    (area::HYRULE_FIELD, "Hyrule Field"),
    (area::KAKARIKO_VILLAGE, "Kakariko Village"),
    (area::KOKIRI_FOREST, "Kokiri Forest"),
    (area::LOST_WOOD, "Lost Woods"),
    (area::MARKET, "Market"),
    (area::SACRED_FOREST_MEADOW, "Sacred Forest Meadow"),
    (area::ZORA_DOMAIN, "Zora's Domain"),
    (area::ZORA_FOUNTAIN, "Zora's Fountain"),
    (area::ZORA_RIVER, "Zora's River"),
];

/// The pause map's areas that share another's maps, and their names.
const SHARING: &[(&str, &str)] = &[
    ("LakeHylia", "Lake Hylia"),
    ("LonLonRanch", "Lon Lon Ranch"),
    ("TimeTemple", "Temple of Time"),
];

/// What we call the pause map's area `id`: [`area`]'s, or one that shares
/// another's maps.
pub fn on_the_pause_map(id: &str) -> Result<&'static str> {
    match SHARING.iter().find(|(own, _)| *own == id) {
        Some((_, name)) => Ok(name),
        None => area(&AreaName::of(id)),
    }
}

/// The pause map's area we call `name`: [`on_the_pause_map`] the other way.
pub fn on_the_pause_map_by_name(name: &str) -> Option<&'static str> {
    let shared = SHARING.iter().map(|&(id, called)| (id, called));
    let own = all().map(|(area, called)| (area.name().get(), called));
    let mut named = shared.chain(own);
    named.find(|(_, called)| *called == name).map(|(id, _)| id)
}

/// Every area and its name, the dungeons first.
pub fn all() -> impl Iterator<Item = (AreaName, &'static str)> {
    let dungeons = (Dungeon::ALL.iter()).map(|d| (d.area(), d.label()));
    dungeons.chain(AREAS.iter().map(|&(area, name)| (*area, name)))
}

/// What we call `area`.
pub fn area(area: &AreaName) -> Result<&'static str> {
    let named = all().find(|(a, _)| a == area);
    (named.map(|(_, name)| name)).with_context(|| format!("no English name for area {area}"))
}

//! What we call each area, in English.

use anyhow::{Context, Result};

use crate::known::{MapName, map};

/// Each area by its folder.
const AREAS: &[(&MapName, &str)] = &[
    (map::BOTTOM_OF_THE_WELL, "Bottom of the Well"),
    (map::DEATH_MOUNTAIN_CRATER, "Death Mountain Crater"),
    (map::DEATH_MOUNTAIN_TRAIL, "Death Mountain Trail"),
    (map::DESERT_COLOSSUS, "Desert Colossus"),
    (map::DODONGO_CAVERN, "Dodongo's Cavern"),
    (map::DREAM_WORLD, "Dream World"),
    (map::FIRE_TEMPLE, "Fire Temple"),
    (map::FOREST_TEMPLE, "Forest Temple"),
    (map::GERUDO_FORTRESS, "Gerudo's Fortress"),
    (map::GERUDO_TRAINING_GROUND, "Gerudo Training Ground"),
    (map::GERUDO_VALLEY, "Gerudo Valley"),
    (map::GORON_CITY, "Goron City"),
    (map::GRAVEYARD, "Graveyard"),
    (map::HOUNTED_WASTELAND, "Haunted Wasteland"),
    (map::GANON_CASTLE, "Outside Ganon's Castle"),
    (map::HYRULE_CASTLE, "Hyrule Castle"),
    (map::HYRULE_FIELD, "Hyrule Field"),
    (map::ICE_CAVERN, "Ice Cavern"),
    (map::INSIDE_GANON_CASTLE, "Ganon's Castle"),
    (map::INSIDE_JABU_JABU_BELLY, "Jabu-Jabu's Belly"),
    (map::INSIDE_THE_DEKU_TREE, "Deku Tree"),
    (map::KAKARIKO_VILLAGE, "Kakariko Village"),
    (map::KOKIRI_FOREST, "Kokiri Forest"),
    (map::LOST_WOOD, "Lost Woods"),
    (map::MARKET, "Market"),
    (map::SACRED_FOREST_MEADOW, "Sacred Forest Meadow"),
    (map::SHADOW_TEMPLE, "Shadow Temple"),
    (map::SPIRIT_TEMPLE, "Spirit Temple"),
    (map::WATER_TEMPLE, "Water Temple"),
    (map::ZORA_DOMAIN, "Zora's Domain"),
    (map::ZORA_FOUNTAIN, "Zora's Fountain"),
    (map::ZORA_RIVER, "Zora's River"),
];

/// The name of the area `folder` holds.
pub fn area(folder: &str) -> Result<&'static str> {
    // By text: with no dump a name is a stand-in, which its hash isn't of.
    let named = AREAS.iter().find(|(f, _)| f.get() == folder);
    (named.map(|(_, name)| *name)).with_context(|| format!("no English name for area {folder}"))
}

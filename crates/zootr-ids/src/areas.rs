//! What we call each area, in English.

use anyhow::{Context, Result};

use crate::known::{Name, flag, flow, map};

/// Each area by its folder.
const AREAS: &[(&Name, &str)] = &[
    (flow::BOTTOM_OF_THE_WELL, "Bottom of the Well"),
    (flag::DEATH_MOUNTAIN_CRATER, "Death Mountain Crater"),
    (flag::DEATH_MOUNTAIN_TRAIL, "Death Mountain Trail"),
    (flag::DESERT_COLOSSUS, "Desert Colossus"),
    (flag::DODONGO_CAVERN, "Dodongo's Cavern"),
    (map::DREAM_WORLD, "Dream World"),
    (map::FIRE_TEMPLE, "Fire Temple"),
    (map::FOREST_TEMPLE, "Forest Temple"),
    (flag::GERUDO_FORTRESS, "Gerudo's Fortress"),
    (map::GERUDO_TRAINING_GROUND, "Gerudo Training Ground"),
    (flow::GERUDO_VALLEY, "Gerudo Valley"),
    (flag::GORON_CITY, "Goron City"),
    (flag::GRAVEYARD, "Graveyard"),
    (flag::HOUNTED_WASTELAND, "Haunted Wasteland"),
    (map::GANON_CASTLE, "Outside Ganon's Castle"),
    (flag::HYRULE_CASTLE, "Hyrule Castle"),
    (flag::HYRULE_FIELD, "Hyrule Field"),
    (map::ICE_CAVERN, "Ice Cavern"),
    (map::INSIDE_GANON_CASTLE, "Ganon's Castle"),
    (map::INSIDE_JABU_JABU_BELLY, "Jabu-Jabu's Belly"),
    (map::INSIDE_THE_DEKU_TREE, "Deku Tree"),
    (flag::KAKARIKO_VILLAGE, "Kakariko Village"),
    (flag::KOKIRI_FOREST, "Kokiri Forest"),
    (flag::LOST_WOOD, "Lost Woods"),
    (flag::MARKET, "Market"),
    (flow::SACRED_FOREST_MEADOW, "Sacred Forest Meadow"),
    (map::SHADOW_TEMPLE, "Shadow Temple"),
    (map::SPIRIT_TEMPLE, "Spirit Temple"),
    (map::WATER_TEMPLE, "Water Temple"),
    (flag::ZORA_DOMAIN, "Zora's Domain"),
    (flag::ZORA_FOUNTAIN, "Zora's Fountain"),
    (flag::ZORA_RIVER, "Zora's River"),
];

/// The name of the area `folder` holds.
pub fn area(folder: &str) -> Result<&'static str> {
    // By text: with no dump a name is a stand-in, which its hash isn't of.
    let named = AREAS.iter().find(|(f, _)| f.get() == folder);
    (named.map(|(_, name)| *name)).with_context(|| format!("no English name for area {folder}"))
}

//! The place words a rule file writes, and the map node each one names.

use anyhow::{Result, bail};

use crate::known::map;
use crate::typed::words;

words! {
    /// A place node. A word with no era is a dungeon or a boss room.
    Place: MapName {
        BarinadeRoom = "barinade-room": map::BARINADE_STAGE;
        BongoBongoRoom = "bongo-bongo-room": map::BONGO_BONGO_STAGE;
        BossRushRestRoom = "boss-rush-rest-room": map::BOSS_RUSH_INTERVAL_ROOM;
        BottomOfTheWell = "bottom-of-the-well": map::BOTTOM_OF_THE_WELL;
        DeathMountainCraterAdult = "death-mountain-crater-adult": map::DEATH_MOUNTAIN_CRATER_ADULT;
        DeathMountainCraterChild = "death-mountain-crater-child": map::DEATH_MOUNTAIN_CRATER_CHILD;
        DeathMountainTrailAdult = "death-mountain-trail-adult": map::DEATH_MOUNTAIN_TRAIL_ADULT;
        DeathMountainTrailChild = "death-mountain-trail-child": map::DEATH_MOUNTAIN_TRAIL_CHILD;
        DekuTree = "deku-tree": map::INSIDE_THE_DEKU_TREE;
        DesertColossusAdult = "desert-colossus-adult": map::DESERT_COLOSSUS_ADULT;
        DesertColossusChild = "desert-colossus-child": map::DESERT_COLOSSUS_CHILD;
        DodongosCavern = "dodongos-cavern": map::DODONGO_CAVERN;
        FireTemple = "fire-temple": map::FIRE_TEMPLE;
        ForestTemple = "forest-temple": map::FOREST_TEMPLE;
        GanondorfRoom = "ganondorf-room": map::GANONDORF_STAGE;
        GanonsCastle = "ganons-castle": map::GANON_CASTLE;
        GerudoFortressAdult = "gerudo-fortress-adult": map::GERUDO_FORTRESS_ADULT;
        GerudoTrainingGround = "gerudo-training-ground": map::GERUDO_TRAINING_GROUND;
        GerudoValleyAdult = "gerudo-valley-adult": map::GERUDO_VALLEY_ADULT;
        GerudoValleyChild = "gerudo-valley-child": map::GERUDO_VALLEY_CHILD;
        GohmaRoom = "gohma-room": map::GOHMA_STAGE;
        GoronCityAdult = "goron-city-adult": map::GORON_CITY_ADULT;
        GoronCityChild = "goron-city-child": map::GORON_CITY_CHILD;
        GraveyardAdult = "graveyard-adult": map::GRAVEYARD_ADULT;
        GraveyardChild = "graveyard-child": map::GRAVEYARD_CHILD;
        HauntedWastelandAdult = "haunted-wasteland-adult": map::HOUNTED_WASTELAND_ADULT;
        HauntedWastelandChild = "haunted-wasteland-child": map::HOUNTED_WASTELAND_CHILD;
        HyruleCastle = "hyrule-castle": map::HYRULE_CASTLE;
        HyruleFieldAdult = "hyrule-field-adult": map::HYRULE_FIELD_ADULT;
        HyruleFieldChild = "hyrule-field-child": map::HYRULE_FIELD_CHILD;
        IceCavern = "ice-cavern": map::ICE_CAVERN;
        InsideGanonsCastle = "inside-ganons-castle": map::INSIDE_GANON_CASTLE;
        JabuJabu = "jabu-jabu": map::INSIDE_JABU_JABU_BELLY;
        KakarikoVillageAdult = "kakariko-village-adult": map::KAKARIKO_VILLAGE_ADULT;
        KakarikoVillageAdultAlternative = "kakariko-village-adult-alternative": map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE;
        KakarikoVillageChild = "kakariko-village-child": map::KAKARIKO_VILLAGE_CHILD;
        KingDodongoRoom = "king-dodongo-room": map::DODONGO_STAGE;
        KokiriForestAdult = "kokiri-forest-adult": map::KOKIRI_FOREST_ADULT;
        KokiriForestChild = "kokiri-forest-child": map::KOKIRI_FOREST_CHILD;
        LostWoodsAdult = "lost-woods-adult": map::LOST_WOOD_ADULT;
        LostWoodsChild = "lost-woods-child": map::LOST_WOOD_CHILD;
        MarketAdult = "market-adult": map::MARKET_ADULT;
        MarketChild = "market-child": map::MARKET_CHILD;
        MorphaRoom = "morpha-room": map::MORPHA_STAGE;
        PhantomGanonRoom = "phantom-ganon-room": map::PHANTOM_GANON_STAGE;
        SacredForestMeadowAdult = "sacred-forest-meadow-adult": map::SACRED_FOREST_MEADOW_ADULT;
        SacredForestMeadowChild = "sacred-forest-meadow-child": map::SACRED_FOREST_MEADOW_CHILD;
        ShadowTemple = "shadow-temple": map::SHADOW_TEMPLE;
        SpiritTemple = "spirit-temple": map::SPIRIT_TEMPLE;
        TwinrovaRoom = "twinrova-room": map::TWINROVA_STAGE;
        VolvagiaRoom = "volvagia-room": map::VOLVAGIA_STAGE;
        WaterTemple = "water-temple": map::WATER_TEMPLE;
        ZoraDomainAdult = "zora-domain-adult": map::ZORA_DOMAIN_ADULT;
        ZoraDomainAdultAlternative = "zora-domain-adult-alternative": map::ZORA_DOMAIN_ADULT_ALTERNATIVE;
        ZoraDomainChild = "zora-domain-child": map::ZORA_DOMAIN_CHILD;
        ZoraFountainAdult = "zora-fountain-adult": map::ZORA_FOUNTAIN_ADULT;
        ZoraFountainChild = "zora-fountain-child": map::ZORA_FOUNTAIN_CHILD;
        ZoraRiverAdult = "zora-river-adult": map::ZORA_RIVER_ADULT;
        ZoraRiverChild = "zora-river-child": map::ZORA_RIVER_CHILD;
    }
}

/// The game's name for a place word a file spells, as the world graph
/// names its node. Code writes `Place::MarketChild.name()`.
pub fn node(word: &str) -> Result<String> {
    match Place::from_word(word) {
        Some(place) => Ok(place.name().get().to_owned()),
        None => bail!("unknown place `{word}`"),
    }
}

/// The place word for `node`, or `node` itself when it has none.
pub fn place_word(node: &str) -> &str {
    match Place::from_name(node) {
        Some(place) => place.word(),
        None => node,
    }
}

/// A place as rule files spell it: its map's place word, a room or
/// region's `#part` kept (`sacred-forest-meadow-child#02f`).
pub fn place_path(node: &str) -> String {
    let (map, part) = node
        .split_once('#')
        .map_or((node, None), |(m, p)| (m, Some(p)));
    let map = place_word(map);
    part.map_or(map.to_owned(), |p| format!("{map}#{p}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game;

    #[test]
    fn a_place_word_and_its_node_round_trip() {
        let Some(_) = game::dev_dump() else {
            return;
        };
        for &place in Place::ALL {
            assert_eq!(Place::from_name(&node(place.word()).unwrap()), Some(place));
        }
    }

    #[test]
    fn an_unknown_place_word_fails() {
        assert!(node("no-such-place").is_err());
    }
}

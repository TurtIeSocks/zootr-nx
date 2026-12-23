//! What the dev panel calls each arrival point: the neighbour it stands
//! beside, under its area, with every dungeon's in one group.

use std::collections::BTreeSet;

use serde::Serialize;

use super::Place;
use crate::known::{Name, field, flag, flow, map};
use crate::placed::{ADULT, CHILD};
use zootr::ap::names;
use zootr::map::art;
use zootr::tools::words;

/// An arrival point, as the dev panel lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Arrival {
    /// `MAP/SPOT`, which a teleport takes.
    pub place: String,
    /// Its area's name. `None` in a dungeon, whose arrivals share one group
    /// and are named for it.
    pub area: Option<String>,
    pub name: String,
}

/// The dungeons, about in the order they're played, the last fight's arena
/// after them.
const DUNGEONS: [&Name; 13] = [
    map::INSIDE_THE_DEKU_TREE,
    flag::DODONGO_CAVERN,
    map::INSIDE_JABU_JABU_BELLY,
    map::FOREST_TEMPLE,
    map::FIRE_TEMPLE,
    map::WATER_TEMPLE,
    map::SHADOW_TEMPLE,
    map::SPIRIT_TEMPLE,
    flow::BOTTOM_OF_THE_WELL,
    map::ICE_CAVERN,
    map::GERUDO_TRAINING_GROUND,
    map::INSIDE_GANON_CASTLE,
    ARENA,
];

/// The last fight's arena, which holds no check and so has no area name.
const ARENA: &Name = map::FINAL_BATTLE_FIELD;

/// Which way into a dungeon an arrival is, where it isn't the front.
const WAYS: [(&Name, &str); 3] = [
    (field::SPIRIT_TEMPLE_FROM_LEFT_HAND, "Left Hand"),
    (field::SPIRIT_TEMPLE_FROM_RIGHT_HAND, "Right Hand"),
    (field::ICE_CAVERN_FROM_ZORA_FOUNTAIN_BACKDOOR, "Back Door"),
];

/// What an arrival outside the dungeons is called.
enum Label {
    /// The side of a neighbour, by its map.
    Side(&'static Name),
    /// Its own words, where a neighbour's name doesn't tell it apart.
    Called(&'static str),
}
use Label::{Called, Side};

/// Every arrival outside the dungeons.
const SIDES: &[(&Name, Label)] = &[
    // Death Mountain Crater
    (field::CRATER_GORON_CITY_SIDE, Side(flag::GORON_CITY)),
    (
        field::CRATER_MOUNTAIN_TRAIL_SIDE,
        Side(flag::DEATH_MOUNTAIN_TRAIL),
    ),
    (field::OUTSIDE_OF_FIRE_TEMPLE, Side(map::FIRE_TEMPLE)),
    // Death Mountain Trail
    (
        field::MOUNTAIN_TRAIL_CRATER_SIDE,
        Side(flag::DEATH_MOUNTAIN_CRATER),
    ),
    (
        field::MOUNTAIN_TRAIL_DODONGO_CAVERN_SIDE,
        Side(flag::DODONGO_CAVERN),
    ),
    (
        field::MOUNTAIN_TRAIL_GORON_CITY_SIDE,
        Side(flag::GORON_CITY),
    ),
    (
        field::MOUNTAIN_TRAIL_KAKARIKO_SIDE,
        Side(flag::KAKARIKO_VILLAGE),
    ),
    // Desert Colossus
    (
        field::DESERT_COLOSSUS_FROM_HOUNTED_WASTELAND,
        Side(flag::HOUNTED_WASTELAND),
    ),
    (
        field::DESERT_COLOSSUS_FROM_SPIRIT_TEMPLE_ENTRANCE,
        Side(map::SPIRIT_TEMPLE),
    ),
    (
        field::DESERT_COLOSSUS_FROM_SPIRIT_TEMPLE_LEFT_HAND,
        Called("Spirit Temple (Left Hand)"),
    ),
    (
        field::DESERT_COLOSSUS_FROM_SPIRIT_TEMPLE_RIGHT_HAND,
        Called("Spirit Temple (Right Hand)"),
    ),
    // Outside Ganon's Castle
    (field::GANON_CASTLE_ENTRANCE, Side(flag::MARKET)),
    (
        field::GANON_CASTLE_ENTRANCE_FROM_INSIDE,
        Side(map::INSIDE_GANON_CASTLE),
    ),
    // Gerudo's Fortress
    (
        field::GERUDO_FORTRESS_FROM_GERUDO_TRAINING_GROUND,
        Side(map::GERUDO_TRAINING_GROUND),
    ),
    (
        field::GERUDO_FORTRESS_FROM_GERUDO_VALLEY,
        Side(flow::GERUDO_VALLEY),
    ),
    (
        field::GERUDO_FORTRESS_FROM_HOUNTED_WASTELAND,
        Side(flag::HOUNTED_WASTELAND),
    ),
    // Gerudo Valley
    (field::GERUDO_VALLEY_ENTRANCE, Side(flag::HYRULE_FIELD)),
    (
        field::GERUDO_VALLEY_FROM_GERUDO_FORTRESS,
        Side(flag::GERUDO_FORTRESS),
    ),
    (
        field::GERUDO_VALLEY_FROM_LAKE_HYLIA,
        Called("Lake Hylia Side"),
    ),
    // Goron City
    (
        field::GORON_CITY_CRATER_SIDE,
        Side(flag::DEATH_MOUNTAIN_CRATER),
    ),
    (
        field::GORON_CITY_LOST_WOOD_SIDE_BEFORE,
        Side(flag::LOST_WOOD),
    ),
    (
        field::GORON_CITY_MOUNTAIN_TRAIL_SIDE,
        Side(flag::DEATH_MOUNTAIN_TRAIL),
    ),
    // Graveyard
    (
        field::GRAVE_YARD_KAKARIKO_SIDE,
        Side(flag::KAKARIKO_VILLAGE),
    ),
    (
        field::GRAVE_YARD_KAKARIKO_WINDMILL_SIDE,
        Called("Windmill Side"),
    ),
    (
        field::GRAVE_YARD_SHADOW_TEMPLE_SIDE,
        Side(map::SHADOW_TEMPLE),
    ),
    // Haunted Wasteland
    (
        field::HOUNTED_WASTELAND_FROM_DESERT_COLOSSUS,
        Side(flag::DESERT_COLOSSUS),
    ),
    (
        field::HOUNTED_WASTELAND_FROM_GERUDO_FORTRESS,
        Side(flag::GERUDO_FORTRESS),
    ),
    // Hyrule Castle
    (field::HYRULE_CASTLE_ENTRANCE, Side(flag::MARKET)),
    // Hyrule Field, whose map holds Lake Hylia and the castle's road too
    (
        field::HYRULE_FIELD_FRONT_OF_GERUDO_VALLEY,
        Side(flow::GERUDO_VALLEY),
    ),
    (
        field::HYRULE_FIELD_FRONT_OF_KAKARIKO_VILLAGE,
        Side(flag::KAKARIKO_VILLAGE),
    ),
    (
        field::HYRULE_FIELD_FRONT_OF_LOST_WOOD_BRIDGE,
        Side(flag::KOKIRI_FOREST),
    ),
    (field::HYRULE_FIELD_FRONT_OF_MARKET, Side(flag::MARKET)),
    (
        field::HYRULE_FIELD_FRONT_OF_ZORA_RIVER,
        Side(flag::ZORA_RIVER),
    ),
    (
        field::HYRULE_FIELD_FRONT_OF_ZORA_RIVER_UNDER_WATER,
        Called("Zora's River Side (Underwater)"),
    ),
    (
        field::LAKE_HYLIA_FROM_GERUDO_VALLEY,
        Called("Lake Hylia (Gerudo Valley Side)"),
    ),
    (
        field::OUTSIDE_OF_WATER_TEMPLE,
        Called("Lake Hylia (Water Temple Side)"),
    ),
    (
        field::ZORA_LAKE_HYLIA_FROM_ZORA_DOMAIN,
        Called("Lake Hylia (Zora's Domain Side)"),
    ),
    // Kakariko Village
    (field::KAKARIKO_VILLAGE_ENTRANCE, Side(flag::HYRULE_FIELD)),
    (field::KAKARIKO_GRAVE_YARD_SIDE, Side(flag::GRAVEYARD)),
    (
        field::KAKARIKO_WINDMILL_GRAVE_YARD_SIDE,
        Called("Windmill (Graveyard Side)"),
    ),
    (
        field::KAKARIKO_MOUNTAIN_TRAIL_SIDE,
        Side(flag::DEATH_MOUNTAIN_TRAIL),
    ),
    (field::KAKARIKO_WELL_SIDE, Called("Well Side")),
    // Kokiri Forest
    (field::FRONT_DEKU_TREE, Side(map::INSIDE_THE_DEKU_TREE)),
    (
        field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD,
        Side(flag::LOST_WOOD),
    ),
    (
        field::LOST_WOOD_BRIDGE_FRONT_OF_HYRULE_FIELD,
        Side(flag::HYRULE_FIELD),
    ),
    // Lost Woods
    (field::LOST_WOOD_ENTRANCE, Side(flag::KOKIRI_FOREST)),
    (
        field::LOST_WOOD_FRONT_OF_SACRED_FOREST_MEADOW,
        Side(flow::SACRED_FOREST_MEADOW),
    ),
    (
        field::LOST_WOOD_GORON_CITY_SIDE_BEFORE,
        Side(flag::GORON_CITY),
    ),
    (field::LOST_WOOD_ZORA_RIVER_SIDE, Side(flag::ZORA_RIVER)),
    // Market
    (field::MARKET_ENTRANCE, Side(flag::HYRULE_FIELD)),
    (
        field::MARKET_ENTRANCE_FROM_CASTLE,
        Side(map::INSIDE_GANON_CASTLE),
    ),
    (
        field::MARKET_FRONT_OF_HYRULE_CASTLE,
        Side(flag::HYRULE_CASTLE),
    ),
    // Sacred Forest Meadow
    (field::OUTSIDE_OF_FOREST_TEMPLE, Side(map::FOREST_TEMPLE)),
    (
        field::SACRED_FOREST_MEADOW_FRONT_OF_LOST_WOOD,
        Side(flag::LOST_WOOD),
    ),
    // Zora's Domain
    (
        field::ZORA_DOMAIN_FROM_LAKE_HYLIA,
        Called("Lake Hylia Side"),
    ),
    (
        field::ZORA_DOMAIN_FROM_ZORA_FOUNTAIN,
        Side(flag::ZORA_FOUNTAIN),
    ),
    (field::ZORA_DOMAIN_FROM_ZORA_RIVER, Side(flag::ZORA_RIVER)),
    // Zora's Fountain
    (field::ZORA_FOUNTAIN_FROM_ICE_CAVERN, Side(map::ICE_CAVERN)),
    (
        field::ZORA_FOUNTAIN_FROM_ICE_CAVERN_BACKDOOR,
        Called("Ice Cavern (Back Door)"),
    ),
    (
        field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY,
        Side(map::INSIDE_JABU_JABU_BELLY),
    ),
    (
        field::ZORA_FOUNTAIN_FROM_ZORA_DOMAIN,
        Side(flag::ZORA_DOMAIN),
    ),
    // Zora's River
    (field::ZORA_RIVER_ENTRANCE, Side(flag::HYRULE_FIELD)),
    (
        field::ZORA_RIVER_ENTRANCE_UNDER_WATER,
        Called("Hyrule Field Side (Underwater)"),
    ),
    (field::ZORA_RIVER_FROM_ZORA_DOMAIN, Side(flag::ZORA_DOMAIN)),
    (field::ZORA_RIVER_LOST_WOOD_SIDE, Side(flag::LOST_WOOD)),
];

/// The Market's side of the castle road, which adult Hyrule Field's map
/// holds too: there it needs its area's name.
const CASTLE_ROAD: &Name = field::MARKET_FRONT_OF_HYRULE_CASTLE;

/// `map` without its age or its alternative state.
fn folder(map: &str) -> &str {
    let map = art::drawn(map);
    (map.strip_suffix(CHILD))
        .or_else(|| map.strip_suffix(ADULT))
        .unwrap_or(map)
}

/// The area's name, or its folder's words when we have none.
fn area(folder: &str) -> String {
    names::area(folder).map_or_else(|_| words(folder), str::to_owned)
}

/// What `table` holds for `spot`.
fn find<'a, T>(table: &'a [(&Name, T)], spot: &str) -> Option<&'a T> {
    (table.iter())
        .find(|(n, _)| n.get() == spot)
        .map(|(_, held)| held)
}

/// What an arrival in `folder`, outside the dungeons, is called, if we
/// named it.
fn side(folder: &str, spot: &str) -> Option<String> {
    let name = match find(SIDES, spot)? {
        Side(neighbour) => format!("{} Side", area(neighbour)),
        Called(name) => (*name).into(),
    };
    let away = spot == CASTLE_ROAD.get() && folder == flag::HYRULE_FIELD.get();
    Some(match away {
        true => format!("{} ({name})", area(flag::MARKET)),
        false => name,
    })
}

/// `places` as the panel lists them: the dungeons in [`DUNGEONS`]' order,
/// then each area's by name. One we haven't named keeps the game's own
/// words.
pub fn arrivals(places: &BTreeSet<Place>) -> Vec<Arrival> {
    let mut rows: Vec<(usize, Arrival)> = (places.iter())
        .map(|p| {
            let folder = folder(&p.map);
            let dungeon = DUNGEONS.iter().position(|d| d.get() == folder);
            let (area, name) = match dungeon {
                Some(_) => {
                    let way =
                        find(&WAYS, &p.spot).map_or_else(String::new, |way| format!(" ({way})"));
                    let name = match folder == ARENA.get() {
                        true => "Final Battlefield".into(),
                        false => area(folder),
                    };
                    (None, format!("{name}{way}"))
                }
                None => (
                    Some(area(folder)),
                    side(folder, &p.spot).unwrap_or_else(|| words(&p.spot)),
                ),
            };
            let place = p.to_string();
            (
                dungeon.unwrap_or(DUNGEONS.len()),
                Arrival { place, area, name },
            )
        })
        .collect();
    rows.sort_by(|(i, a), (j, b)| {
        (i, &a.area, &a.name, &a.place).cmp(&(j, &b.area, &b.name, &b.place))
    });
    rows.into_iter().map(|(_, a)| a).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::places;
    use crate::game::dev_dump;
    use crate::placed::era;

    /// The arrivals `pick` keeps, as `area: name`, each once.
    fn shown(all: &[Arrival], pick: impl Fn(&Arrival) -> bool) -> Vec<String> {
        let mut out: Vec<String> = (all.iter().filter(|a| pick(a)))
            .map(|a| match &a.area {
                Some(area) => format!("{area}: {}", a.name),
                None => a.name.clone(),
            })
            .collect();
        out.dedup();
        out
    }

    #[test]
    fn every_arrival_in_the_game_is_named() {
        let Some(romfs) = dev_dump() else { return };
        for p in &places(&romfs).unwrap() {
            let dungeon = DUNGEONS.iter().any(|d| d.get() == folder(&p.map));
            assert!(
                dungeon || side(folder(&p.map), &p.spot).is_some(),
                "{p} has no name"
            );
            assert!(
                folder(&p.map) == ARENA.get() || names::area(folder(&p.map)).is_ok(),
                "{p}'s area has no name"
            );
        }
    }

    #[test]
    fn no_two_arrivals_an_age_sees_share_a_name() {
        let Some(romfs) = dev_dump() else { return };
        let all = arrivals(&places(&romfs).unwrap());
        for child in [true, false] {
            let mut seen = BTreeSet::new();
            for a in &all {
                let map = a.place.split('/').next().unwrap();
                if era(art::drawn(map)).is_none_or(|c| c == child) {
                    assert!(seen.insert((&a.area, &a.name)), "{a:?} is there twice");
                }
            }
        }
    }

    #[test]
    fn the_dungeons_come_first_in_the_order_they_are_played() {
        let Some(romfs) = dev_dump() else { return };
        let all = arrivals(&places(&romfs).unwrap());
        assert_eq!(
            shown(&all, |a| a.area.is_none()),
            [
                "Deku Tree",
                "Dodongo's Cavern",
                "Jabu-Jabu's Belly",
                "Forest Temple",
                "Fire Temple",
                "Water Temple",
                "Shadow Temple",
                "Spirit Temple",
                "Spirit Temple (Left Hand)",
                "Spirit Temple (Right Hand)",
                "Bottom of the Well",
                "Ice Cavern",
                "Ice Cavern (Back Door)",
                "Gerudo Training Ground",
                "Ganon's Castle",
                "Final Battlefield",
            ]
        );
        let first = all.iter().position(|a| a.area.is_some()).unwrap();
        assert!(all[first..].iter().all(|a| a.area.is_some()));
        assert!(all[first..].is_sorted_by_key(|a| &a.area));
    }

    #[test]
    fn an_area_names_the_neighbour_each_arrival_stands_beside() {
        let Some(romfs) = dev_dump() else { return };
        let all = arrivals(&places(&romfs).unwrap());
        assert_eq!(
            shown(&all, |a| a.area.as_deref() == Some("Kakariko Village")),
            [
                "Kakariko Village: Death Mountain Trail Side",
                "Kakariko Village: Graveyard Side",
                "Kakariko Village: Hyrule Field Side",
                "Kakariko Village: Well Side",
                "Kakariko Village: Windmill (Graveyard Side)",
            ]
        );
    }

    #[test]
    fn hyrule_fields_map_says_which_arrivals_are_in_another_area() {
        let Some(romfs) = dev_dump() else { return };
        let all = arrivals(&places(&romfs).unwrap());
        let away =
            |a: &Arrival| a.area.as_deref() == Some("Hyrule Field") && a.name.contains("Side)");
        assert_eq!(
            shown(&all, away),
            [
                "Hyrule Field: Lake Hylia (Gerudo Valley Side)",
                "Hyrule Field: Lake Hylia (Water Temple Side)",
                "Hyrule Field: Lake Hylia (Zora's Domain Side)",
                "Hyrule Field: Market (Hyrule Castle Side)",
            ]
        );
    }

    #[test]
    fn an_arrival_we_have_not_named_keeps_the_games_words() {
        if dev_dump().is_none() {
            return;
        }
        let place = Place::parse("FakeHill_Child/FakeHill_FrontOfMarket").unwrap();
        assert_eq!(
            arrivals(&BTreeSet::from([place.clone()])),
            [Arrival {
                place: place.to_string(),
                area: Some("Fake Hill".into()),
                name: "Fake Hill Front Of Market".into(),
            }]
        );
    }
}

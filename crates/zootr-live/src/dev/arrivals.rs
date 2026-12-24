//! What the dev panel calls each arrival point: the neighbour it stands
//! beside, under its area, with every dungeon's in one group.

use std::collections::BTreeSet;

use serde::Serialize;

use super::Place;
use zootr_game::known::{MapName, Name, field, map};
use zootr_game::placed::{ADULT, CHILD};
use zootr_ids::dungeon::Dungeon;
use zootr_logic::tools::words;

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

/// The last fight's arena, which holds no check and so has no area name.
const ARENA: &MapName = map::FINAL_BATTLE_FIELD;

/// Where the panel lists the dungeon at `folder`: by the dungeons' order,
/// the last fight's arena after them. `None` for an area.
fn dungeon_row(folder: &str) -> Option<usize> {
    let arena = (folder == ARENA.get()).then_some(Dungeon::ALL.len());
    Dungeon::from_name(folder).map(|d| d as usize).or(arena)
}

/// The ways into a dungeon that aren't its front.
const LEFT_HAND: &str = "Left Hand";
const RIGHT_HAND: &str = "Right Hand";
const BACK_DOOR: &str = "Back Door";

/// Which way into a dungeon an arrival is, where it isn't the front.
const WAYS: [(&Name, &str); 3] = [
    (field::SPIRIT_TEMPLE_FROM_LEFT_HAND, LEFT_HAND),
    (field::SPIRIT_TEMPLE_FROM_RIGHT_HAND, RIGHT_HAND),
    (field::ICE_CAVERN_FROM_ZORA_FOUNTAIN_BACKDOOR, BACK_DOOR),
];

/// What an arrival outside the dungeons is called.
enum Label {
    /// The side of a neighbour, by its map.
    Side(&'static MapName),
    /// The dungeon it comes out of, and which way into it.
    Way(&'static MapName, &'static str),
    /// Its own words, where a neighbour's name doesn't tell it apart.
    Called(&'static str),
}
use Label::{Called, Side, Way};

/// Every arrival outside the dungeons.
const SIDES: &[(&Name, Label)] = &[
    // Death Mountain Crater
    (field::CRATER_GORON_CITY_SIDE, Side(map::GORON_CITY)),
    (
        field::CRATER_MOUNTAIN_TRAIL_SIDE,
        Side(map::DEATH_MOUNTAIN_TRAIL),
    ),
    (field::OUTSIDE_OF_FIRE_TEMPLE, Side(map::FIRE_TEMPLE)),
    // Death Mountain Trail
    (
        field::MOUNTAIN_TRAIL_CRATER_SIDE,
        Side(map::DEATH_MOUNTAIN_CRATER),
    ),
    (
        field::MOUNTAIN_TRAIL_DODONGO_CAVERN_SIDE,
        Side(map::DODONGO_CAVERN),
    ),
    (field::MOUNTAIN_TRAIL_GORON_CITY_SIDE, Side(map::GORON_CITY)),
    (
        field::MOUNTAIN_TRAIL_KAKARIKO_SIDE,
        Side(map::KAKARIKO_VILLAGE),
    ),
    // Desert Colossus
    (
        field::DESERT_COLOSSUS_FROM_HOUNTED_WASTELAND,
        Side(map::HOUNTED_WASTELAND),
    ),
    (
        field::DESERT_COLOSSUS_FROM_SPIRIT_TEMPLE_ENTRANCE,
        Side(map::SPIRIT_TEMPLE),
    ),
    (
        field::DESERT_COLOSSUS_FROM_SPIRIT_TEMPLE_LEFT_HAND,
        Way(map::SPIRIT_TEMPLE, LEFT_HAND),
    ),
    (
        field::DESERT_COLOSSUS_FROM_SPIRIT_TEMPLE_RIGHT_HAND,
        Way(map::SPIRIT_TEMPLE, RIGHT_HAND),
    ),
    // Outside Ganon's Castle
    (field::GANON_CASTLE_ENTRANCE, Side(map::MARKET)),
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
        Side(map::GERUDO_VALLEY),
    ),
    (
        field::GERUDO_FORTRESS_FROM_HOUNTED_WASTELAND,
        Side(map::HOUNTED_WASTELAND),
    ),
    // Gerudo Valley
    (field::GERUDO_VALLEY_ENTRANCE, Side(map::HYRULE_FIELD)),
    (
        field::GERUDO_VALLEY_FROM_GERUDO_FORTRESS,
        Side(map::GERUDO_FORTRESS),
    ),
    (
        field::GERUDO_VALLEY_FROM_LAKE_HYLIA,
        Called("Lake Hylia Side"),
    ),
    // Goron City
    (
        field::GORON_CITY_CRATER_SIDE,
        Side(map::DEATH_MOUNTAIN_CRATER),
    ),
    (
        field::GORON_CITY_LOST_WOOD_SIDE_BEFORE,
        Side(map::LOST_WOOD),
    ),
    (
        field::GORON_CITY_MOUNTAIN_TRAIL_SIDE,
        Side(map::DEATH_MOUNTAIN_TRAIL),
    ),
    // Graveyard
    (field::GRAVE_YARD_KAKARIKO_SIDE, Side(map::KAKARIKO_VILLAGE)),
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
        Side(map::DESERT_COLOSSUS),
    ),
    (
        field::HOUNTED_WASTELAND_FROM_GERUDO_FORTRESS,
        Side(map::GERUDO_FORTRESS),
    ),
    // Hyrule Castle
    (field::HYRULE_CASTLE_ENTRANCE, Side(map::MARKET)),
    // Hyrule Field, whose map holds Lake Hylia and the castle's road too
    (
        field::HYRULE_FIELD_FRONT_OF_GERUDO_VALLEY,
        Side(map::GERUDO_VALLEY),
    ),
    (
        field::HYRULE_FIELD_FRONT_OF_KAKARIKO_VILLAGE,
        Side(map::KAKARIKO_VILLAGE),
    ),
    (
        field::HYRULE_FIELD_FRONT_OF_LOST_WOOD_BRIDGE,
        Side(map::KOKIRI_FOREST),
    ),
    (field::HYRULE_FIELD_FRONT_OF_MARKET, Side(map::MARKET)),
    (
        field::HYRULE_FIELD_FRONT_OF_ZORA_RIVER,
        Side(map::ZORA_RIVER),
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
    (field::KAKARIKO_VILLAGE_ENTRANCE, Side(map::HYRULE_FIELD)),
    (field::KAKARIKO_GRAVE_YARD_SIDE, Side(map::GRAVEYARD)),
    (
        field::KAKARIKO_WINDMILL_GRAVE_YARD_SIDE,
        Called("Windmill (Graveyard Side)"),
    ),
    (
        field::KAKARIKO_MOUNTAIN_TRAIL_SIDE,
        Side(map::DEATH_MOUNTAIN_TRAIL),
    ),
    (field::KAKARIKO_WELL_SIDE, Called("Well Side")),
    // Kokiri Forest
    (field::FRONT_DEKU_TREE, Side(map::INSIDE_THE_DEKU_TREE)),
    (
        field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD,
        Side(map::LOST_WOOD),
    ),
    (
        field::LOST_WOOD_BRIDGE_FRONT_OF_HYRULE_FIELD,
        Side(map::HYRULE_FIELD),
    ),
    // Lost Woods
    (field::LOST_WOOD_ENTRANCE, Side(map::KOKIRI_FOREST)),
    (
        field::LOST_WOOD_FRONT_OF_SACRED_FOREST_MEADOW,
        Side(map::SACRED_FOREST_MEADOW),
    ),
    (
        field::LOST_WOOD_GORON_CITY_SIDE_BEFORE,
        Side(map::GORON_CITY),
    ),
    (field::LOST_WOOD_ZORA_RIVER_SIDE, Side(map::ZORA_RIVER)),
    // Market
    (field::MARKET_ENTRANCE, Side(map::HYRULE_FIELD)),
    (
        field::MARKET_ENTRANCE_FROM_CASTLE,
        Side(map::INSIDE_GANON_CASTLE),
    ),
    (
        field::MARKET_FRONT_OF_HYRULE_CASTLE,
        Side(map::HYRULE_CASTLE),
    ),
    // Sacred Forest Meadow
    (field::OUTSIDE_OF_FOREST_TEMPLE, Side(map::FOREST_TEMPLE)),
    (
        field::SACRED_FOREST_MEADOW_FRONT_OF_LOST_WOOD,
        Side(map::LOST_WOOD),
    ),
    // Zora's Domain
    (
        field::ZORA_DOMAIN_FROM_LAKE_HYLIA,
        Called("Lake Hylia Side"),
    ),
    (
        field::ZORA_DOMAIN_FROM_ZORA_FOUNTAIN,
        Side(map::ZORA_FOUNTAIN),
    ),
    (field::ZORA_DOMAIN_FROM_ZORA_RIVER, Side(map::ZORA_RIVER)),
    // Zora's Fountain
    (field::ZORA_FOUNTAIN_FROM_ICE_CAVERN, Side(map::ICE_CAVERN)),
    (
        field::ZORA_FOUNTAIN_FROM_ICE_CAVERN_BACKDOOR,
        Way(map::ICE_CAVERN, BACK_DOOR),
    ),
    (
        field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY,
        Side(map::INSIDE_JABU_JABU_BELLY),
    ),
    (
        field::ZORA_FOUNTAIN_FROM_ZORA_DOMAIN,
        Side(map::ZORA_DOMAIN),
    ),
    // Zora's River
    (field::ZORA_RIVER_ENTRANCE, Side(map::HYRULE_FIELD)),
    (
        field::ZORA_RIVER_ENTRANCE_UNDER_WATER,
        Called("Hyrule Field Side (Underwater)"),
    ),
    (field::ZORA_RIVER_FROM_ZORA_DOMAIN, Side(map::ZORA_DOMAIN)),
    (field::ZORA_RIVER_LOST_WOOD_SIDE, Side(map::LOST_WOOD)),
];

/// The Market's side of the castle road, which adult Hyrule Field's map
/// holds too: there it needs its area's name.
const CASTLE_ROAD: &Name = field::MARKET_FRONT_OF_HYRULE_CASTLE;

/// `map` without its age or its alternative state.
fn folder(map: &str) -> &str {
    let map = zootr_game::world::plain_map(map);
    (map.strip_suffix(CHILD))
        .or_else(|| map.strip_suffix(ADULT))
        .unwrap_or(map)
}

/// The area's name, or its folder's words when we have none.
fn area(folder: &str) -> String {
    zootr_ids::areas::area(folder).map_or_else(|_| words(folder), str::to_owned)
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
        Way(dungeon, way) => format!("{} ({way})", area(dungeon)),
        Called(name) => (*name).into(),
    };
    let away = spot == CASTLE_ROAD.get() && folder == map::HYRULE_FIELD.get();
    Some(match away {
        true => format!("{} ({name})", area(map::MARKET)),
        false => name,
    })
}

/// `places` as the panel lists them: the dungeons in [`dungeon_row`]'s order,
/// then each area's by name. One we haven't named keeps the game's own
/// words.
pub fn arrivals(places: &BTreeSet<Place>) -> Vec<Arrival> {
    let mut rows: Vec<(usize, Arrival)> = (places.iter())
        .map(|p| {
            let folder = folder(&p.map);
            let dungeon = dungeon_row(folder);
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
            (dungeon.unwrap_or(usize::MAX), Arrival { place, area, name })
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
    use zootr_game::game::dev_dump;
    use zootr_game::placed::era;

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
            let dungeon = dungeon_row(folder(&p.map)).is_some();
            assert!(
                dungeon || side(folder(&p.map), &p.spot).is_some(),
                "{p} has no name"
            );
            assert!(
                folder(&p.map) == ARENA.get() || zootr_ids::areas::area(folder(&p.map)).is_ok(),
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
                if era(zootr_game::world::plain_map(map)).is_none_or(|c| c == child) {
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

use oot_api::Check;
use zootr_game::known::{Name, map};
use zootr_game::world::Era;
use zootr_ids::buildings;
use zootr_ids::settings::{NewGame, Setting, Settings};
use zootr_ids::vocab::{Beat, Item};
use zootr_logic::entrances::Entrances;
use zootr_logic::logic::World;
use zootr_logic::rules::{Ctx, Have};

use super::*;

/// The world with rooms `a` and `b` swapped, each its door's id and its
/// way out's, and the overworld's doors `locked`.
fn swapped([a, b]: [[&str; 2]; 2], locked: bool) -> Option<World> {
    if no_names() {
        return None;
    }
    let table = table();
    let led = [(a[0], b[0]), (b[1], a[1]), (b[0], a[0]), (a[1], b[1])];
    let settings = Settings::from([
        (Setting::LockOverworldDoors, locked.into()),
        (Setting::ShuffleInteriorEntrances, true.into()),
    ]);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let checks = dealt(&new_game);
    let doors = Entrances::led(table, &led);
    let ctx = Ctx::new(&new_game, &doors);
    Some(built(&ctx, &checks))
}

/// Whether the child gets a chest of Mido's from map `from` with `items`.
fn gets(world: &World, from: &Name, items: &[&str]) -> bool {
    let place = (from.get().to_owned(), Era::Child);
    let from = world.places.iter().position(|p| *p == place).unwrap();
    let mut have = Have::default();
    items.iter().for_each(|i| have.add(i));
    let seen = world.seen_in(&[from], &|_| true, &have);
    (world.locations.iter())
        .filter(|l| l.hash == Check::KFMidosTopLeftChest.hash())
        .any(|l| seen[l.place] && l.need.met(&have, Era::Child))
}

const MIDOS: [&str; 2] = ["kokiri-forest>midos-house", "midos-house>kokiri-forest"];

/// Mido's house behind Impa's door: his chests ask for her key.
#[test]
fn a_moved_house_asks_the_key_of_the_door_it_stands_behind() {
    let impas = [
        "kakariko-village>impas-house",
        "impas-house>kakariko-village",
    ];
    let Some(world) = swapped([MIDOS, impas], true) else {
        return;
    };
    let mut buildings = buildings::BUILDINGS.iter();
    let key = buildings
        .position(|b| b.item == Item::ImpasHouseKey)
        .unwrap();
    let village = map::KAKARIKO_VILLAGE_CHILD;
    assert!(!gets(&world, map::KOKIRI_FOREST_CHILD, &[]), "his door");
    assert!(!gets(&world, village, &[]), "no key");
    assert!(gets(&world, village, &[buildings::ACTORS[key].get()]));
}

/// The Bombchu Shop's door opens to nobody before King Dodongo falls,
/// so neither does a house behind it.
#[test]
fn a_house_behind_the_bombchu_shops_door_waits_for_king_dodongo() {
    let shop = ["market>bombchu-shop", "bombchu-shop>market"];
    let Some(world) = swapped([MIDOS, shop], false) else {
        return;
    };
    let market = map::MARKET_CHILD;
    assert!(!gets(&world, market, &[]), "before he falls");
    assert!(gets(&world, market, &[&Beat::KingDodongo.id()]));
}

/// The windmill behind Mido's door: once Kakariko burns, his door still
/// lands Link inside the windmill, not out in the village.
#[test]
fn a_moved_house_in_burning_kakariko_is_entered_inside() {
    let windmill = ["kakariko-village>windmill", "windmill>kakariko-village"];
    let Some(world) = swapped([MIDOS, windmill], false) else {
        return;
    };
    let windmill = table().index(windmill[0]).unwrap();
    let burning = map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE.get();
    let lands: Vec<&str> = (world.vias.iter())
        .filter(|v| v.target == windmill)
        .map(|v| world.places[world.edges[v.edge].to].0.as_str())
        .filter(|to| to.starts_with(burning))
        .collect();
    assert!(!lands.is_empty(), "no door leads into it");
    assert!(lands.iter().all(|to| *to != burning), "{lands:?}");
}

use zootr_game::known::map;
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{At, NewGame, Setting};
use zootr_logic::entrances::{Entrances, SpawnPool, Spawns};
use zootr_logic::holders::roster;
use zootr_logic::logic::{Data, World, rooms_past_boss_door, start_of};
use zootr_logic::rules::{Book, Ctx, Have};

use super::*;

/// Whether `place` stands in `map`: the map itself, or one of its rooms.
fn in_map(place: &str, map: &str) -> bool {
    place == map || place.strip_prefix(map).is_some_and(|r| r.starts_with('#'))
}

#[test]
fn every_place_reaches_its_ages_start_with_nothing() {
    if no_names() {
        return;
    }
    let world = world(&[At::On(Setting::ReturnToStart)]);
    let refused = [map::CRUMBLING_GANON_CASTLE, map::FINAL_BATTLE_FIELD];
    for (i, (node, era)) in world.places.iter().enumerate() {
        if refused.iter().any(|m| in_map(node, m)) {
            continue;
        }
        let start = start_of(&Spawns::default(), *era);
        let at = world.places.iter().position(|p| *p == start).unwrap();
        let seen = world.seen_in(&[i], &|_| true, &Have::default());
        assert!(seen[at], "{node} {era} never gets back to {start:?}");
    }
}

#[test]
fn without_the_warp_no_place_goes_back_by_it() {
    if no_names() {
        return;
    }
    assert!(world(&[]).starts.returns.is_empty());
    assert_eq!(
        world(&[At::On(Setting::ReturnToStart)])
            .starts
            .returns
            .len(),
        2
    );
}

/// Every start a spawn can roll lands in a place of its own map, at its
/// age, as logic's start and as the warp's. Each world takes a child
/// start and an adult one.
#[test]
fn every_start_a_spawn_rolls_lands_in_logic() {
    if no_names() {
        return;
    }
    let book = Book::built_in().unwrap();
    let pool = SpawnPool::read(dump(), table(), book).unwrap();
    let of = |era| -> Vec<_> {
        (pool.starts().iter())
            .filter(|(e, _)| *e == era)
            .map(|(_, s)| s.clone())
            .collect()
    };
    let (child, adult) = (of(Era::Child), of(Era::Adult));
    let checks = roster::dealt(dump(), &NewGame::default()).unwrap();
    let mut data = Data::read(dump(), &checks).unwrap();
    for i in 0..child.len().max(adult.len()) {
        let spawns = Spawns {
            child: child[i % child.len()].clone(),
            adult: adult[i % adult.len()].clone(),
        };
        for age in Era::BOTH {
            let new_game = NewGame {
                age,
                ..NewGame::default()
            };
            let mut doors = Entrances::default();
            doors.spawns = spawns.clone();
            let ctx = Ctx::new(&new_game, &doors);
            let start = spawns.of(age);
            let world = World::from_data(&mut data, book, &ctx, &checks)
                .unwrap_or_else(|e| panic!("{age} {}: {e:#}", start.spawn()));
            let (node, era) = &world.places[world.start];
            assert_eq!(*era, age, "{}", start.spawn());
            assert!(
                node.starts_with(&start.map),
                "{} lands in {node}",
                start.spawn()
            );
        }
    }
}

#[test]
fn a_dungeons_places_reach_its_entrance_without_leaving_it() {
    if no_names() {
        return;
    }
    let world = world(&[At::On(Setting::ReturnToStart)]);
    for d in Dungeon::ALL {
        let ours = |p: usize| in_map(&world.places[p].0, d.name());
        // The warp from a boss's room is to the dungeon whose door led
        // there, by its own places.
        let boss = |node: &str| {
            let room = node.split_once('#').map(|(_, part)| part.split('~').next());
            let past = |r: &u8| room == Some(Some(&*r.to_string()));
            rooms_past_boss_door(d.name()).iter().any(past)
        };
        for (i, (node, era)) in world.places.iter().enumerate() {
            if !ours(i) || boss(node) {
                continue;
            }
            let entrance = (world.places.iter())
                .position(|p| p.0 == d.name().get() && p.1 == *era)
                .unwrap();
            let seen = world.seen_in(&[i], &ours, &Have::default());
            assert!(seen[entrance], "{node} {era} never gets back to {d}");
        }
    }
}

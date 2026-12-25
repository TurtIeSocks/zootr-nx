use zootr_game::known::{ItemName, Name, field, item, map};
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{At, NewGame, Setting, StartingAge, favorites};
use zootr_logic::entrances::{Entrances, SpawnPool, Spawns, fixture, leaves};
use zootr_logic::logic::{Reach, World, rooms_past_boss_door, start_of};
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
    let pool = fixture::pool(dump());
    let of = |era| -> Vec<_> {
        (pool.starts().iter())
            .filter(|(e, _)| *e == era)
            .map(|(_, s)| s.clone())
            .collect()
    };
    let (child, adult) = (of(Era::Child), of(Era::Adult));
    let checks = dealt(&NewGame::default());
    let mut data = data(&checks);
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

/// How far Link goes from each of `pool`'s starts on `new_game`.
fn reaches(pool: &SpawnPool, new_game: &NewGame) -> Vec<Option<Reach>> {
    let checks = dealt(new_game);
    let (mut data, book) = (data(&checks), Book::built_in().unwrap());
    let doors = Entrances::default();
    (pool.reaches(&mut data, book, &checks, new_game, &doors)).unwrap()
}

/// The crater's warp pad and the Colossus leave Link one way out each
/// (an ocarina and a warp song) and nothing to find before it: a roll
/// keeps neither until he starts with that way out. The Temple of
/// Time's is kept either way.
#[test]
fn the_crater_and_the_colossus_start_link_only_once_he_can_warp_out() {
    if no_names() {
        return;
    }
    let pool = fixture::pool(dump());
    let settings = favorites::randomizer_and([(Setting::ShuffleSpawns, true.into())].into());
    let kept = |give: &[&ItemName]| {
        let new_game = NewGame {
            give: give.iter().map(|&&n| n).collect(),
            ..NewGame::from_settings(&settings).unwrap()
        };
        let reaches = reaches(pool, &new_game);
        let kept = |era: Era, spot: &Name| {
            let at = pool
                .starts()
                .iter()
                .position(|(e, s)| *e == era && s.spot == spot.get());
            leaves(
                reaches[at.expect("a start there")]
                    .as_ref()
                    .expect("it lands"),
            )
        };
        [
            kept(Era::Child, field::FIRE_BOLERO),
            kept(Era::Adult, field::SPIRIT_REQUIEM),
            kept(Era::Adult, field::LIGHT_PRELUDE),
        ]
    };
    assert_eq!(kept(&[]), [false, false, true]);
    assert_eq!(
        kept(&[item::OCARINA_FAIRY, item::MELODY_LIGHT_PRELUDE]),
        [true, true, true]
    );
}

/// Adult Mido shuts the Sacred Forest Meadow and the woods' far end
/// off from the rest of the forest, and an adult start leaves him
/// there: a roll keeps no start past him until he stands aside, by
/// the Open Forest (Adult) preset or by Saria's Song in Link's start.
#[test]
fn a_start_past_adult_mido_waits_for_him_to_stand_aside() {
    if no_names() {
        return;
    }
    let pool = fixture::pool(dump());
    let past: Vec<usize> = (pool.starts().iter().enumerate())
        .filter(|(_, (era, s))| {
            *era == Era::Adult
                && (s.map == map::SACRED_FOREST_MEADOW_ADULT.get()
                    || s.spot == field::LOST_WOOD_FRONT_OF_SACRED_FOREST_MEADOW.get())
        })
        .map(|(i, _)| i)
        .collect();
    assert_eq!(past.len(), 4, "the meadow's three and the woods' far end");
    let kept = |open: bool, give: &[&ItemName]| {
        let settings = favorites::randomizer_and(
            [
                (Setting::ShuffleSpawns, true.into()),
                (Setting::StartingAge, StartingAge::Adult.into()),
                (Setting::OpenForestAdult, open.into()),
            ]
            .into(),
        );
        let new_game = NewGame {
            give: give.iter().map(|&&n| n).collect(),
            ..NewGame::from_settings(&settings).unwrap()
        };
        let reaches = reaches(pool, &new_game);
        (past.iter())
            .filter(|&&i| reaches[i].as_ref().is_some_and(leaves))
            .count()
    };
    assert_eq!(kept(false, &[]), 0);
    assert_eq!(kept(true, &[]), 4);
    assert_eq!(
        kept(false, &[item::OCARINA_FAIRY, item::MELODY_SARIA_SONG]),
        4
    );
}

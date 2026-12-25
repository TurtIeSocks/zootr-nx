use zootr_game::known::{item, map};
use zootr_game::rng::Rng;
use zootr_game::world::Era;
use zootr_ids::settings::{At, NewGame, Setting, Skip};
use zootr_logic::entrances::{Entrances, Shuffle, Warps, fixture};
use zootr_logic::logic::regions::map_of;
use zootr_logic::logic::{Edge, World};
use zootr_logic::rules::Have;

use super::*;

/// Kaepora Gaebora on the trail's summit flies the child to Impa's roof
/// once Link holds Din's Fire (playtest 2026-12-02, a slot), with his
/// rides skipped or not, and with nothing under Kaepora Always Flies.
#[test]
fn the_summit_owl_flies_a_child_holding_dins_fire_to_kakariko() {
    if no_names() {
        return;
    }
    let trail = map::DEATH_MOUNTAIN_TRAIL_CHILD.get();
    // The village's map, whichever of its parts the owl sets him on.
    let kakariko = |(n, era): &(String, Era)| {
        map_of(n) == map::KAKARIKO_VILLAGE_CHILD.get() && *era == Era::Child
    };
    let mut din = Have::default();
    din.add(item::DIN_FIRE.get());
    // The owl's ride: the trail's one way down to the village whose
    // rule names Din's Fire.
    let ride = |on: &[At]| {
        let world = world(on);
        let names_din = |e: &&Edge| {
            (e.words.as_ref()).is_some_and(|w| w.to_string().contains(item::DIN_FIRE.get()))
        };
        let rides: Vec<&Edge> = (world.edges.iter())
            .filter(|e| e.from.is_some_and(|f| world.places[f].0.starts_with(trail)))
            .filter(|e| kakariko(&world.places[e.to]))
            .filter(names_din)
            .collect();
        let [ride] = rides[..] else {
            panic!("{} rides with {on:?}", rides.len());
        };
        ride.need.clone()
    };
    let nothing = Have::default();
    for on in [&[][..], &[At::On(Setting::Skip(Skip::Owl))]] {
        let need = ride(on);
        assert!(need.met(&din, Era::Child) && !need.met(&nothing, Era::Child));
    }
    assert!(ride(&[At::On(Setting::OwlAlwaysFlies)]).met(&nothing, Era::Child));
}

/// A world on `on` whose warps roll from seed 7, with them.
fn rolled(on: &[Setting]) -> (World, Warps) {
    let pool = fixture::pool(dump());
    let both = Shuffle {
        songs: true,
        owls: true,
        ..Default::default()
    };
    let warps = Warps::roll(&pool, &mut Rng::new(7), &both, None);
    let new_game = NewGame {
        on: on.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    };
    let mut doors = Entrances::default();
    doors.warps = warps.clone();
    let world = world_led(&new_game, &doors);
    (world, warps)
}

/// Rides out of `from`'s map into `to`'s for a child, by a rule that
/// names `word`.
fn rides<'a>(world: &'a World, from: &str, to: &str, word: &str) -> Vec<&'a Edge> {
    let child = |at: usize, map: &str| {
        let (node, era) = &world.places[at];
        map_of(node) == map && *era == Era::Child
    };
    let names = |e: &&Edge| (e.words.as_ref()).is_some_and(|w| w.to_string().contains(word));
    (world.edges.iter())
        .filter(|e| e.from.is_some_and(|f| child(f, from)) && child(e.to, to))
        .filter(names)
        .collect()
}

#[test]
fn each_owl_flies_where_his_landing_rolled() {
    if no_names() {
        return;
    }
    let (shuffled, warps) = rolled(&[Setting::ShuffleOwlDrops]);
    let trail = map::DEATH_MOUNTAIN_TRAIL_CHILD.get();
    let field = map::HYRULE_FIELD_CHILD.get();
    let summit = warps.owl("summit").unwrap();
    let lake = warps.owl("lake").unwrap();
    let din = item::DIN_FIRE.get();
    assert_eq!(
        rides(&shuffled, trail, &summit.map, din).len(),
        1,
        "{summit:?}"
    );
    assert_eq!(
        rides(&shuffled, field, &lake.map, Setting::ShuffleOwlDrops.word()).len(),
        1,
        "{lake:?}"
    );
    // Off, the lake owl's ride needs a setting that isn't on.
    let vanilla = world(&[]);
    let kakariko = map::KAKARIKO_VILLAGE_CHILD.get();
    assert_eq!(rides(&vanilla, trail, kakariko, din).len(), 1);
    let lake_ride = rides(&vanilla, field, field, Setting::ShuffleOwlDrops.word());
    assert!(
        lake_ride
            .iter()
            .all(|e| !e.need.met(&Have::default(), Era::Child))
    );
}

#[test]
fn each_warp_song_lands_where_it_rolled() {
    if no_names() {
        return;
    }
    let (world, warps) = rolled(&[Setting::ShuffleWarpSongs]);
    let lands = |map: &str, era: Era| {
        (world.edges.iter()).any(|e| {
            let (node, at) = &world.places[e.to];
            e.from.is_none() && map_of(node) == map && *at == era
        })
    };
    for landing in warps.songs.values() {
        for era in Era::BOTH {
            let to = landing.of(era);
            assert!(lands(&to.map, era), "{era} to {to:?}");
        }
    }
    // No song lands on the meadow's pad, unless one rolled it.
    let meadow = map::SACRED_FOREST_MEADOW_CHILD.get();
    let rolled_there = warps.songs.values().any(|l| l.child.map == meadow);
    assert!(rolled_there || !lands(meadow, Era::Child));
}

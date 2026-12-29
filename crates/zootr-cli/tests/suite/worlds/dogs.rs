use std::collections::{HashMap, HashSet};

use oot_api::Check;
use zootr_game::known::{ItemName, item};
use zootr_ids::dogs::{Dog, Spots, Stand};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{Dogs, DoorOfTime, NewGame, Setting, Words};
use zootr_logic::dog_spots;

use super::*;

/// Each spot is reached as either Link, so nothing asked of a dog there is
/// ever out of reach.
#[test]
fn link_reaches_every_spot_a_dog_can_be_at() {
    if no_names() {
        return;
    }
    let new_game = NewGame::default();
    let world = world_of(&new_game);
    let play = world.play(&all_of(&new_game, every_check()), &HashMap::new());
    let seen = world.seen(&play.have);
    let reached: HashSet<&str> = (world.places.iter().zip(seen))
        .filter(|(_, seen)| *seen)
        .map(|((node, _), _)| node.as_str())
        .collect();
    let rooms = data(&[]).rooms(Book::built_in().unwrap()).unwrap();
    let nodes = |s: &Stand| dog_spots::nodes(&rooms, s).unwrap();
    let met = |s: &Stand| nodes(s).iter().any(|n| reached.contains(&**n));
    let missed = dog_spots::all()
        .iter()
        .filter(|s| !s.stands.iter().any(met));
    let missed: Vec<_> = missed.map(|s| &s.stands).collect();
    assert!(missed.is_empty(), "{missed:?}");
}

/// The lost dog's owner pays only once Link has been to where Richard is: in
/// the Shadow Temple, not without its song.
#[test]
fn the_lost_dog_waits_on_richards_spot() {
    if no_names() {
        return;
    }
    let paid = |new_game: NewGame, without: Option<&ItemName>| {
        let new_game = NewGame {
            on: Words::of([
                At::On(Setting::NpcGifts),
                At::On(Setting::Songs),
                DoorOfTime::Open.at(),
            ]),
            ..new_game
        };
        let world = world_of(&new_game);
        let checks = dealt(&new_game);
        let mut have = all_of(&new_game, every_check().iter().chain(&checks));
        have.items.retain(|i, _| without.is_none_or(|w| w != i));
        let play = world.play(&have, &HashMap::new());
        play.reached.contains(&Check::MarketLostDog.hash())
    };
    let shadow = (dog_spots::all().iter()).find(|s| s.area == Dungeon::ShadowTemple.label());
    let richard = || NewGame {
        dogs: Dogs::Anywhere,
        kept_dogs: Spots::from([(Dog::Richard, shadow.unwrap().clone())]),
        ..Default::default()
    };
    let song = Some(item::MELODY_SHADOW_NOCTURNE);
    assert!(paid(richard(), None));
    assert!(!paid(richard(), song));
    assert!(paid(NewGame::default(), song));
}

/// A hunt is won with every dog within reach, wherever they are, and not
/// with one Link can't get to, in the Shadow Temple without its song.
#[test]
fn a_dog_hunt_is_won_once_every_dog_can_be_found() {
    if no_names() {
        return;
    }
    let won = |dogs, kept_dogs: Spots, without: Option<&ItemName>| {
        let new_game = NewGame {
            on: Words::of([At::On(Setting::Songs), DoorOfTime::Open.at()]),
            dog_hunt: true,
            dogs,
            kept_dogs,
            ..Default::default()
        };
        let world = world_of(&new_game);
        let mut have = all_of(&new_game, every_check());
        have.items.retain(|i, _| without.is_none_or(|w| w != i));
        world.beaten(&world.play(&have, &HashMap::new()).have)
    };
    for dogs in [Dogs::Vanilla, Dogs::Market, Dogs::Anywhere] {
        assert!(won(dogs, Spots::new(), None), "{dogs:?}");
    }
    let shadow = (dog_spots::all().iter()).find(|s| s.area == Dungeon::ShadowTemple.label());
    let song = Some(item::MELODY_SHADOW_NOCTURNE);
    for dog in [Dog::Mochi, Dog::Richard] {
        let there = || Spots::from([(dog, shadow.unwrap().clone())]);
        assert!(won(Dogs::Anywhere, there(), None), "{dog}");
        assert!(!won(Dogs::Anywhere, there(), song), "{dog}");
    }
    assert!(won(Dogs::Vanilla, Spots::new(), song));
}

/// With their souls shuffled a hunt needs each dog's, wherever they are. With
/// no hunt only Richard's is asked for, by his owner's reward.
#[test]
fn a_dog_waits_for_its_soul() {
    if no_names() {
        return;
    }
    let played = |dog_hunt, dogs, souls: bool, without: Option<Dog>| {
        let on = [
            At::On(Setting::NpcGifts),
            DoorOfTime::Open.at(),
            At::On(Setting::DogSouls),
        ];
        let new_game = NewGame {
            on: Words::of(on.into_iter().take(if souls { 3 } else { 2 })),
            dog_hunt,
            dogs,
            ..Default::default()
        };
        let world = world_of(&new_game);
        let mut have = all_of(&new_game, every_check().iter().chain(&dealt(&new_game)));
        for dog in Dog::ALL.iter().filter(|d| Some(**d) != without) {
            have.add(dog.soul().actor);
        }
        let play = world.play(&have, &HashMap::new());
        let paid = play.reached.contains(&Check::MarketLostDog.hash());
        (world.beaten(&play.have), paid)
    };
    for dogs in [Dogs::Vanilla, Dogs::Market, Dogs::Anywhere] {
        assert_eq!(played(true, dogs, true, None), (true, true), "{dogs:?}");
        for &dog in Dog::ALL {
            let paid = dog != Dog::Richard;
            let (won, was_paid) = played(true, dogs, true, Some(dog));
            assert_eq!((won, was_paid), (false, paid), "{dogs:?} {dog}");
            assert_eq!(played(true, dogs, false, Some(dog)), (true, true));
        }
    }
    assert!(!played(false, Dogs::Vanilla, true, Some(Dog::Richard)).1);
    assert!(played(false, Dogs::Vanilla, true, Some(Dog::Mochi)).1);
}

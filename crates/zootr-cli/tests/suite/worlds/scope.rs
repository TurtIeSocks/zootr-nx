use std::collections::HashMap;

use oot_api::{Area, Check};
use zootr_game::known::{MapName, map};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::NewGame;
use zootr_ids::vocab::Item;
use zootr_logic::entrances::Entrances;
use zootr_logic::logic::scope::{Inside, Scope};
use zootr_logic::logic::{Graph, held};
use zootr_logic::rules::{Have, rooms};

use super::exits::shuffled;
use super::*;

#[test]
fn an_area_samples_its_maps_checks_from_every_way_in() {
    if no_names() {
        return;
    }
    let book = Book::built_in().unwrap();
    let new_game = NewGame::default();
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, every_check());
    let scope = |id| Scope::of(&world, book, &ctx, id);
    let forest = scope(Area::KokiriForest.word()).unwrap();
    // The Kokiri Sword chest, behind the child's crawlspace.
    let sword = Check::KFKokiriSwordChest.hash();
    assert!(forest.checks.contains_key(&sword));
    assert!(
        forest.from.iter().all(|f| !f.is_empty()),
        "both ages walk in"
    );
    let reached = |era: Era| {
        let inside = |i| forest.inside(i, era);
        let from = &forest.from[era as usize];
        let have = held::start(&new_game);
        (world.play_in(from, &inside, &|_| true, &have, &HashMap::new())).reached
    };
    assert!(reached(Era::Child).contains(&sword));
    assert!(
        !reached(Era::Adult).contains(&sword),
        "not through the child's map"
    );
    // The cow grotto's adult grass and child grass: each in one map.
    let trail = scope(Area::DeathMountainTrail.word()).unwrap();
    assert_eq!(
        trail.eras(Check::DMTCowGrottoAdultGrass.hash()),
        [Era::Adult]
    );
    assert_eq!(
        trail.eras(Check::DMTCowGrottoChildGrass.hash()),
        [Era::Child]
    );
    let fortress = scope(Area::GerudoFortress.word()).unwrap();
    assert!(
        fortress.from[Era::Child as usize].is_empty(),
        "the adult's map alone"
    );
    assert!(!fortress.from[Era::Adult as usize].is_empty());
    assert!(
        scope(&rooms::folder(map::INSIDE_THE_DEKU_TREE.get())).is_err(),
        "a dungeon goes by its id"
    );
}

/// The Spirit Temple's hand chests, on the Colossus statue's hands.
const HANDS: [Check; 2] = [
    Check::SpiritTempleSilverGauntletsChest,
    Check::SpiritTempleMirrorShieldChest,
];

/// The part of `map`'s place `n` (`d` for `{map}#01d`), if it's one.
fn part<'n>(n: &'n str, map: &MapName) -> Option<&'n str> {
    let rest = n.strip_prefix(map.get())?.strip_prefix('#')?;
    Some(rest.trim_start_matches(|c: char| c.is_ascii_digit()))
}

/// Whether `n` is a Colossus hand ledge, part `d` or `h` of either map.
fn ledge(n: &str) -> bool {
    [map::DESERT_COLOSSUS_CHILD, map::DESERT_COLOSSUS_ADULT]
        .iter()
        .any(|m| matches!(part(n, m), Some("d" | "h")))
}

/// Every item word three times over and every small key, as `logic
/// sample` holds them.
fn everything(new_game: &NewGame) -> Have {
    let mut have = held::start(new_game);
    held::every_small_key(&mut have);
    for (_, actor) in Item::all_held() {
        (0..3).for_each(|_| have.add(actor.get()));
    }
    have
}

/// The checks `scope` reaches at either era holding everything.
fn reached(world: &Graph, scope: &Scope, have: &Have) -> Vec<u64> {
    let mut got = Vec::new();
    for era in Era::BOTH {
        let (from, inside) = (&scope.from[era as usize], |i| scope.inside(i, era));
        let play = world.play_in(from, &inside, &|_| true, have, &HashMap::new());
        got.extend(play.reached);
    }
    got
}

#[test]
fn an_area_skips_a_dungeon_s_exits() {
    if no_names() {
        return;
    }
    let book = Book::built_in().unwrap();
    let new_game = NewGame::default();
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, every_check());
    let colossus = Scope::of(&world, book, &ctx, Area::DesertColossus.word()).unwrap();
    let from: Vec<&str> = (colossus.from.iter().flatten())
        .map(|&i| world.places[i].0.as_str())
        .collect();
    assert!(!from.is_empty(), "the Colossus has ways in");
    assert!(
        !from.iter().any(|n| ledge(n)),
        "no hand ledge is a way in: {from:?}"
    );
    let got = reached(&world, &colossus, &everything(&new_game));
    assert!(
        HANDS.iter().all(|h| !got.contains(&h.hash())),
        "neither hand chest from the Colossus"
    );
}

#[test]
fn a_dungeon_keeps_the_ledges_only_it_reaches() {
    if no_names() {
        return;
    }
    let book = Book::built_in().unwrap();
    let new_game = NewGame::default();
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, every_check());
    let spirit = Scope::of(&world, book, &ctx, "spirit-temple").unwrap();
    let ledges: Vec<usize> = (0..world.places.len())
        .filter(|&i| ledge(&world.places[i].0))
        .collect();
    assert_eq!(ledges.len(), 4, "both parts in both maps");
    assert!(
        ledges.iter().all(|&i| spirit.kept[i]),
        "the temple keeps them"
    );
    assert!(HANDS.iter().all(|h| spirit.checks.contains_key(&h.hash())));
    let got = reached(&world, &spirit, &everything(&new_game));
    assert!(
        HANDS.iter().all(|h| got.contains(&h.hash())),
        "both hand chests past the temple"
    );
    let colossus = |n: &str| {
        [map::DESERT_COLOSSUS_CHILD, map::DESERT_COLOSSUS_ADULT]
            .iter()
            .any(|m| n.starts_with(m.get()))
    };
    // Below the right hand, a drop from it alone: kept, but empty.
    let other: Vec<&str> = (0..world.places.len())
        .filter(|&i| spirit.kept[i] && !ledges.contains(&i))
        .filter(|&i| colossus(&world.places[i].0))
        .filter(|&i| world.locations.iter().any(|l| l.place == i))
        .map(|i| world.places[i].0.as_str())
        .collect();
    assert!(other.is_empty(), "no other Colossus check: {other:?}");
}

/// One list says which dungeon a check is inside, for every pick that
/// keeps an item in its own: the dungeon of its area, and the Spirit
/// Temple for the two chests on the Colossus's hands. No other check
/// joins a dungeon.
#[test]
fn a_check_is_inside_its_areas_dungeon_and_the_hands_inside_the_spirit_temple() {
    if no_names() {
        return;
    }
    let ctx = Ctx::unrolled(&NewGame::default());
    let world = built(&ctx, every_check());
    let inside = Inside::of(&world, every_check());
    let mut dungeons = std::collections::BTreeSet::new();
    for c in every_check() {
        let hand = HANDS.iter().any(|h| h.hash() == c.hash);
        let by_area = Dungeon::from_name(&c.area);
        assert!(!hand || by_area.is_none(), "a hand is out on the Colossus");
        let want = by_area.or(hand.then_some(Dungeon::SpiritTemple));
        assert_eq!(inside.dungeon(c.hash), want, "{}", Book::named(c.hash));
        dungeons.extend(want);
    }
    assert_eq!(dungeons.len(), Dungeon::ALL.len());
}

#[test]
fn the_colossus_hands_join_as_played() {
    if no_names() {
        return;
    }
    let new_game = NewGame::default();
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, every_check());
    let hand = |key| {
        (0..world.places.len())
            .find(|&i| part(&world.places[i].0, map::DESERT_COLOSSUS_ADULT) == Some(key))
            .unwrap()
    };
    let (gauntlets, mirror) = (hand("d"), hand("h"));
    // Between the two hands alone, never back through the temple.
    let hands = |i| i == gauntlets || i == mirror;
    let reaches = |from, to, have: &Have| world.seen_in(&[from], &hands, have)[to];
    let mut have = held::start(&new_game);
    assert!(reaches(mirror, gauntlets, &have), "off the ledge");
    have.add(Item::Hookshot.held().unwrap().get());
    assert!(!reaches(gauntlets, mirror, &have), "no chest to hook yet");
    have.set("#cfc0e03b");
    assert!(
        reaches(gauntlets, mirror, &have),
        "hooked to the dropped chest"
    );
}

#[test]
fn a_moved_dungeon_exit_is_a_way_in() {
    if no_names() {
        return;
    }
    let book = Book::built_in().unwrap();
    let ctx = Ctx::unrolled(&NewGame::default());
    let table = table();
    let doors = Entrances::swapped(table, Dungeon::SpiritTemple, Dungeon::IceCavern);
    let lands = |doors| {
        let world = shuffled(doors, &[]);
        let fountain = Scope::of(&world, book, &ctx, Area::ZoraFountain.word()).unwrap();
        (fountain.from[Era::Adult as usize].iter())
            .any(|&i| part(&world.places[i].0, map::ZORA_FOUNTAIN_ADULT) == Some("e"))
    };
    assert!(lands(doors), "the Spirit Temple's exit lands in part e");
    assert!(
        !lands(Entrances::default()),
        "the Ice Cavern's exit doesn't count"
    );
}

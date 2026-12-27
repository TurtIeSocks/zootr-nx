use std::collections::HashMap;

use oot_api::{Ability, Area};
use zootr_game::known::{ItemName, item};
use zootr_game::rng::Rng;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{
    self, BossEntrances, BossKeys, DoorOfTime, DungeonKeys, NewGame, Setting, Settings, TrickItem,
};
use zootr_ids::vocab::{Beat, Item};
use zootr_logic::entrances::{Entrances, Role, Shuffle};
use zootr_logic::keys;
use zootr_logic::logic::{World, held, rooms_past_boss_door};
use zootr_logic::rules::Need;

use super::*;

/// Each boss, by his dungeon.
const BOSSES: [(Dungeon, Beat); 8] = [
    (Dungeon::DekuTree, Beat::Gohma),
    (Dungeon::DodongosCavern, Beat::KingDodongo),
    (Dungeon::JabuJabu, Beat::Barinade),
    (Dungeon::ForestTemple, Beat::PhantomGanon),
    (Dungeon::FireTemple, Beat::Volvagia),
    (Dungeon::WaterTemple, Beat::Morpha),
    (Dungeon::ShadowTemple, Beat::BongoBongo),
    (Dungeon::SpiritTemple, Beat::Twinrova),
];

/// A seed with every key its own copy, shuffled.
fn keysanity() -> NewGame {
    NewGame {
        keys: DungeonKeys::Anywhere,
        boss_keys: BossKeys::Anywhere,
        ..Default::default()
    }
}

/// [`keysanity`] with the boss doors shuffled, door `a` leading into
/// `b`'s room and `b`'s into `a`'s. The rest stay home: a rolled one can
/// shut Link out of a room he has to beat as a child.
fn swapped(a: Dungeon, b: Dungeon) -> (NewGame, Entrances) {
    led(&[(a, b), (b, a)])
}

/// [`keysanity`] with each boss door of `moved`, `(door, room)`, leading
/// into that room, and the rest into their own.
fn led(moved: &[(Dungeon, Dungeon)]) -> (NewGame, Entrances) {
    let table = table();
    let new_game = NewGame {
        boss_entrances: BossEntrances::On,
        ..keysanity()
    };
    let id = |d| table.exit(table.boss(Role::Into(d)).unwrap()).id.clone();
    let room = |door| {
        (moved.iter())
            .find(|(d, _)| *d == door)
            .map_or(door, |(_, r)| *r)
    };
    let pins: Vec<String> = (BOSSES.iter())
        .map(|(d, _)| format!("{}={}", id(*d), id(room(*d))))
        .collect();
    let mut rng = Rng::new(1);
    let doors = Entrances::roll(table, Shuffle::of(&new_game), &pins, &mut rng).unwrap();
    (new_game, doors)
}

/// Whether Link beats `d`'s boss with every item but `without`.
fn beats(world: &World, new_game: &NewGame, d: Dungeon, without: &[&str]) -> bool {
    let (_, boss) = (BOSSES.iter()).find(|(of, _)| *of == d).unwrap();
    let mut have = held::start(new_game);
    let items = || Item::all_held().map(|(_, actor)| actor.get());
    let pool: Vec<&str> = (keys::SINGLES.iter().map(|k| k.get()))
        .chain((0..3).flat_map(|_| items()))
        .filter(|i| !without.contains(i))
        .collect();
    pool.into_iter().for_each(|i| have.add(i));
    let play = world.play(&have, &HashMap::new());
    play.have.items.contains_key(&*boss.id())
}

/// `d`'s small key and boss key.
fn keys_of(d: Dungeon) -> [ItemName; 2] {
    [keys::ring(d), keys::boss_copy(d)]
}

#[test]
fn every_boss_waits_behind_his_own_door_s_keys() {
    if no_names() {
        return;
    }
    let new_game = keysanity();
    let world = world_led(&new_game, &Entrances::default());
    for (d, boss) in BOSSES {
        assert!(beats(&world, &new_game, d, &[]), "{boss}");
        if d < Dungeon::ForestTemple {
            continue;
        }
        for key in keys_of(d) {
            // The Hover Boots cross to Volvagia's door with no small key.
            let without = [key.get(), item::HOVER_BOOT.get()];
            assert!(!beats(&world, &new_game, d, &without), "{key}");
        }
    }
}

/// A new file starts at the high water, where the way to Morpha is past
/// none of his temple's locks. A player who lowers the water first is
/// past them all before it's high again, so Morpha asks every small key
/// and what turns the water back: the Lullaby, and a swim to the doors
/// on the way. The Hover Boots cross the lobby, and don't swim.
#[test]
fn morpha_asks_his_keys_the_longshot_and_what_turns_the_water_back() {
    if no_names() {
        return;
    }
    let settings = Settings::from([
        (Setting::Keys, DungeonKeys::Anywhere.into()),
        (Setting::BossKeys, BossKeys::Anywhere.into()),
        (Setting::ShuffleSwim, true.into()),
        // Or the diving game gives Link its scale.
        (Setting::NpcGifts, true.into()),
        // Or Impa teaches him the Lullaby.
        (Setting::Songs, true.into()),
        // Closed, it opens only past child Link's swims.
        (Setting::DoorOfTime, DoorOfTime::Open.into()),
    ]);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let world = world_led(&new_game, &Entrances::default());
    let water = Dungeon::WaterTemple;
    let falls = |without: &[&str]| beats(&world, &new_game, water, without);
    let [small, boss] = keys_of(water);
    let held = |item: Item| item.held().unwrap().get();
    let scales = [Item::BronzeScale, Item::SilverScale].map(held);
    let boots = held(Item::HoverBoots);
    assert!(falls(&[boots]));
    assert!(!falls(&scales));
    let lullaby = held(Item::ZeldasLullaby);
    let (longshot, irons) = (held(Item::Longshot), held(Item::IronBoots));
    for needed in [small.get(), boss.get(), lullaby, longshot, irons] {
        assert!(!falls(&[needed]), "{needed}");
    }
}

/// A boss's room asks the keys of the door that leads there, and none
/// of its own dungeon's.
#[test]
fn a_swapped_room_asks_the_door_that_leads_there() {
    if no_names() {
        return;
    }
    let (new_game, doors) = swapped(Dungeon::ForestTemple, Dungeon::FireTemple);
    let world = world_led(&new_game, &doors);
    for (boss, door) in [
        (Dungeon::FireTemple, Dungeon::ForestTemple),
        (Dungeon::ForestTemple, Dungeon::FireTemple),
    ] {
        assert!(beats(
            &world,
            &new_game,
            boss,
            &keys_of(boss).map(|k| k.get())
        ));
        for key in keys_of(door) {
            let without = [key.get(), item::HOVER_BOOT.get()];
            assert!(!beats(&world, &new_game, boss, &without), "{key}");
        }
    }
    // Volvagia's room is hot, whichever door leads there.
    let tunic = Book::built_in().unwrap();
    let tunic = tunic
        .resolve(Ability::GoronTunic, &Ctx::unrolled(&new_game))
        .unwrap();
    let mut hot = (world.vias.iter()).filter(|v| {
        v.boss_room
            && world.places[world.edges[v.edge].to]
                .0
                .contains(Dungeon::FireTemple.name().get())
    });
    assert!(hot.all(|v| v.parts.as_ref().unwrap().1 == tunic));
}

/// Behind another dungeon's door, Volvagia's room asks the Goron Tunic
/// until the Fire Temple's own toggle spares it: no other place's does.
#[test]
fn volvagias_heat_is_the_fire_temples_behind_any_door() {
    if no_names() {
        return;
    }
    let (new_game, doors) = swapped(Dungeon::ForestTemple, Dungeon::FireTemple);
    let item = TrickItem::from_word(Ability::GoronTunic.word()).unwrap();
    let temple = item.at(Area::FireTemple.into()).unwrap();
    let tunic = (Book::built_in().unwrap())
        .resolve(item.word, &Ctx::unrolled(&new_game))
        .unwrap();
    for on in std::iter::once(None).chain(item.places().map(Some)) {
        let mut new_game = new_game.clone();
        on.into_iter()
            .for_each(|at| new_game.on.insert(at.setting()));
        let world = world_led(&new_game, &doors);
        let asks: Vec<&Need> = (world.vias.iter())
            .filter(|v| v.boss_room)
            .filter(|v| {
                let (to, _) = &world.places[world.edges[v.edge].to];
                to.contains(Dungeon::FireTemple.name().get())
            })
            .map(|v| &v.parts.as_ref().unwrap().1)
            .collect();
        let want = match on == Some(temple) {
            true => &Need::Always,
            false => &tunic,
        };
        assert!(
            !asks.is_empty() && asks.iter().all(|n| *n == want),
            "{on:?}"
        );
    }
}

/// A child's boss is an adult's once an adult's door leads there.
#[test]
fn any_door_s_room_counts_for_both_ages() {
    if no_names() {
        return;
    }
    let (new_game, doors) = swapped(Dungeon::ForestTemple, Dungeon::DekuTree);
    let world = world_led(&new_game, &doors);
    for key in keys_of(Dungeon::ForestTemple) {
        assert!(
            !beats(&world, &new_game, Dungeon::DekuTree, &[&key]),
            "{key}"
        );
    }
}

/// Warp (N64) leads from a boss's room back to the dungeon Link came
/// from, never to the boss's own: the Deku Tree's boss door to King
/// Dodongo doesn't open Dodongo's Cavern, its rock never blown up.
#[test]
fn the_warp_out_of_a_boss_s_room_never_opens_his_dungeon() {
    if no_names() {
        return;
    }
    let (mut new_game, doors) = swapped(Dungeon::DekuTree, Dungeon::DodongosCavern);
    new_game.on.insert(Setting::ReturnToStart);
    let world = world_led(&new_game, &doors);
    let place = |node: &str| {
        let at = |(n, era): &(String, Era)| n == node && *era == Era::Child;
        world.places.iter().position(at).unwrap()
    };
    let boss = Dungeon::DodongosCavern.name().get();
    let boss = place(&format!("{boss}#{}", rooms_past_boss_door(boss)[0]));
    let seen = world.seen_in(&[boss], &|_| true, &Default::default());
    let entered = |d: Dungeon| seen[place(d.name().get())];
    assert!(
        entered(Dungeon::DekuTree),
        "the way back to the Deku Tree's entrance"
    );
    assert!(
        !entered(Dungeon::DodongosCavern),
        "the warp opened the cavern"
    );
}

/// A door that leads to a boss doesn't lead through his dungeon: a child
/// at Phantom Ganon's by another door never crosses the Forest Temple.
#[test]
fn a_boss_s_room_leads_no_child_through_his_dungeon() {
    if no_names() {
        return;
    }
    let moved = [
        (Dungeon::DodongosCavern, Dungeon::ForestTemple),
        (Dungeon::ForestTemple, Dungeon::JabuJabu),
        (Dungeon::JabuJabu, Dungeon::DodongosCavern),
    ];
    // The warp is on there, and the Door of Time open, for adult Link to
    // clear the temple's way first.
    let mut settings = settings::favorites::randomizer();
    settings.set(Setting::ShuffleBossEntrances, BossEntrances::On);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let (_, doors) = led(&moved);
    let world = world_led(&new_game, &doors);
    assert!(beats(&world, &new_game, Dungeon::DodongosCavern, &[]));
    assert!(!beats(&world, &new_game, Dungeon::JabuJabu, &[]));
}

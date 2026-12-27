use std::collections::{BTreeSet, HashMap};

use oot_api::Check;
use zootr_game::known::{self, ItemName, flow, item, map};
use zootr_ids::settings::{
    At, DoorOfTime, DungeonRewards, GerudoFortress, LinksPocket, NewGame, OpenForest, Scrubs,
    Setting, Settings, StartingAge, Words, favorites,
};
use zootr_ids::vocab::{Beat, Item};
use zootr_logic::entrances::{Entrances, Spawns};
use zootr_logic::holders::{carpenters, gifts, scrubs};
use zootr_logic::keys;
use zootr_logic::logic::{Location, held, regions, start_of};
use zootr_logic::rules::{Have, holding};

use super::exits::shuffled;
use super::*;

#[test]
fn scrubs_sell_only_once_stunned() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        scrubs: Scrubs::All,
        ..Default::default()
    };
    let world = world_of(&new_game);
    let need = |hash| {
        let at = world.locations.iter().filter(|l| l.hash == hash);
        at.map(|l| l.need.to_string()).collect::<Vec<_>>()
    };
    let scrubs = scrubs::SCRUBS.map(|s| s.hash());
    for (hash, needs) in scrubs.iter().map(|&h| (h, need(h))) {
        assert!(!needs.is_empty(), "scrub {hash} has no location");
        assert!(
            needs.iter().all(|n| n.contains(item::SWORD_KOKIRI.get())),
            "{hash}: {needs:?}"
        );
    }
    // The Lost Woods rocks seal one grotto, not the scrubs in the open.
    let at = |hash| {
        let at = world.locations.iter().filter(|l| l.hash == hash);
        at.map(|l| &world.places[l.place]).collect::<Vec<_>>()
    };
    let reached = |items: &[&ItemName]| {
        let mut have = held::start(&new_game);
        items.iter().for_each(|i| have.add(i.get()));
        world
            .reach(&have)
            .into_iter()
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    let (bridge, grotto) = (
        at(Check::LWDekuScrubNearBridge.hash()),
        at(Check::LWDekuScrubGrottoRear.hash()),
    );
    let (bare, bombs) = (reached(&[]), reached(&[item::BOMB_BAG_SMALL]));
    assert!(bridge.iter().any(|p| bare.contains(*p)), "{bridge:?}");
    assert!(!grotto.iter().any(|p| bare.contains(*p)), "{grotto:?}");
    assert!(grotto.iter().any(|p| bombs.contains(*p)), "{grotto:?}");
}

#[test]
fn a_boss_counts_for_either_era_while_doors_shuffle() {
    if no_names() {
        return;
    }
    let off = world(&[]);
    assert_eq!(beaten_in(&off, Beat::Barinade), [Era::Child]);
    let on = shuffled(Entrances::default(), &[]);
    assert_eq!(beaten_in(&on, Beat::Barinade), [Era::Child, Era::Adult]);
}

/// The eras `boss` can be beaten in, sorted.
fn beaten_in(world: &World, boss: Beat) -> Vec<Era> {
    let source = (world.sources.iter())
        .find(|s| s.item == boss.id())
        .unwrap();
    let mut eras: Vec<Era> = source.places.iter().map(|&p| world.places[p].1).collect();
    eras.sort();
    eras
}

#[test]
fn gohma_counts_for_either_era() {
    if no_names() {
        return;
    }
    let world = world(&[]);
    assert_eq!(beaten_in(&world, Beat::Gohma), [Era::Child, Era::Adult]);
}

#[test]
fn burning_kakariko_waits_for_three_sages() {
    if no_names() {
        return;
    }
    let world = world(&[]);
    let burning = (
        map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE.to_string(),
        Era::Adult,
    );
    let beat = |bosses: &[Beat]| {
        let mut have = Have::default();
        bosses.iter().for_each(|b| have.add(&b.id()));
        have
    };
    // The ways in from other maps: once live, the map's own parts
    // link to it too.
    let edges = (world.edges.iter())
        .filter(|e| world.places[e.to] == burning)
        .filter(|e| {
            e.from
                .is_some_and(|f| !world.places[f].0.starts_with(&burning.0))
        });
    let (mut two, mut three) = (true, false);
    for e in edges {
        two &= !e
            .need
            .met(&beat(&[Beat::PhantomGanon, Beat::Volvagia]), Era::Adult);
        three |= e.need.met(
            &beat(&[Beat::PhantomGanon, Beat::Volvagia, Beat::Morpha]),
            Era::Adult,
        );
    }
    assert!(two, "burning with two sages done");
    assert!(three, "never burning");
}

#[test]
fn an_adult_start_reaches_what_a_child_start_does() {
    if no_names() {
        return;
    }
    let reached = |pick: (Setting, serde_json::Value)| {
        let settings = favorites::randomizer_and(Settings::from([pick]));
        let new_game = NewGame::from_settings(&settings).unwrap();
        let checks = dealt(&new_game);
        let world = world_of(&new_game);
        let vanilla = checks.iter().map(|c| (c.hash, keys::held(c))).collect();
        let play = world.play(&held::start(&new_game), &vanilla);
        (world.places[world.start].clone(), play.reached)
    };
    let (start, adult) = reached((Setting::StartingAge, StartingAge::Adult.into()));
    assert_eq!(start, start_of(&Spawns::default(), Era::Adult));
    assert_eq!(start.0, map::MARKET_ADULT.get());
    // Adult forces open forest, so the child start gets it too.
    let (start, child) = reached((Setting::OpenForest, OpenForest::Open.into()));
    // His bed: the part his house is of the forest's map.
    let (map, era) = start_of(&Spawns::default(), Era::Child);
    assert_eq!((regions::map_of(&start.0), start.1), (map.as_str(), era));
    assert_ne!(start.0, map, "in the forest, not his house");
    assert!(!adult.is_empty());
    assert_eq!(adult, child);
}

#[test]
fn only_a_shuffled_master_sword_can_keep_adult_bosses_out_of_reach() {
    if no_names() {
        return;
    }
    let pedestal = known::hash(flow::DOOR_OF_TIME.get());
    let reached = |on: &[At], swap: Option<&str>| {
        let new_game = NewGame {
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let checks = dealt(&new_game);
        let world = world_of(&new_game);
        let mut placed: HashMap<u64, &str> =
            checks.iter().map(|c| (c.hash, keys::held(c))).collect();
        if let Some(item) = swap {
            assert!(
                placed.insert(pedestal, item).is_some(),
                "the pedestal is dealt"
            );
        }
        world.play(&held::start(&new_game), &placed).reached
    };
    let (door, forest) = (DoorOfTime::Open.at(), OpenForest::Open.at());
    let shuffle = At::On(Setting::MasterSwordShuffle);
    let off = reached(&[door, forest], None);
    // Dealt its own sword, the pedestal adds itself and nothing more.
    assert_eq!(reached(&[door, forest, shuffle], None).len(), off.len() + 1);
    let green = Some(item::OBJ_RUPEE_GREEN.get());
    let swordless = reached(&[door, forest, shuffle], green);
    assert!(
        swordless.len() < off.len(),
        "{} of {}",
        swordless.len(),
        off.len()
    );
}

#[test]
fn rauru_s_check_sits_at_the_start_with_the_door_open() {
    if no_names() {
        return;
    }
    let rauru = |on: &[At]| {
        let world = world(on);
        let pocket = gifts::pocket(&Words::of([DoorOfTime::Open]));
        let hash = pocket.into_iter().next().unwrap();
        let at = |l: &Location| world.places[l.place].clone();
        (world.locations.iter())
            .filter(|l| l.hash == hash)
            .map(at)
            .collect::<Vec<_>>()
    };
    let rewards = DungeonRewards::Anywhere.at();
    let open = rauru(&[rewards, DoorOfTime::Open.at()]);
    assert_eq!(open, [start_of(&Spawns::default(), Era::Child)]);
    let closed = rauru(&[rewards]);
    assert_eq!(closed, [(map::MARKET_ADULT.to_string(), Era::Adult)]);
}

#[test]
fn links_pocket_sits_wherever_link_starts() {
    if no_names() {
        return;
    }
    for age in [Era::Child, Era::Adult] {
        let new_game = NewGame {
            on: Words::of([LinksPocket::Anything]),
            age,
            ..Default::default()
        };
        let ctx = Ctx::unrolled(&new_game);
        let checks = dealt(&new_game);
        let world = built(&ctx, &checks);
        let at: Vec<_> = (world.locations.iter())
            .filter(|l| Check::LinksPocket == l.hash)
            .map(|l| world.places[l.place].clone())
            .collect();
        assert_eq!(at, [start_of(&ctx.spawns, age)], "{age:?}");
    }
}

#[test]
fn adult_link_walks_into_the_deku_tree_only_with_its_setting() {
    if no_names() {
        return;
    }
    let way = |on: &[At]| {
        let world = world(on);
        let edges = adult_edges(&world, map::KOKIRI_FOREST_ADULT, map::INSIDE_THE_DEKU_TREE);
        edges
            .iter()
            .any(|e| e.need.met(&Have::default(), Era::Adult))
    };
    assert!(way(&[At::On(Setting::AdultDekuTree)]));
    assert!(!way(&[]));
}

/// The Deku Tree's basement lies under the lobby's web, which fire or
/// a fall from 3F breaks, and 3F is up the ivy past its Skullwalltulas:
/// killed from below, or climbed past with the trick (#1421).
#[test]
fn the_deku_tree_basement_waits_on_the_lobby_web() {
    if no_names() {
        return;
    }
    let basement = format!("{}#04", map::INSIDE_THE_DEKU_TREE);
    let reaches = |on: &[At], items: &[Item]| {
        let world = world(on);
        let door = [Item::KokiriSword, Item::DekuShieldChest];
        let have = holding(&[&door[..], items].concat());
        world.reach(&have).iter().any(|p| p.0 == basement)
    };
    assert!(!reaches(&[], &[]));
    assert!(reaches(&[], &[Item::Slingshot]));
    assert!(reaches(&[At::On(Setting::TrickDeku3fNoRange)], &[]));
}

/// Gohma's door asks nothing: the rooms before it are derived and her
/// fight is on her checks (`kill-gohma`), so a Deku Nut stun counts.
#[test]
fn gohmas_door_asks_nothing_of_either_age() {
    if no_names() {
        return;
    }
    let world = world(&[]);
    // The Deku Tree is live, so its door leaves from Gohma's room.
    let room = format!("{}#10", map::INSIDE_THE_DEKU_TREE);
    let doors = adult_edges(&world, &room, map::GOHMA_STAGE);
    let have = Have::default();
    assert!(doors.iter().any(|d| d.need.met(&have, Era::Adult)));
    assert!(doors.iter().any(|d| d.need.met(&have, Era::Child)));
}

/// The card's source follows the carpenters' cells: every jailed one
/// opened (`logic::carpenters` has the rules per cell), past the patrol
/// guards, whom the Bow, the Hookshot or the Card itself gets by.
#[test]
fn the_card_s_source_waits_on_every_jailed_cell() {
    if no_names() {
        return;
    }
    let card = carpenters::CARD.get();
    let source = |world: &World, items: &[Item]| {
        let s = world.sources.iter().find(|s| s.item == card).unwrap();
        s.need.met(&holding(items), Era::Adult)
    };
    let (sword, hook, bow) = (Item::MasterSword, Item::Hookshot, Item::Bow);
    let normal = world(&[]);
    assert!(!source(&normal, &[sword]) && source(&normal, &[sword, hook]));
    // The Bow passes the guards, but not the way up to the other cells.
    assert!(!source(&normal, &[sword, bow]));
    let fast = world(&[GerudoFortress::Fast.at()]);
    assert!(!source(&fast, &[sword]) && !source(&fast, &[bow]));
    assert!(source(&fast, &[sword, bow]) && source(&fast, &[sword, hook]));
    assert!(source(&world(&[GerudoFortress::Freed.at()]), &[]));
    // Shuffled with nobody left to free, only the pool holds it.
    let pooled = world(&[GerudoFortress::Freed.at(), At::On(Setting::NpcGifts)]);
    assert!(pooled.sources.iter().all(|s| s.item != card));
}

#[test]
fn met_zelda_gives_her_three_checks_at_the_start_and_wakes_talon() {
    if no_names() {
        return;
    }

    let on = [Setting::MetZelda, Setting::NpcGifts, Setting::Songs].map(At::On);
    let met = world(&on);
    let pocket = gifts::pocket(&Words::of(on));
    assert_eq!(pocket.len(), 3);
    for hash in pocket {
        let at: Vec<_> = (met.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| {
                (
                    met.places[l.place].clone(),
                    l.need.met(&Have::default(), Era::Child),
                )
            })
            .collect();
        assert_eq!(
            at,
            [(start_of(&Spawns::default(), Era::Child), true)],
            "{hash}"
        );
    }
    // Talon's cuccos and the courtyard need no egg under Met Zelda.
    let talon = |world: &World| {
        let l = world
            .locations
            .iter()
            .find(|l| l.hash == Check::LLRTalonsChickens)
            .unwrap();
        l.need.met(&Have::default(), Era::Child)
    };
    assert!(talon(&met));
    assert!(!talon(&world(&[
        At::On(Setting::NpcGifts),
        At::On(Setting::Songs)
    ])));
}

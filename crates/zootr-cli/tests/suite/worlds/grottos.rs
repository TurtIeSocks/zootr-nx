use oot_api::Check;
use zootr_game::known::ItemName;
use zootr_game::known::item::{BOMB_BAG_SMALL, BOOMERANG};
use zootr_game::known::map::KAKARIKO_VILLAGE_CHILD;
use zootr_game::world::Era;
use zootr_ids::settings::{NewGame, Setting, Words};
use zootr_logic::entrances::Entrances;
use zootr_logic::rules::{Ctx, Have};

use super::*;

/// Kakariko's two grottos swapped, open hole and covered hole: the
/// child walks into the skulltula house grotto's room, and reaches the
/// open grotto's only through the rock, which asks for a blast.
#[test]
fn a_moved_hole_leads_into_its_target_s_room_and_keeps_its_cover() {
    if no_names() {
        return;
    }
    // The open grotto's chest, and the beehive over the skulltula house
    // grotto's room, which the Boomerang knocks down.
    const OPEN: u64 = Check::KakOpenGrottoChest.hash();
    const HIVE: u64 = Check::KakSkulltulaHouseGrottoChildBeehive1.hash();
    let table = table();
    let swapped = [
        (
            "kakariko-village>open-grotto",
            "kakariko-village>skulltula-house-grotto",
        ),
        (
            "skulltula-house-grotto>kakariko-village",
            "open-grotto>kakariko-village",
        ),
        (
            "kakariko-village>skulltula-house-grotto",
            "kakariko-village>open-grotto",
        ),
        (
            "open-grotto>kakariko-village",
            "skulltula-house-grotto>kakariko-village",
        ),
    ];
    let reached = |led: &[(&str, &str)], items: &[&ItemName]| {
        let new_game = NewGame {
            on: Words::of([Setting::ShuffleGrottoEntrances, Setting::Hives]),
            ..Default::default()
        };
        let checks = dealt(&new_game);
        let doors = Entrances::led(table, led);
        let ctx = Ctx::new(&new_game, &doors);
        let world = built(&ctx, &checks);
        let village = (world.places.iter())
            .position(|p| *p == (KAKARIKO_VILLAGE_CHILD.get().to_owned(), Era::Child))
            .unwrap();
        let mut have = Have::default();
        items.iter().for_each(|i| have.add(i.get()));
        let seen = world.seen_in(&[village], &|_| true, &have);
        [OPEN, HIVE].map(|hash| {
            (world.locations.iter())
                .any(|l| l.hash == hash && seen[l.place] && l.need.met(&have, Era::Child))
        })
    };
    assert_eq!(reached(&[], &[BOOMERANG]), [true, false], "vanilla");
    assert_eq!(reached(&swapped, &[BOOMERANG]), [false, true]);
    assert_eq!(
        reached(&swapped, &[BOOMERANG, BOMB_BAG_SMALL]),
        [true, true]
    );
}

/// With exits decoupled a hole can lead into a grotto whose own way out
/// still leads home, as Kakariko's open hole into Zora's Domain's grotto.
/// The bean leaf there is the game's own, so Link comes out in the Domain.
#[test]
fn a_way_out_that_leads_home_lets_out_a_link_who_came_by_another_hole() {
    if no_names() {
        return;
    }
    const IN: &str = "kakariko-village>open-grotto";
    const ZORAS: &str = "zora-domain>storms-grotto";
    let table = table();
    let new_game = NewGame {
        on: Words::of([Setting::ShuffleGrottoEntrances, Setting::DecoupledEntrances]),
        ..Default::default()
    };
    let doors = Entrances::led(table, &[(IN, ZORAS), (ZORAS, IN)]);
    let world = built(&Ctx::new(&new_game, &doors), &dealt(&new_game));
    let village = (world.places.iter())
        .position(|p| *p == (KAKARIKO_VILLAGE_CHILD.get().to_owned(), Era::Child))
        .unwrap();
    // The open hole and the way out ask for nothing.
    let hole = world.seen_in(&[village], &|_| true, &Have::default());
    let out = table.resolve("storms-grotto>zora-domain").unwrap();
    let outs = world.vias.iter().filter(|v| v.door == out);
    let landed: Vec<bool> = outs.map(|v| hole[world.edges[v.edge].to]).collect();
    assert!(landed.contains(&true), "{landed:?}");
}

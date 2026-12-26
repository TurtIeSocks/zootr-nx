//! What the review of the dungeons' rules found asked less than the game
//! does: each test holds every item but the one a rule was missing.

use std::collections::HashMap;

use oot_api::Check;
use zootr_game::known::{ItemName, MapName, map};
use zootr_game::rng::Rng;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{BossEntrances, NewGame, OpenForest, Setting, Settings, SilverRupees};
use zootr_ids::vocab::Item;
use zootr_logic::entrances::{Entrances, Role, Shuffle};
use zootr_logic::holders::silver;
use zootr_logic::logic::{Source, held};
use zootr_logic::rules::Ctx;

use super::*;

const EXPLOSIVES: [Item; 5] = [
    Item::BombBag,
    Item::Bombchus,
    Item::BombchusSmall,
    Item::BombchusMedium,
    Item::BombchusLarge,
];
pub(super) const FIRE: [Item; 2] = [Item::DinsFire, Item::FireArrows];
const RANGED: [Item; 5] = [
    Item::Slingshot,
    Item::Bow,
    Item::Boomerang,
    Item::Hookshot,
    Item::Longshot,
];
/// Each holds what the Power Bracelet does.
const LIFTS: [Item; 4] = [
    Item::PowerBracelet,
    Item::GoronBracelet,
    Item::SilverGauntlets,
    Item::GoldenGauntlets,
];
const HOOKS: [Item; 2] = [Item::Hookshot, Item::Longshot];
const SCALES: [Item; 2] = [Item::BronzeScale, Item::SilverScale];

fn actor(item: &Item) -> ItemName {
    *item.held().expect("an item the rules know")
}

/// What Link holds of a pool with everything, `without` left out.
fn all_but(new_game: &NewGame, checks: &[ItemCheck], without: &[ItemName]) -> Have {
    let mut have = all_of(new_game, checks);
    held::every_small_key(&mut have);
    Item::all_held().for_each(|(_, actor)| have.add(actor.get()));
    without.iter().for_each(|i| _ = have.items.remove(i.get()));
    have
}

/// How many of `checks` Link takes in the dungeon `map`, put in its `room`
/// (or at its door) at `era` with `on` set and every item but `without`:
/// first with all but the last of `back` handed back, then with that too.
/// He never leaves the dungeon, so nothing outside hands him what a test
/// leaves out.
fn takes(
    on: impl Into<Settings>,
    (map, room, era): (&MapName, Option<u8>, Era),
    without: &[ItemName],
    back: &[ItemName],
    checks: &[Check],
) -> [usize; 2] {
    let new_game = NewGame::from_settings(&on.into()).unwrap();
    let dealt = dealt(&new_game);
    let world = built(&Ctx::unrolled(&new_game), &dealt);
    let map = map.get();
    let from = room.map_or(map.to_owned(), |room| format!("{map}#{room:02}"));
    let from = (world.places.iter())
        .position(|p| p.0 == from && p.1 == era)
        .expect("a room of the dungeon");
    let inside = |p: usize| world.places[p].0.starts_with(map);
    let sources = |s: &Source| !without.iter().any(|i| i.get() == s.item);
    let taken = |have: &Have| {
        let play = world.play_in(&[from], &inside, &sources, have, &HashMap::new());
        let got = |c: &&Check| play.reached.contains(&c.hash());
        checks.iter().filter(got).count()
    };
    let mut have = all_but(&new_game, &dealt, without);
    let (last, first) = back.split_last().expect("an item to hand back");
    first.iter().for_each(|i| have.add(i.get()));
    let short = taken(&have);
    have.add(last.get());
    [short, taken(&have)]
}

/// [`takes`] with `back` one of the items left out.
pub(super) fn takes_with(
    on: impl Into<Settings>,
    at: (&MapName, Option<u8>, Era),
    without: &[Item],
    back: Item,
    checks: &[Check],
) -> [usize; 2] {
    let without: Vec<ItemName> = without.iter().map(actor).collect();
    takes(on, at, &without, &[actor(&back)], checks)
}

/// The Deku Tree's crawl hole into the larva room ends at a web no torch
/// burns before: a child's Deku Sticks have nothing to light them there.
#[test]
fn deku_sticks_alone_open_no_way_back_into_the_larva_room() {
    if no_names() {
        return;
    }
    let got = takes_with(
        [
            (Setting::DungeonShortcuts, true.into()),
            (Setting::Grass, true.into()),
        ],
        (map::INSIDE_THE_DEKU_TREE, None, Era::Child),
        &[&EXPLOSIVES[..], &FIRE, &RANGED].concat(),
        Item::BombBag,
        &[
            Check::DekuTreeB1LarvaRoomGrass1,
            Check::DekuTreeB1LarvaRoomGrass2,
        ],
    );
    assert_eq!(got, [0, 2]);
}

/// The scrub brothers' gate is shut from Gohma's side too: with King
/// Dodongo's room leading out there, only beating the brothers from their
/// own side opens it.
#[test]
fn the_scrub_brothers_gate_stays_shut_from_gohmas_side() {
    if no_names() {
        return;
    }
    let settings = Settings::from([
        (Setting::ShuffleBossEntrances, BossEntrances::On.into()),
        (Setting::DecoupledEntrances, true.into()),
        // Closed, the way out of the forest waits on Gohma.
        (Setting::OpenForest, OpenForest::Open.into()),
        // Else the way to King Dodongo asks what hits a scrub from afar.
        (Setting::DungeonShortcuts, true.into()),
        (Setting::Grass, true.into()),
    ]);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let table = table();
    // The two ways out of their rooms trade places, all else stays home.
    let swapped = |d| match d {
        Dungeon::DekuTree => Dungeon::DodongosCavern,
        Dungeon::DodongosCavern => Dungeon::DekuTree,
        d => d,
    };
    let id = |way| table.boss(way).map(|i| table.exit(i).id.as_str());
    let pins: Vec<String> = (Dungeon::ALL.iter())
        .flat_map(|&d| {
            [
                (Role::Into(d), Role::Into(d)),
                (Role::OutOf(d), Role::OutOf(swapped(d))),
            ]
        })
        .filter_map(|(exit, to)| Some(format!("{}={}", id(exit)?, id(to)?)))
        .collect();
    let doors = Entrances::roll(table, Shuffle::of(&new_game), &pins, &mut Rng::new(1)).unwrap();
    let checks = dealt(&new_game);
    let world = world_led(&new_game, &doors);
    // A sword and the Goron Bracelet beat King Dodongo, and no scrub.
    let shields = [
        Item::DekuShieldChest,
        Item::DekuShieldPickup,
        Item::HylianShieldChest,
        Item::MirrorShield,
    ];
    let bombs = [Item::BombBag, Item::MegatonHammer];
    let without: Vec<ItemName> = ([&bombs[..], &FIRE, &RANGED, &shields].concat().iter())
        .map(actor)
        .collect();
    let sources = |s: &Source| !without.iter().any(|i| i.get() == s.item);
    let boss = Dungeon::DodongosCavern.boss().unwrap().get();
    let grass = [
        Check::DekuTreeB2ScrubBrothersGrass1,
        Check::DekuTreeB2ScrubBrothersGrass2,
        Check::DekuTreeB2ScrubBrothersGrass3,
    ];
    let got = |have: &Have| {
        let start = [world.start];
        let play = world.play_in(&start, &|_| true, &sources, have, &HashMap::new());
        let seen = world.seen_in(&start, &|_| true, &play.have);
        let at_boss = (world.places.iter().zip(&seen)).any(|(p, &seen)| seen && p.0 == boss);
        let cut = |c: &&Check| play.reached.contains(&c.hash());
        (at_boss, grass.iter().filter(cut).count())
    };
    let mut have = all_but(&new_game, &checks, &without);
    assert_eq!(got(&have), (true, 0), "by King Dodongo's room alone");
    have.add(actor(&Item::DekuShieldChest).get());
    assert_eq!(got(&have), (true, 3), "the brothers' nuts sent back");
}

/// The hole over the well's basement drops Link into deep water.
#[test]
fn the_drop_into_the_wells_basement_asks_a_swim() {
    if no_names() {
        return;
    }
    let got = takes_with(
        [
            (Setting::ShuffleSwim, true.into()),
            (Setting::Pots, true.into()),
        ],
        (map::BOTTOM_OF_THE_WELL, None, Era::Child),
        &SCALES,
        Item::BronzeScale,
        &[Check::BotWB2BasementPot1],
    );
    assert_eq!(got, [0, 1]);
}

/// The two pots by the well's crawl hole are under water until Zelda's
/// Lullaby drains it.
#[test]
fn the_wells_back_center_pots_wait_on_zeldas_lullaby() {
    if no_names() {
        return;
    }
    let got = takes_with(
        [(Setting::Pots, true.into())],
        (map::BOTTOM_OF_THE_WELL, None, Era::Child),
        &[Item::ZeldasLullaby],
        Item::ZeldasLullaby,
        &[Check::BotWB1BackCenterPot1, Check::BotWB1BackCenterPot2],
    );
    assert_eq!(got, [0, 2]);
}

/// One of the well's silver rupees floats on the basement's deep pool, so
/// from the basement itself its check asks a swim, and so does the shutter
/// all five open.
#[test]
fn the_silver_rupee_on_the_wells_pool_asks_a_swim() {
    if no_names() {
        return;
    }
    let got = [
        (SilverRupees::Shuffled, Check::BotWBasementSilverRupee1),
        (SilverRupees::Vanilla, Check::BotWB1LeftSidePot1),
    ]
    .map(|(mode, check)| {
        takes_with(
            [
                (Setting::ShuffleSwim, true.into()),
                (Setting::Pots, true.into()),
                (Setting::SilverRupees, mode.into()),
            ],
            (map::BOTTOM_OF_THE_WELL, Some(9), Era::Child),
            &SCALES,
            Item::BronzeScale,
            &[check],
        )
    });
    assert_eq!(got, [[0, 1]; 2], "the rupee's check, then the shutter");
}

/// The Skulltula in the Forest Temple's first hall blocks the way on, so an
/// adult with nothing that beats it stops there.
#[test]
fn the_forest_temples_lobby_waits_on_the_first_halls_skulltula() {
    if no_names() {
        return;
    }
    let weapons = [
        Item::MasterSword,
        Item::BiggoronsSword,
        Item::MegatonHammer,
        Item::Bow,
        Item::DinsFire,
    ];
    let got = takes_with(
        [
            (Setting::MasterSwordShuffle, true.into()),
            (Setting::GoldSkulltulas, true.into()),
        ],
        (map::FOREST_TEMPLE, None, Era::Adult),
        &[&weapons[..], &EXPLOSIVES].concat(),
        Item::MasterSword,
        &[Check::ForestTemple1FGSLobby],
    );
    assert_eq!(got, [0, 1]);
}

/// Under water only a throw breaks the Forest Temple's two well pots, so
/// they ask the Power Bracelet until the well is drained.
#[test]
fn the_forest_temples_flooded_well_pots_ask_a_lift() {
    if no_names() {
        return;
    }
    let got = takes_with(
        [
            (Setting::ShuffleLift, true.into()),
            (Setting::Pots, true.into()),
        ],
        (map::FOREST_TEMPLE, None, Era::Adult),
        &[&LIFTS[..], &HOOKS].concat(),
        Item::PowerBracelet,
        &[Check::ForestTempleB1WellPot1, Check::ForestTempleB1WellPot2],
    );
    assert_eq!(got, [0, 2]);
}

/// The Ice Cavern's first Blue Fire is past the gate the Spinning Blade
/// Room's silver rupees open, so what red ice shuts waits on all five.
#[test]
fn the_ice_caverns_first_blue_fire_waits_on_its_silver_gate() {
    if no_names() {
        return;
    }
    let (nn, _) = silver::by_slug("ice-cavern-spinning-blade-room").unwrap();
    let (rupee, pouch) = (silver::rupee(nn), silver::pouch(nn));
    let five = vec![rupee; silver::PER_PUZZLE];
    let got = [
        (SilverRupees::Shuffled, five),
        (SilverRupees::Pouches, vec![pouch]),
    ]
    .map(|(mode, copies)| {
        takes(
            [(Setting::SilverRupees, mode.into())],
            (map::ICE_CAVERN, None, Era::Adult),
            &copies,
            &copies,
            &[Check::IceCavernCompassChest],
        )
    });
    assert_eq!(got, [[0, 1]; 2], "a rupee short, then with no pouch");
}

/// Link climbs to the Song of Time's blocks from an ice block he pushes, so
/// without the Longshot the chest asks the Power Bracelet too.
#[test]
fn the_push_block_rooms_chest_asks_a_push_with_the_song_of_time() {
    if no_names() {
        return;
    }
    let got = takes_with(
        [(Setting::ShuffleLift, true.into())],
        (map::ICE_CAVERN, None, Era::Adult),
        &[&LIFTS[..], &HOOKS].concat(),
        Item::PowerBracelet,
        &[Check::IceCavernPushBlockRoomChest],
    );
    assert_eq!(got, [0, 1]);
}

/// The Shadow Temple's falling spikes are past a door five silver rupees
/// open, one of them only a jump away.
#[test]
fn the_falling_spikes_room_waits_on_a_silver_rupee_jumped_to() {
    if no_names() {
        return;
    }
    let got = takes_with(
        [(Setting::ShuffleJump, true.into())],
        (map::SHADOW_TEMPLE, None, Era::Adult),
        &[Item::KokirisFeather, Item::RocsFeather],
        Item::KokirisFeather,
        &[Check::ShadowTempleB3FallingSpikesSwitchChest],
    );
    assert_eq!(got, [0, 1]);
}

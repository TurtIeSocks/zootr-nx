use std::collections::{BTreeSet, HashMap};

use oot_api::Check;
use zootr_game::known::item::{
    self, ARMOR_ADULT_GORON, BOMB_BAG_SMALL, BOOMERANG, OBJ_ARMOR_GORON,
};
use zootr_game::known::ours::name::{BRONZE_SCALE, KOKIRIS_FEATHER, POWER_BRACELET};
use zootr_game::known::{ItemName, MapName, field, map};
use zootr_game::placed::Map;
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{
    At, Beans, DoorOfTime, Frogs, NewGame, Setting, Settings, Words, favorites,
};
use zootr_ids::starting;
use zootr_ids::vocab::Item;
use zootr_logic::entrances::{Entrances, Start};
use zootr_logic::logic::regions::map_of;
use zootr_logic::logic::{Source, held};
use zootr_logic::rules::{Ctx, Have};
use zootr_logic::shape::encloses;

use super::reviewed::{FIRE, takes_with};
use super::*;

#[test]
fn a_live_deku_tree_leaves_for_gohma_from_her_room() {
    if no_names() {
        return;
    }
    let new_game = NewGame::default();
    let checks = dealt(&new_game);
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, &checks);
    let deku = map::INSIDE_THE_DEKU_TREE.get();
    let boss = Dungeon::DekuTree.boss().unwrap().get();
    let name = |i: usize| world.places[i].0.as_str();
    let into_boss: BTreeSet<&str> = (world.edges.iter())
        .filter(|e| name(e.to) == boss)
        .filter_map(|e| e.from.map(name))
        .collect();
    assert_eq!(into_boss, BTreeSet::from([format!("{deku}#10").as_str()]));
    // Lower Three Deku Sticks waits in the basement, room 4.
    let sticks = (world.locations.iter()).find(|l| l.hash == Check::DekuTreeB1BasementChest);
    assert_eq!(name(sticks.unwrap().place), format!("{deku}#04"));
    // The front door's lobby keeps the dungeon's place, not Gohma's
    // room though her stage's way back lands there too: the Map Chest's
    // floor, 2F, is a climb from it.
    let map = (world.locations.iter()).find(|l| l.hash == Check::DekuTree2FMapChest);
    let second = format!("{deku}#00c");
    assert_eq!(name(map.unwrap().place), second);
    let up = |from: Option<usize>, to: usize| name(to) == second && from.map(name) == Some(deku);
    assert!(world.edges.iter().any(|e| up(e.from, e.to)), "no climb");
}

#[test]
fn the_meadows_north_chest_waits_on_the_song_of_time_at_either_age() {
    if no_names() {
        return;
    }
    // The Door of Time open, so the adult reaches the meadow.
    let new_game = NewGame {
        on: Words::of([DoorOfTime::Open]),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, &checks);
    // The eras that get the chest with every pool item, plus the Song
    // of Time when `song`: Song of Time blocks wall its hole's floor off
    // from it. Songs aren't shuffled here, so without `song` play also
    // skips the song's own giver, which sticks (the Deku Tree, then the
    // Kokiri Emerald) reach.
    let time = item::MELODY_TIME_SONG.get();
    let eras = |song: bool| {
        let mut all = all_of(&new_game, &checks);
        if song {
            all.add(time);
        }
        let sources = |s: &Source| song || s.item != time;
        let at = [world.start];
        let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
        let have = play.have;
        let seen = world.seen(&have);
        (world.locations.iter())
            .filter(|l| l.hash == Check::SFMNearFTGrottoChest && seen[l.place])
            .map(|l| (l, world.places[l.place].1))
            .filter(|(l, era)| l.need.met(&have, *era))
            .map(|(_, era)| era)
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(eras(false), BTreeSet::new());
    assert_eq!(eras(true), BTreeSet::from([Era::Child, Era::Adult]));
}

#[test]
fn a_live_rooms_gold_skulltula_takes_its_rule_not_the_blanket_one() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Setting::GoldSkulltulas]),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, &checks);
    // The basement vine one: a slingshot hits it, which the blanket
    // word (boomerang or hookshot) would leave out.
    let vine = (world.locations.iter()).find(|l| l.hash == Check::DekuTreeB1GSBasementVines);
    let need = format!("{:?}", vine.unwrap().need);
    let slingshot = item::RANGE_SLING_SHOT.get();
    assert!(need.contains(slingshot), "{need}");
}

/// The crater's middle platform: the Longshot pulls the adult to
/// Pierre there once the Scarecrow's Song calls him. The Hover Boots
/// float Link off the rising bean leaf onto its ledge too (the
/// maintainer, 2026-12-07), but the baseline leaves that shortcut out:
/// without the song, nothing reaches it.
#[test]
fn the_craters_pierre_platform_is_a_longshot_to_pierre() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Setting::LooseItems]),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, &checks);
    let song = item::MELODY_SCARECROW_SONG.get();
    let hover = item::HOVER_BOOT.get();
    let bean = item::MAGIC_BEAN.get();
    // Everything but the items `without` names.
    let seen = |without: &[&str]| {
        let mut all = all_of(&new_game, &checks);
        for item in without {
            all.items.remove(*item);
        }
        let sources = |s: &Source| !without.contains(&s.item.as_str());
        let at = [world.start];
        let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
        let seen = world.seen(&play.have);
        // The platform's purple rupee.
        (world.locations.iter())
            .filter(|l| l.hash == Check::DMCPurpleRupee)
            .any(|l| seen[l.place] && world.places[l.place].1 == Era::Adult)
    };
    assert!(seen(&[]));
    assert!(seen(&[hover, bean]), "the Longshot to Pierre");
    assert!(!seen(&[song]), "the Hover Boots off the bean leaf");
}

/// Bonooru's song takes the child's recording, or a start with the song,
/// which marks that half done.
#[test]
fn bonoorus_check_takes_the_recording_or_the_song_at_the_start() {
    const BONOORU: u64 = Check::LHSongFromBonooru.hash();
    if no_names() {
        return;
    }
    let seen = |start: &[Item], child_plays: bool| {
        let new_game = NewGame {
            start: starting::Start::of(start),
            ..Default::default()
        };
        let checks = dealt(&new_game);
        let ctx = Ctx::unrolled(&new_game);
        let world = built(&ctx, &checks);
        let all = all_of(&new_game, checks.iter().filter(|c| c.hash != BONOORU));
        let sources = |s: &Source| child_plays || s.name != "Recorded the Scarecrow's Song";
        let at = [world.start];
        let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
        play.reached.contains(&BONOORU)
    };
    assert!(seen(&[], true));
    assert!(!seen(&[], false));
    assert!(seen(&[Item::ScarecrowsSong], false));
}

/// Whether Link gets the check `hash` with jumping shuffled, every
/// item in hand but each case's `without`.
fn got_with_jump_shuffled<const N: usize>(
    mut new_game: NewGame,
    hash: u64,
    cases: [&[&str]; N],
) -> Option<[bool; N]> {
    if no_names() {
        return None;
    }
    let jump = Setting::ShuffleJump;
    new_game.on = (new_game.on.iter())
        .filter(|id| !id.starts_with(jump.word()))
        .cloned()
        .collect();
    new_game.on.insert(jump);
    let checks = dealt(&new_game);
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, &checks);
    Some(cases.map(|without| {
        let mut all = all_of(&new_game, &checks);
        // No vanilla check holds Kokiri's Feather or the Bronze Scale.
        all.add(KOKIRIS_FEATHER.get());
        all.add(BRONZE_SCALE.get());
        for item in without {
            all.items.remove(*item);
        }
        let sources = |s: &Source| !without.contains(&s.item.as_str());
        let at = [world.start];
        let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
        let seen = world.seen(&play.have);
        (world.locations.iter())
            .filter(|l| l.hash == hash && seen[l.place])
            .any(|l| l.need.met(&play.have, world.places[l.place].1))
    }))
}

/// The Kokiri Sword chest stands on a block in the boulder maze, over a
/// gap a roll crosses as well as a jump (the maintainer, 2026-12-25): with
/// jumping shuffled, the child gets it without Kokiri's Feather too.
#[test]
fn the_kokiri_sword_chest_takes_a_roll_or_a_jump() {
    let feather = KOKIRIS_FEATHER.get();
    let got = got_with_jump_shuffled(
        Default::default(),
        Check::KFKokiriSwordChest.hash(),
        [&[], &[feather]],
    );
    assert!(got.is_none_or(|got| got == [true, true]), "{got:?}");
}

/// The Green Rupee on the forest stream lies past stepping stones and deep
/// water (playtest 2026-12-07): with jumping and swimming shuffled, the
/// child gets it with Kokiri's Feather or a scale, and not without both.
#[test]
fn the_forest_streams_green_rupee_waits_on_a_jump_or_a_swim() {
    let new_game = NewGame {
        on: Words::of([Setting::LooseItems, Setting::ShuffleSwim]),
        ..Default::default()
    };
    let feather = KOKIRIS_FEATHER.get();
    let [bronze, silver, gold] =
        [BRONZE_SCALE, item::SCALE_SILVER, item::SCALE_GOLD].map(|s| s.get());
    let cases: [&[&str]; 3] = [
        &[feather],
        &[bronze, silver, gold],
        &[feather, bronze, silver, gold],
    ];
    let got = got_with_jump_shuffled(new_game, Check::KFStreamGreenRupee.hash(), cases);
    assert!(got.is_none_or(|got| got == [true, true, false]), "{got:?}");
}

/// The Ice Cavern's ledge lies across the fountain's floes, which only
/// hops or the Hover Boots reach: with jumping shuffled, its Hall Pot 1
/// waits on either (the maintainer, 2026-12-09). That pot stands before
/// the spinning blade room, so nothing inside the cavern asks a jump of
/// it. Zelda is met from the start and the Door of Time stands open: the
/// child's way to her waits on a jump too, and so does the door to
/// Barinade, whose stone the closed door asks for.
#[test]
fn the_ice_cavern_waits_on_a_jump_or_the_hover_boots() {
    let settings = Settings::from([
        (Setting::Pots, true.into()),
        (Setting::MetZelda, true.into()),
        (Setting::DoorOfTime, DoorOfTime::Open.into()),
    ]);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let feather = KOKIRIS_FEATHER.get();
    let hover = item::HOVER_BOOT.get();
    let cases: [&[&str]; 3] = [&[hover], &[feather], &[feather, hover]];
    let got = got_with_jump_shuffled(new_game, Check::IceCavernHallPot1.hash(), cases);
    assert!(got.is_none_or(|got| got == [true, true, false]), "{got:?}");
}

/// The Training Ground's Statue Room and Lava Room are scorching in the
/// game's data: their checks wait on the Goron Tunic, or the trick
/// that goes without it (GTG heat spec).
#[test]
fn the_training_grounds_hot_rooms_wait_on_the_goron_tunic() {
    if no_names() {
        return;
    }
    let tunics = [ARMOR_ADULT_GORON.get(), OBJ_ARMOR_GORON.get()];
    // The Statue Room's eye statue chest, and the Underwater Room's
    // chest past the Lava Room's silver rupees.
    let chests = [
        Check::GerudoTrainingGroundEyeStatueChest,
        Check::GerudoTrainingGroundUnderwaterSilverRupeeChest,
    ]
    .map(|p| p.hash());
    let got = |trick: bool, tunic: bool| {
        let new_game = NewGame {
            on: Words::of(trick.then_some(Setting::TrickNoGoronTunic)),
            ..Default::default()
        };
        let checks = dealt(&new_game);
        let ctx = Ctx::unrolled(&new_game);
        let world = built(&ctx, &checks);
        let mut all = all_of(&new_game, &checks);
        if !tunic {
            for t in tunics {
                all.items.remove(t);
            }
        }
        let sources = |s: &Source| tunic || !tunics.contains(&s.item.as_str());
        let at = [world.start];
        let play = world.play_in(&at, &|_| true, &sources, &all, &HashMap::new());
        let seen = world.seen(&play.have);
        chests.map(|hash| {
            (world.locations.iter())
                .filter(|l| l.hash == hash && seen[l.place])
                .any(|l| l.need.met(&play.have, Era::Adult))
        })
    };
    assert_eq!(got(false, false), [false, false]);
    assert_eq!(got(false, true), [true, true]);
    assert_eq!(got(true, false), [true, true]);
}

/// Kakariko's beehives hang over the grotto under a bombable cover:
/// Link breaks in, then knocks one down.
#[test]
fn a_live_kakarikos_beehive_waits_on_its_grotto_and_a_knock_down() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Setting::Hives]),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, &checks);
    let hive =
        (world.locations.iter()).find(|l| l.hash == Check::KakSkulltulaHouseGrottoChildBeehive1);
    let hive = hive.unwrap();
    let have = |items: &[&ItemName]| {
        let mut have = Have::default();
        items.iter().for_each(|i| have.add(i.get()));
        have
    };
    let met = |items: &[&ItemName]| hive.need.met(&have(items), Era::Child);
    assert!(met(&[BOOMERANG]));
    assert!(!met(&[BOMB_BAG_SMALL]));
    // It hangs in the grotto's part, which the village's floor falls
    // into through the cover.
    let village = map::KAKARIKO_VILLAGE_CHILD.get();
    let place = world.places[hive.place].0.as_str();
    assert!(place.starts_with(village) && place != village, "{place}");
}

/// The eras whose copy of the check at `hash` Link gets with every pool
/// item, loose items and heart pieces dealt.
fn eras_getting(hash: u64) -> BTreeSet<Era> {
    eras_getting_without(hash, &[])
}

/// [`eras_getting`], with every pool item but `lacking`.
fn eras_getting_without(hash: u64, lacking: &[&ItemName]) -> BTreeSet<Era> {
    if no_names() {
        return BTreeSet::new();
    }
    let new_game = NewGame {
        on: Words::of([Setting::LooseItems, Setting::Freestanding]),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let ctx = Ctx::unrolled(&new_game);
    let world = built(&ctx, &checks);
    let mut all = all_of(&new_game, &checks);
    lacking.iter().for_each(|i| _ = all.items.remove(i.get()));
    let play = world.play_in(&[world.start], &|_| true, &|_| true, &all, &HashMap::new());
    let seen = world.seen(&play.have);
    (world.locations.iter())
        .filter(|l| l.hash == hash && seen[l.place])
        .map(|l| (l, world.places[l.place].1))
        .filter(|(l, era)| l.need.met(&play.have, *era))
        .map(|(_, era)| era)
        .collect()
}

/// Off Impa's roof, where the summit owl lands, the child drops into
/// the pen behind her house and takes its heart piece (playtest
/// 2026-12-02, a slot).
#[test]
fn the_child_drops_off_impas_roof_to_her_ledges_heart_piece() {
    if no_names() {
        return;
    }
    let heart = Check::KakImpasHouseFreestandingPoH.hash();
    let eras = eras_getting(heart);
    assert!(eras.contains(&Era::Child), "{eras:?}");
}

/// The pocket under the Fire Temple's doorstep is reached only with
/// the Longshot, from the ledge east of it (the maintainer's play,
/// 2026-12-11): air walls close its lip, and a child holds no Longshot.
#[test]
fn only_the_longshot_reaches_the_pocket_under_the_fire_temples_doorstep() {
    if no_names() {
        return;
    }
    let red = Check::DMCNearFireTempleRedRupee.hash();
    let greens = [
        Check::DMCNearFireTempleGreenRupee2,
        Check::DMCNearFireTempleGreenRupee1,
    ]
    .map(|p| p.hash());
    for rupee in greens.into_iter().chain([red]) {
        let eras = eras_getting(rupee);
        assert_eq!(eras, [Era::Adult].into(), "{rupee}");
        let lacking = [item::LONGSHOT];
        let eras = eras_getting_without(rupee, &lacking);
        assert!(eras.is_empty(), "{rupee}: {eras:?}");
    }
}

/// The Nocturne of Shadow lands on the graveyard's pad ledge, and Link
/// walks off its west end into the graveyard and on to Kakariko, with
/// no feather (playtest 2026-12-07: a child started at the
/// Colossus's pad with jumping shuffled, warped there with only an
/// ocarina and the song, and took a Kakariko crate). Each age starts at
/// the Colossus's pad, which no walk leaves for Kakariko.
#[test]
fn the_nocturne_reaches_kakariko_with_jumping_shuffled() {
    if no_names() {
        return;
    }

    let picks = [
        Setting::Songs,
        Setting::ShuffleJump,
        Setting::ShuffleLift,
        Setting::ShuffleSwim,
    ]
    .map(|s| (s, true.into()));
    let settings = favorites::randomizer_and(picks.into());
    let pad = |era: Era| Start {
        map: match era {
            Era::Child => map::DESERT_COLOSSUS_CHILD,
            Era::Adult => map::DESERT_COLOSSUS_ADULT,
        }
        .to_string(),
        spot: field::SPIRIT_REQUIEM.to_string(),
        warp: true,
        name: "the Colossus".into(),
    };
    for (era, village) in [
        (Era::Child, map::KAKARIKO_VILLAGE_CHILD),
        (Era::Adult, map::KAKARIKO_VILLAGE_ADULT),
    ] {
        let mut new_game = NewGame::from_settings(&settings).unwrap();
        new_game.age = era;
        let mut doors = Entrances::default();
        doors.spawns.child = pad(Era::Child);
        doors.spawns.adult = pad(Era::Adult);
        let checks = dealt(&new_game);
        let ctx = Ctx::new(&new_game, &doors);
        let world = built(&ctx, &checks);
        let village = (village.to_string(), era);
        let reached = |items: &[&ItemName]| {
            let mut have = held::start(&new_game);
            items.iter().for_each(|i| have.add(i.get()));
            world.reach(&have).contains(&village)
        };
        assert!(!reached(&[item::OCARINA_FAIRY]), "{era}");
        let song = [item::OCARINA_FAIRY, item::MELODY_SHADOW_NOCTURNE];
        assert!(reached(&song), "{era}");
    }
}

/// Zora's River's gifts stand upriver, past the boulders at its mouth
/// (#1296): a child from Hyrule Field's way in needs explosives for
/// them, and one coming down from Zora's Domain doesn't.
#[test]
fn zora_rivers_gifts_wait_past_the_boulders_at_its_mouth() {
    if no_names() {
        return;
    }
    let world = world(&[Frogs::HeartPieces.at(), Beans::Shuffled.at()]);
    let river = map::ZORA_RIVER_CHILD.get();
    let in_river = |i: usize| {
        let (node, era) = &world.places[i];
        map_of(node) == river && *era == Era::Child
    };
    let mouth = (world.places.iter())
        .position(|p| p.0 == river && p.1 == Era::Child)
        .unwrap();
    let domain = map::ZORA_DOMAIN_CHILD.get();
    let domain = (world.edges.iter())
        .filter(|e| (e.from).is_some_and(|f| world.places[f].0.starts_with(domain)))
        .find(|e| in_river(e.to))
        .unwrap()
        .to;
    // Every song the frogs hear and a wallet, so only the way counts.
    let kit = [
        item::OCARINA_FAIRY,
        item::MELODY_ZELDA_LULLABY,
        item::MELODY_EPONA_SONG,
        item::MELODY_SARIA_SONG,
        item::MELODY_STORM_SONG,
        item::MELODY_TIME_SONG,
        item::MELODY_SUN_SONG,
        item::WALLET_SMALL,
    ];
    let gifts = [
        Check::ZRFrogsInTheRain,
        Check::ZRFrogsOcarinaGame,
        Check::ZRMagicBeanSalesman,
    ];
    let got = |from: usize, more: &[&ItemName]| {
        let mut have = held::start(&Default::default());
        kit.iter().chain(more).for_each(|i| have.add(i.get()));
        let play = world.play_in(&[from], &in_river, &|_| true, &have, &HashMap::new());
        (gifts.iter())
            .filter(|c| play.reached.contains(&c.hash()))
            .count()
    };
    assert_eq!(got(mouth, &[]), 0, "the boulders stand in the way");
    assert_eq!(got(mouth, &[item::BOMB_BAG_SMALL]), 3);
    assert_eq!(got(domain, &[]), 3, "the Domain is upriver");
}

/// Which of `checks` a walk from Zora's River's mouth reaches at one age,
/// staying in the river and holding `more` beside what a new game starts
/// with.
fn reached_from_the_rivers_mouth<const N: usize>(
    world: &World,
    (river, era): (&MapName, Era),
    more: &[&ItemName],
    checks: [Check; N],
) -> [bool; N] {
    let river = river.get();
    let in_river = |i: usize| {
        let (node, at) = &world.places[i];
        map_of(node) == river && *at == era
    };
    let mouth = (world.places.iter())
        .position(|p| p.0 == river && p.1 == era)
        .unwrap();
    let mut have = held::start(&Default::default());
    more.iter().for_each(|i| have.add(i.get()));
    let play = world.play_in(&[mouth], &in_river, &|_| true, &have, &HashMap::new());
    checks.map(|c| play.reached.contains(&c.hash()))
}

/// An adult climbs the riverside vines to Zora's River's raised land, so
/// its open grotto takes no bean (#1758), and the Hover Boots carry him
/// from there to the pillar's heart piece (#1753). He wades to the vines,
/// and the gap to the grotto takes a jump or the Hover Boots. First he
/// breaks the boulders at the mouth: until then an invisible wall shuts the
/// river beside them, so he neither jumps nor wades round (the maintainer,
/// 2026-12-27).
#[test]
fn an_adult_climbs_to_zora_rivers_raised_land_with_no_bean() {
    if no_names() {
        return;
    }
    let got = |world: &World, more: &[&ItemName]| {
        reached_from_the_rivers_mouth(
            world,
            (map::ZORA_RIVER_ADULT, Era::Adult),
            more,
            [
                Check::ZROpenGrottoChest,
                Check::ZRNearOpenGrottoFreestandingPoH,
            ],
        )
    };
    // The pillar's heart piece is a check only with freestanding ones on.
    let plain = world(&[At::On(Setting::Freestanding)]);
    let bombs = item::BOMB_BAG_SMALL;
    assert_eq!(got(&plain, &[item::HOVER_BOOT]), [false, false]);
    assert_eq!(got(&plain, &[bombs]), [true, false]);
    assert_eq!(got(&plain, &[bombs, item::HOVER_BOOT]), [true, true]);
    // With swimming and jumping shuffled he still wades to the vines, and
    // the gap asks one of its two tools.
    let shuffled = world(&[
        At::On(Setting::Freestanding),
        At::On(Setting::ShuffleJump),
        At::On(Setting::ShuffleSwim),
    ]);
    assert_eq!(got(&shuffled, &[bombs]), [false, false]);
    assert_eq!(got(&shuffled, &[bombs, KOKIRIS_FEATHER]), [true, false]);
    assert_eq!(got(&shuffled, &[bombs, item::HOVER_BOOT]), [true, true]);
}

/// A child glides over the river under a Cucco and swims the last of the
/// water to the vines (#1758), so the raised land's open grotto takes
/// both the lift and the swim.
#[test]
fn a_child_takes_a_cucco_and_a_swim_to_zora_rivers_raised_land() {
    if no_names() {
        return;
    }
    let got = |world: &World, more: &[&ItemName]| {
        reached_from_the_rivers_mouth(
            world,
            (map::ZORA_RIVER_CHILD, Era::Child),
            more,
            [Check::ZROpenGrottoChest],
        )
    };
    // Bombs for the boulders at the mouth, so only the way up counts.
    let bombs = item::BOMB_BAG_SMALL;
    assert_eq!(got(&world(&[]), &[bombs]), [true]);
    let shuffled = world(&[At::On(Setting::ShuffleLift), At::On(Setting::ShuffleSwim)]);
    assert_eq!(got(&shuffled, &[bombs]), [false]);
    assert_eq!(got(&shuffled, &[bombs, POWER_BRACELET]), [false]);
    assert_eq!(got(&shuffled, &[bombs, BRONZE_SCALE]), [false]);
    let both = [bombs, POWER_BRACELET, BRONZE_SCALE];
    assert_eq!(got(&shuffled, &both), [true]);
}

/// The Wasteland's two unlit torches take an arrow shot through the lit
/// one between them (#1823): with no fire, the Bow raises its chest.
#[test]
fn an_arrow_through_the_lit_torch_raises_the_wasteland_chest() {
    if no_names() {
        return;
    }
    const CHEST: u64 = Check::WastelandChest.hash();
    let new_game = NewGame::default();
    let checks = dealt(&new_game);
    let world = built(&Ctx::unrolled(&new_game), &checks);
    let lights = [Item::Bow, Item::FireArrows, Item::DinsFire].map(|i| i.held().unwrap().get());
    let mut have = all_of(&new_game, &checks);
    lights.iter().for_each(|i| _ = have.items.remove(*i));
    let raised = |have: &Have| {
        let kept = |s: &Source| !lights.contains(&s.item.as_str());
        let play = world.play_in(&[world.start], &|_| true, &kept, have, &HashMap::new());
        let seen = world.seen(&play.have);
        (world.locations.iter()).any(|l| {
            let era = world.places[l.place].1;
            l.hash == CHEST && seen[l.place] && l.need.met(&play.have, era)
        })
    };
    assert!(!raised(&have), "nothing lights the torches");
    have.add(lights[0]);
    assert!(raised(&have));
}

/// The Deku Tree's basement candle lights an arrow shot through it, and
/// that burns the floor web over the way down to B2 (#1749): with no fire,
/// the Bow gets an adult to the scrub brothers' room.
#[test]
fn an_arrow_through_the_basement_candle_burns_the_web_to_b2() {
    if no_names() {
        return;
    }
    let got = takes_with(
        [(Setting::Grass, true.into())],
        (map::INSIDE_THE_DEKU_TREE, None, Era::Adult),
        &[&FIRE[..], &[Item::Bow]].concat(),
        Item::Bow,
        &[
            Check::DekuTreeB2ScrubBrothersGrass1,
            Check::DekuTreeB2ScrubBrothersGrass2,
            Check::DekuTreeB2ScrubBrothersGrass3,
        ],
    );
    assert_eq!(got, [0, 3]);
}

/// The Lost Woods dive surfaces in a pool beside the waterfall's way
/// into Zora's Domain, which Link swims out of onto the river's upper
/// path, where its gifts stand (#1296). The dive takes the Silver Scale.
#[test]
fn the_lost_woods_dive_reaches_zora_rivers_gifts() {
    if no_names() {
        return;
    }
    let world = world(&[Frogs::HeartPieces.at(), Beans::Shuffled.at()]);
    let river = map::ZORA_RIVER_CHILD.get();
    let woods = map::LOST_WOOD_CHILD.get();
    let dive = (world.edges.iter())
        .find(|e| {
            let to = &world.places[e.to];
            let from = e.from.map(|f| world.places[f].0.as_str());
            from.is_some_and(|f| f.starts_with(woods))
                && to.0.starts_with(river)
                && to.1 == Era::Child
        })
        .unwrap();
    let woods = dive.from.unwrap();
    let inside = |i: usize| {
        let (node, era) = &world.places[i];
        i == woods || (map_of(node) == river && *era == Era::Child)
    };
    let kit = [
        item::OCARINA_FAIRY,
        item::MELODY_ZELDA_LULLABY,
        item::MELODY_EPONA_SONG,
        item::MELODY_SARIA_SONG,
        item::MELODY_STORM_SONG,
        item::MELODY_TIME_SONG,
        item::MELODY_SUN_SONG,
        item::WALLET_SMALL,
    ];
    let gifts = [
        Check::ZRFrogsInTheRain,
        Check::ZRFrogsOcarinaGame,
        Check::ZRMagicBeanSalesman,
    ];
    let got = |more: &[&ItemName]| {
        let mut have = held::start(&Default::default());
        kit.iter().chain(more).for_each(|i| have.add(i.get()));
        let play = world.play_in(&[woods], &inside, &|_| true, &have, &HashMap::new());
        (gifts.iter())
            .filter(|c| play.reached.contains(&c.hash()))
            .count()
    };
    assert_eq!(got(&[]), 0, "the dive takes the Silver Scale");
    assert_eq!(got(&[item::SCALE_SILVER]), 3);
}

/// Child Link takes the crater's way into Goron City, but Darunia's
/// statue and Darunia before it shut him out of the chamber, and the
/// city's way in is the door Zelda's Lullaby opens (#1291).
#[test]
fn the_child_reaches_darunia_only_through_his_door() {
    if no_names() {
        return;
    }
    let world = world(&[At::On(Setting::NpcGifts)]);
    let city = map::GORON_CITY_CHILD.get();
    let in_city = |i: usize| {
        let (node, era) = &world.places[i];
        map_of(node) == city && *era == Era::Child
    };
    let from = |map: &MapName| {
        (world.edges.iter())
            .filter(|e| (e.from).is_some_and(|f| world.places[f].0.starts_with(map.get())))
            .find(|e| in_city(e.to))
            .unwrap()
            .to
    };
    let floor = from(map::DEATH_MOUNTAIN_TRAIL_CHILD);
    let crater = from(map::DEATH_MOUNTAIN_CRATER_CHILD);
    let joy = Check::GCDaruniasJoy.hash();
    let got = |from: usize, more: &[&ItemName]| {
        let mut have = held::start(&Default::default());
        let kit = [
            item::OCARINA_FAIRY,
            item::MELODY_SARIA_SONG,
            item::BOMB_BAG_SMALL,
        ];
        kit.iter().chain(more).for_each(|i| have.add(i.get()));
        let play = world.play_in(&[from], &in_city, &|_| true, &have, &HashMap::new());
        play.reached.contains(&joy)
    };
    assert!(!got(crater, &[]), "the statue stands in the way");
    assert!(!got(crater, &[item::MELODY_ZELDA_LULLABY]), "the statue");
    assert!(!got(floor, &[]), "his door is shut");
    assert!(got(floor, &[item::MELODY_ZELDA_LULLABY]));
}

/// The Goron City maze's fourth chest stands in a pen of silver rocks
/// (#1818), so nothing but the Silver Gauntlets gets either age to it,
/// explosives, the Hammer and the Hookshot included.
#[test]
fn the_mazes_fourth_chest_waits_on_the_silver_gauntlets() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Setting::BothAgesSilverGauntlets]),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let world = built(&Ctx::unrolled(&new_game), &checks);
    let mut have = all_of(&new_game, &checks);
    for lifts in [item::GAUNTLET_SILVER, item::GAUNTLET_GOLD] {
        have.items.remove(lifts.get());
    }
    // Whether each age reaches the chest's pen, and whether its own copy's
    // need is met.
    let copies = |have: &Have| {
        let play = world.play_in(&[world.start], &|_| true, &|_| true, have, &HashMap::new());
        let seen = world.seen(&play.have);
        (world.locations.iter())
            .filter(|l| l.hash == Check::GCMazeChest4)
            .map(|l| (world.places[l.place].1, l.place, &l.need))
            .map(|(era, at, need)| (era, seen[at], need.met(&play.have, era)))
            .collect::<BTreeSet<_>>()
    };
    let both = |got: bool| BTreeSet::from([Era::Child, Era::Adult].map(|era| (era, got, got)));
    assert_eq!(copies(&have), both(false));
    have.add(item::GAUNTLET_SILVER.get());
    assert_eq!(copies(&have), both(true));
}

/// Saria waits past the Sacred Forest Meadow's maze, whose gate opens once
/// the Wolfos before it falls (#1742): a child from the Lost Woods beats
/// it for her song, dealt or her own, and the Minuet lands past the gate.
#[test]
fn sarias_song_waits_past_the_wolfos_at_the_mazes_gate() {
    if no_names() {
        return;
    }
    let meadow = map::SACRED_FOREST_MEADOW_CHILD.get();
    let woods = map::LOST_WOOD_CHILD.get();
    // Else a child always has sticks, which beat a Wolfos.
    let bag = At::On(Setting::ShuffleStickBag);
    let dealt = world(&[bag, At::On(Setting::Songs), At::On(Setting::MetZelda)]);
    let vanilla = world(&[bag]);
    let song = item::MELODY_SARIA_SONG.get();
    // Whether Link gets the check, or the song itself where it isn't dealt.
    let got = |world: &World, more: &[&ItemName]| {
        let in_meadow = |i: usize| {
            let (node, era) = &world.places[i];
            map_of(node) == meadow && *era == Era::Child
        };
        let from = (world.edges.iter())
            .filter(|e| (e.from).is_some_and(|f| world.places[f].0.starts_with(woods)))
            .find(|e| in_meadow(e.to))
            .unwrap()
            .to;
        let mut have = held::start(&Default::default());
        let kit = [item::OCARINA_FAIRY, item::MELODY_ZELDA_LULLABY];
        kit.iter().chain(more).for_each(|i| have.add(i.get()));
        let play = world.play_in(&[from], &in_meadow, &|_| true, &have, &HashMap::new());
        play.reached.contains(&Check::SFMSongFromSaria.hash()) || play.have.items.contains_key(song)
    };
    for (world, what) in [(&dealt, "dealt"), (&vanilla, "her own")] {
        assert!(!got(world, &[]), "{what}: the gate is shut");
        assert!(got(world, &[item::SWORD_KOKIRI]), "{what}: the Wolfos");
        assert!(got(world, &[item::MELODY_FOREST_MINUET]), "{what}: Minuet");
    }
}

/// The river closes off Hyrule Field's two banks beside the castle, so
/// whatever stands on one, or in its grotto, waits on a scale or the Iron
/// Boots (the maintainer, 2026-12-27). A bank holds what the map puts in its
/// outline, so a check new to one is asked the same.
#[test]
fn both_banks_by_the_castle_wait_on_a_dive() {
    if no_names() {
        return;
    }
    // The door stands open, so both ages come by.
    let settings = Settings::from([
        (Setting::ShuffleSwim, true.into()),
        (Setting::DoorOfTime, DoorOfTime::Open.into()),
    ]);
    let new_game = NewGame::from_settings(&settings).unwrap();
    let checks = every_check();
    let world = built(&Ctx::unrolled(&new_game), checks);
    let mut banks = BTreeSet::from([Check::HFDrawbridgeGrottoDekuScrub.hash()]);
    for map in [map::HYRULE_FIELD_CHILD, map::HYRULE_FIELD_ADULT] {
        let rooms = Book::built_in().unwrap().rooms.iter();
        let file = &rooms.clone().find(|r| r.node == map.get()).unwrap().file;
        let outline = |name: &str| {
            let zone = file.part_name.iter().find(|n| n.name == name).unwrap().part;
            &file.part.iter().find(|p| p.key == zone).unwrap().outline
        };
        let outlines = ["The west bank by the castle", "The east bank by the castle"].map(outline);
        // A grotto's room lies under the ground, below 140 m.
        let on_one =
            |[x, y, z]: [f32; 3]| y > 140.0 && outlines.iter().any(|o| encloses(o, [x, z]));
        let placed = Map::open(dump(), map).unwrap().placements();
        banks.extend((placed.iter().filter(|p| on_one(p.pose.at))).filter_map(|p| p.hash));
    }
    let dives = [
        BRONZE_SCALE,
        item::SCALE_SILVER,
        item::SCALE_GOLD,
        item::HEAVY_BOOT,
    ];
    let taken = |have: &Have| -> BTreeSet<u64> {
        let kept = |s: &Source| !dives.iter().any(|d| d.get() == s.item);
        let play = world.play_in(&[world.start], &|_| true, &kept, have, &HashMap::new());
        banks
            .iter()
            .copied()
            .filter(|h| play.reached.contains(h))
            .collect()
    };
    let mut have = all_of(&new_game, checks);
    held::every_small_key(&mut have);
    dives.iter().for_each(|d| _ = have.items.remove(d.get()));
    let named = |got: BTreeSet<u64>| got.into_iter().map(Book::named).collect::<Vec<_>>();
    assert_eq!(named(taken(&have)), Vec::<String>::new());
    have.add(BRONZE_SCALE.get());
    // Two trees an age, the crate by the waterfall, the scrub and a
    // Tektite.
    let got = named(taken(&have));
    assert_eq!(got.len(), 7, "{got:?}");
}

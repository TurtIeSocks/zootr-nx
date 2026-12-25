//! What the game's own world plays like, built from the dump.

use std::collections::HashMap;

use oot_api::{Check, Holds};

use super::super::*;
use crate::known::{ItemName, MapName, map};
use crate::rules::Have;
use crate::settings::{At, DoorOfTime, Setting, Words};
use crate::vocab::{Beat, Deed, Event, Item};

#[test]
fn a_check_only_one_age_can_get_names_that_age() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let world = super::world(&romfs, &[]);
    // The Water Temple's fourth small key chest, underwater: Iron Boots.
    assert_eq!(
        world.only_child(Check::WaterTemple1FCentralBowTargetChest.hash()),
        Some(false)
    );
    assert_eq!(world.only_child(1), None, "no such check");
}

#[test]
fn a_check_no_age_can_get_is_never() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let book = crate::rules::Book::built_in().unwrap();
    let new_game = crate::settings::NewGame {
        on: Words::of([Setting::Crates]),
        ..Default::default()
    };
    let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
    let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
    // Hyrule Field's grotto pond crates: the child's copy needs the
    // Iron Boots, the adult's gets them.
    assert!(world.never(Check::HFTektiteGrottoChildCrate1.hash()));
    assert!(!world.never(Check::HFTektiteGrottoAdultCrate1.hash()));
    assert!(!world.never(1), "no such check");
}

/// The Gerudo Card opens the Training Ground, the Wasteland gate and
/// the horseback archery, whatever else Link holds. Requiem stays out,
/// since it reaches the Wasteland from the Colossus end.
#[test]
fn the_gerudo_card_locks_the_training_ground_wasteland_and_archery() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let world = super::world(&romfs, &[]);
    let new_game = crate::settings::NewGame::default();
    let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
    let [card, requiem] =
        [Item::GerudoCard, Item::RequiemOfSpirit].map(|i| i.held().unwrap().get());
    let mut have = crate::logic::held::all_of(&new_game, &checks);
    have.items.remove(requiem);
    // The archery is a gift, dealt only with the gifts shuffled.
    let gifts = super::world(&romfs, &[At::On(Setting::NpcGifts)]);
    let opens = |have: &Have| {
        let kept = |s: &Source| s.item != card && s.item != requiem;
        let from = [world.start];
        let play = world.play_in(&from, &|_| true, &kept, have, &HashMap::new());
        let seen = world.seen(&play.have);
        let inside = |m: &MapName| {
            (world.places.iter().zip(&seen))
                .any(|(p, &seen)| seen && regions::map_of(&p.0) == m.get())
        };
        let archery = [Check::GFHBA750Points, Check::GFHBA1400Points];
        let rides = (gifts.locations.iter())
            .filter(|l| archery.holds(l.hash))
            .all(|l| l.need.met(&play.have, Era::Adult));
        (
            inside(map::GERUDO_TRAINING_GROUND),
            inside(map::HOUNTED_WASTELAND_ADULT),
            rides,
        )
    };
    assert_eq!(opens(&have), (false, false, false));
    // The Card comes from the carpenters' source, not a check.
    have.add(card);
    assert_eq!(opens(&have), (true, true, true));
}

/// Reverse Mirage Desert opens the Wasteland from the Colossus end. With
/// no Gerudo Card the fortress's gate stays shut, so an adult who warps
/// in by Requiem gets the desert's chest only with the setting on.
#[test]
fn reverse_mirage_desert_opens_the_wasteland_from_the_colossus() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    const DESERT_CHEST: u64 = Check::WastelandChest.hash();
    let new_game = crate::settings::NewGame::default();
    let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
    let [card, requiem] =
        [Item::GerudoCard, Item::RequiemOfSpirit].map(|i| i.held().unwrap().get());
    let mut have = crate::logic::held::all_of(&new_game, &checks);
    have.items.remove(card);
    // With songs off, Sheik teaches it at the Colossus itself.
    have.add(requiem);
    let gets = |on: &[At]| {
        let world = super::world(&romfs, on);
        let kept = |s: &Source| s.item != card;
        let from = [world.start];
        let play = world.play_in(&from, &|_| true, &kept, &have, &HashMap::new());
        let seen = world.seen(&play.have);
        (world.locations.iter()).any(|l| {
            let era = world.places[l.place].1;
            l.hash == DESERT_CHEST && seen[l.place] && l.need.met(&play.have, era)
        })
    };
    assert!(!gets(&[]), "only from the fortress's side");
    assert!(gets(&[At::On(Setting::TrickReverseMirageDesert)]));
}

/// Blue Fire Arrows: with every bottle gone, ice arrows thaw King Zora
/// and the Ice Cavern's red ice in logic, only with the setting on. The
/// frozen Zora shop's ice is blue and nothing melts it, so its shelves
/// wait for Morpha whatever Link holds.
#[test]
fn ice_arrows_open_what_red_ice_holds_and_never_the_frozen_shop() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    const KING_ZORA: u64 = Check::ZDKingZoraThawed.hash();
    const SHELF: u64 = Check::ZDShopItem1.hash();
    let game = |arrows: &[Setting]| crate::settings::NewGame {
        shop_slots: Some(crate::settings::ShopSlots::Eight),
        on: (arrows.iter().chain(&[Setting::NpcGifts]))
            .map(|s| s.to_string())
            .collect(),
        ..Default::default()
    };
    let checks = crate::holders::roster::dealt(&romfs, &game(&[])).unwrap();
    let book = crate::rules::Book::built_in().unwrap();
    let morpha = Beat::Morpha.id();
    let held = crate::logic::held::all_of(&game(&[]), &checks);
    // The checks an adult in the frozen domain gets holding everything
    // but the bottles and Morpha's defeat, unless told he has them.
    let gets = |arrows: &[Setting], bottles: bool, thawed: bool| -> BTreeSet<u64> {
        let left = |i: &str| {
            (thawed || i != morpha) && (bottles || !crate::bottles::is_bottle(&ItemName::of(i)))
        };
        let mut have = held.clone();
        have.items.retain(|i, _| left(i));
        if thawed {
            have.add(&morpha);
        }
        let ctx = crate::rules::Ctx::unrolled(&game(arrows));
        let world = World::build(&romfs, book, &ctx, &checks).unwrap();
        let kept = |s: &Source| left(&s.item);
        let (frozen, adult) = (map::ZORA_DOMAIN_ADULT.get(), Era::Adult);
        let from = (world.places.iter()).position(|p| p.0 == frozen && p.1 == adult);
        let from = [from.unwrap()];
        let play = world.play_in(&from, &|_| true, &kept, &have, &HashMap::new());
        let seen = world.seen_in(&from, &|_| true, &play.have);
        let got = (world.locations.iter()).filter(|l| {
            let era = world.places[l.place].1;
            era == Era::Adult && seen[l.place] && l.need.met(&play.have, era)
        });
        got.map(|l| l.hash).collect()
    };
    let arrows = [Setting::BlueFireArrows];
    let (off, on) = (gets(&[], false, false), gets(&arrows, false, false));
    let bottle = gets(&[], true, false);
    assert!(!off.contains(&KING_ZORA), "off is vanilla");
    assert!(on.contains(&KING_ZORA));
    let opened: Vec<_> = on.difference(&off).collect();
    assert!(opened.len() > 1, "the Ice Cavern's too: {opened:?}");
    assert!(on.is_subset(&bottle), "no more than a bottle opens");
    for (with, got) in [("arrows", &on), ("a bottle", &bottle)] {
        assert!(!got.contains(&SHELF), "{with} on the shop's ice");
    }
    assert!(
        gets(&[], false, true).contains(&SHELF),
        "Morpha's fall opens it"
    );
}

/// King Zora sits in a child's way to Zora's Fountain until he's shown
/// Ruto's letter, whatever else Link holds, or the setting moves him. The
/// adult's Domain has nothing in his spot.
#[test]
fn a_child_shows_king_zora_the_letter_before_the_fountain() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let new_game = crate::settings::NewGame::default();
    let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
    let letter = Item::RutosLetter.held().unwrap().get();
    let mut have = crate::logic::held::all_of(&new_game, &checks);
    have.items.remove(letter);
    // Which ages walk into the fountain. The Door of Time is open, or no
    // adult gets anywhere without the Sapphire behind him.
    let ages = |on: &[At], have: &Have| {
        let world = super::world(&romfs, &[on, &[DoorOfTime::Open.at()]].concat());
        let kept = |s: &Source| s.item != letter;
        let play = world.play_in(&[world.start], &|_| true, &kept, have, &HashMap::new());
        let seen = world.seen(&play.have);
        let age = |m: &MapName| {
            (world.places.iter().zip(&seen))
                .any(|(p, &seen)| seen && regions::map_of(&p.0) == m.get())
        };
        (age(map::ZORA_FOUNTAIN_CHILD), age(map::ZORA_FOUNTAIN_ADULT))
    };
    assert_eq!(ages(&[], &have), (false, true));
    assert_eq!(ages(&[At::On(Setting::KingZoraMoved)], &have), (true, true));
    have.add(letter);
    assert_eq!(ages(&[], &have), (true, true));
}

/// The Boss Rush's rest room chests: shut until Zelda is met and Sheik
/// has taught the Prelude, then each opens with its rush's monument,
/// the Spiritual Stones' after Barinade and the Five Sages' after the
/// five adult bosses. The Hero of Time's two never do.
#[test]
fn each_boss_rush_chest_opens_with_its_rush() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let world = super::world(&romfs, &[At::On(Setting::BossRushChests)]);
    let new_game = crate::settings::NewGame::default();
    let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
    let held = crate::logic::held::all_of(&new_game, &checks);
    let chests: [u64; 10] = [
        Check::DreamWorldBossRushChest1,
        Check::DreamWorldBossRushChest2,
        Check::DreamWorldBossRushChest3,
        Check::DreamWorldBossRushChest4,
        Check::DreamWorldBossRushChest5,
        Check::DreamWorldBossRushChest6,
        Check::DreamWorldBossRushChest7,
        Check::DreamWorldBossRushChest8,
        Check::DreamWorldBossRushChest9,
        Check::DreamWorldBossRushChest10,
    ]
    .map(|p| p.hash());
    let prelude = Event::PreludeScene.id();
    let barinade = Beat::Barinade.id();
    let sages = [
        Beat::PhantomGanon,
        Beat::Volvagia,
        Beat::Morpha,
        Beat::BongoBongo,
        Beat::Twinrova,
    ]
    .map(Beat::id);
    let done = [&sages[..], &[barinade.clone(), prelude.clone()]].concat();
    // Which chests Link gets holding everything but `done`, plus `with`.
    let open = |with: &[String]| {
        let mut have = held.clone();
        have.items.retain(|i, _| !done.contains(i));
        with.iter().for_each(|w| have.add(w));
        let kept = |s: &Source| !done.contains(&s.item);
        let from = [world.start];
        let play = world.play_in(&from, &|_| true, &kept, &have, &HashMap::new());
        let seen = world.seen(&play.have);
        (1..=chests.len())
            .filter(|&n| {
                (world.locations.iter()).any(|l| {
                    let era = world.places[l.place].1;
                    l.hash == chests[n - 1] && seen[l.place] && l.need.met(&play.have, era)
                })
            })
            .collect::<Vec<_>>()
    };
    let every = [&sages[..], std::slice::from_ref(&barinade)].concat();
    assert_eq!(open(&every), Vec::<usize>::new(), "before the Prelude");
    let prelude = [prelude];
    assert_eq!(open(&prelude), Vec::<usize>::new());
    assert_eq!(open(&[&prelude[..], &[barinade]].concat()), [1, 2, 3]);
    let five = [&sages[..], &prelude].concat();
    assert_eq!(open(&five), [4, 5, 6, 7, 8]);
    assert_eq!(open(&done), [1, 2, 3, 4, 5, 6, 7, 8]);
}

/// A Spiritual Stone or a dungeon medallion waits for its boss: its
/// room's door asks nothing, so walking in mustn't give it (#1391).
/// The Light Medallion is Rauru's, with no boss.
#[test]
fn each_dungeon_reward_waits_for_its_boss() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let world = super::world(&romfs, &[]);
    let new_game = crate::settings::NewGame::default();
    let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
    let all = crate::logic::held::all_of(&new_game, &checks);
    let beat = |id: &str| matches!(Deed::from_id(id), Some(Deed::Beat(_)));
    let mut unbeaten = all.clone();
    unbeaten.items.retain(|i, _| !beat(i));
    let from = [world.start];
    use crate::known::item::*;
    let rewards = [
        STONE_FOREST,
        STONE_FIRE,
        STONE_WATER,
        MEDAL_FOREST,
        MEDAL_FIRE,
    ];
    let rewards: Vec<&str> = (rewards.iter())
        .chain(&[MEDAL_WATER, MEDAL_SHADOW, MEDAL_SPIRIT])
        .map(|r| r.get())
        .collect();
    // The rewards held after play, beats from `sources` alone counting.
    let held = |have: &Have, sources: &dyn Fn(&Source) -> bool| -> Vec<&str> {
        let play = world.play_in(&from, &|_| true, sources, have, &HashMap::new());
        (rewards.iter().copied())
            .filter(|r| play.have.items.contains_key(*r))
            .collect()
    };
    let given = held(&unbeaten, &|s| !beat(&s.item));
    assert_eq!(given, Vec::<&str>::new(), "given with no boss beaten");
    assert_eq!(held(&all, &|_| true), rewards, "had once beaten");
}

/// The crater floor burns an adult without the Goron Tunic, over the gap,
/// off the Bolero pad and out of the Fire Temple alike, unless the trick
/// goes without it. The child can't wear one, so his copy asks none.
#[test]
fn the_crater_floor_asks_an_adult_for_the_goron_tunic_and_a_child_for_none() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    use crate::known::item::{ARMOR_ADULT_GORON, BOTTLE, OBJ_ARMOR_GORON};
    const ROCK: u64 = Check::DMCNearFireTempleRock1.hash();
    const RUPEE: u64 = Check::DMCPurpleRupee.hash();
    const SPIDER: u64 = Check::DMCGSBeanPatch.hash();
    let shuffled = [Setting::Rocks, Setting::GoldSkulltulas, Setting::LooseItems].map(At::On);
    let plain = super::world(&romfs, &shuffled);
    let trick = At::On(Setting::TrickNoGoronTunic);
    let trick = super::world(&romfs, &[&shuffled[..], &[trick]].concat());
    let tunics = [ARMOR_ADULT_GORON, OBJ_ARMOR_GORON];
    let kept = |s: &Source| tunics.iter().all(|t| *s.item != *t.get());
    // Whether Link gets `check` from `place` with `have`, and no tunic given
    // on the way.
    let gets = |world: &World, (place, era): (String, Era), have: &Have, check: u64| {
        let at = (world.places.iter()).position(|(p, e)| *p == place && *e == era);
        let from = [at.unwrap_or_else(|| panic!("no place {place}"))];
        let play = world.play_in(&from, &|_| true, &kept, have, &HashMap::new());
        play.reached.contains(&check)
    };
    let adult = map::DEATH_MOUNTAIN_CRATER_ADULT;
    let bare = crate::rules::holding(&[Item::Hookshot, Item::BombBag]);
    let song = [Item::Longshot, Item::FairyOcarina, Item::ScarecrowsSong];
    let song = crate::rules::holding(&song);
    // Goron City's side of the gap, the floor itself, where the pad and a
    // start land him, the temple, and the rim, where Pierre lifts him to his
    // platform with no floor crossed.
    for (from, bare, check) in [
        (format!("{adult}#01c"), &bare, ROCK),
        (format!("{adult}#01b"), &bare, ROCK),
        (map::FIRE_TEMPLE.to_string(), &bare, ROCK),
        (adult.to_string(), &song, RUPEE),
    ] {
        let from = (from, Era::Adult);
        let mut dressed = bare.clone();
        dressed.add(ARMOR_ADULT_GORON.get());
        assert!(!gets(&plain, from.clone(), bare, check), "{from:?}, bare");
        assert!(gets(&plain, from.clone(), &dressed, check), "{from:?}");
        assert!(gets(&trick, from.clone(), bare, check), "{from:?}, trick");
    }
    let pad = format!("{}#02b", map::DEATH_MOUNTAIN_CRATER_CHILD);
    // Bugs for the soil, and what beats the Skulltula.
    let mut kit = crate::rules::holding(&[Item::BombBag]);
    kit.add(BOTTLE.get());
    assert!(gets(&plain, (pad, Era::Child), &kit, SPIDER));
}

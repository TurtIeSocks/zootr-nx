//! What the game's own world plays like, built from the dump.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::slice;

use oot_api::{Check, Holds};
use zootr_game::known::item::{
    ARMOR_ADULT_GORON, BOTTLE, MEDAL_FIRE, MEDAL_FOREST, MEDAL_SHADOW, MEDAL_SPIRIT, MEDAL_WATER,
    MELODY_TIME_SONG, MELODY_ZELDA_LULLABY, OBJ_ARMOR_GORON, OCARINA_TIME, SCALE_GOLD,
    SCALE_SILVER, STONE_FIRE, STONE_FOREST, STONE_WATER,
};
use zootr_game::known::{ItemName, MapName, map};
use zootr_ids::bottles;
use zootr_ids::settings::{
    At, ChildStory, DoorOfTime, DoorSong, NewGame, Setting, ShopSlots, Words,
};
use zootr_ids::vocab::{Beat, Deed, Event, Item};
use zootr_logic::holders::roster;
use zootr_logic::logic::{Source, regions};
use zootr_logic::rules::{self, Ctx, Have};

use super::*;

#[test]
fn a_check_only_one_age_can_get_names_that_age() {
    if no_names() {
        return;
    }
    let world = world(&[]);
    // The Water Temple's fourth small key chest, underwater: Iron Boots.
    assert_eq!(
        world.only_child(Check::WaterTemple1FCentralBowTargetChest.hash()),
        Some(false)
    );
    assert_eq!(world.only_child(1), None, "no such check");
}

#[test]
fn a_check_no_age_can_get_is_never() {
    if no_names() {
        return;
    }
    let new_game = NewGame {
        on: Words::of([Setting::Crates]),
        ..Default::default()
    };
    let world = world_of(&new_game);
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
    if no_names() {
        return;
    }
    // The archery is a gift, dealt only with the gifts shuffled.
    let gifts = [At::On(Setting::NpcGifts)];
    let (world, gifts) = (world(&[]), world(&gifts));
    let new_game = NewGame::default();
    let checks = dealt(&new_game);
    let [card, requiem] =
        [Item::GerudoCard, Item::RequiemOfSpirit].map(|i| i.held().unwrap().get());
    let mut have = all_of(&new_game, &checks);
    have.items.remove(requiem);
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
    if no_names() {
        return;
    }
    const DESERT_CHEST: u64 = Check::WastelandChest.hash();
    let new_game = NewGame::default();
    let checks = dealt(&new_game);
    let [card, requiem] =
        [Item::GerudoCard, Item::RequiemOfSpirit].map(|i| i.held().unwrap().get());
    let mut have = all_of(&new_game, &checks);
    have.items.remove(card);
    // With songs off, Sheik teaches it at the Colossus itself.
    have.add(requiem);
    let gets = |on: &[At]| {
        let world = world(on);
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
    if no_names() {
        return;
    }
    const KING_ZORA: u64 = Check::ZDKingZoraThawed.hash();
    const SHELF: u64 = Check::ZDShopItem1.hash();
    let game = |arrows: &[Setting]| NewGame {
        shop_slots: Some(ShopSlots::Eight),
        on: (arrows.iter().chain(&[Setting::NpcGifts]))
            .map(|s| s.to_string())
            .collect(),
        ..Default::default()
    };
    let checks = roster::dealt(dump(), &game(&[])).unwrap();
    let morpha = Beat::Morpha.id();
    let held = all_of(&game(&[]), &checks);
    // The checks an adult in the frozen domain gets holding everything
    // but the bottles and Morpha's defeat, unless told he has them.
    let gets = |arrows: &[Setting], bottles: bool, thawed: bool| -> BTreeSet<u64> {
        let left =
            |i: &str| (thawed || i != morpha) && (bottles || !bottles::is_bottle(&ItemName::of(i)));
        let mut have = held.clone();
        have.items.retain(|i, _| left(i));
        if thawed {
            have.add(&morpha);
        }
        let ctx = Ctx::unrolled(&game(arrows));
        let world = built(&ctx, &checks);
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
    if no_names() {
        return;
    }
    let new_game = NewGame::default();
    let checks = dealt(&new_game);
    let letter = Item::RutosLetter.held().unwrap().get();
    let mut have = all_of(&new_game, &checks);
    have.items.remove(letter);
    // Which ages walk into the fountain. The Door of Time is open, or no
    // adult gets anywhere without the Sapphire behind him.
    let ages = |on: &[At], have: &Have| {
        let world = world(&[on, &[DoorOfTime::Open.at()]].concat());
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

/// Ruto's letter fills its bottle until King Zora has read it: a child who
/// can't get to him pops no Gold Skulltula from the bean soil with it.
#[test]
fn the_letter_s_bottle_holds_a_bug_once_king_zora_has_read_it() {
    if no_names() {
        return;
    }
    const SOIL: u64 = Check::KFGSBeanPatch.hash();
    let new_game = NewGame {
        on: Words::of([Setting::GoldSkulltulas]),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let world = world_of(&new_game);
    let letter = Item::RutosLetter.held().unwrap().get();
    // The ways to the Domain: the waterfall's song and the lake's dive.
    let ways = [
        MELODY_ZELDA_LULLABY.get(),
        SCALE_SILVER.get(),
        SCALE_GOLD.get(),
    ];
    let gets = |to_him: bool, letter_held: bool| {
        let left =
            |i: &str| !bottles::is_bottle(&ItemName::of(i)) && (to_him || !ways.contains(&i));
        let mut have = all_of(&new_game, &checks);
        have.items.retain(|i, _| left(i));
        if letter_held {
            have.add(letter);
        }
        let kept = |s: &Source| left(&s.item);
        let play = world.play_in(&[world.start], &|_| true, &kept, &have, &HashMap::new());
        let seen = world.seen(&play.have);
        (world.locations.iter()).any(|l| {
            let era = world.places[l.place].1;
            l.hash == SOIL && seen[l.place] && l.need.met(&play.have, era)
        })
    };
    assert!(!gets(true, false), "no bottle at all");
    assert!(!gets(false, true), "the letter, and no way to King Zora");
    assert!(gets(true, true), "King Zora reads it");
}

/// The Boss Rush's rest room chests: shut until Zelda is met and Sheik
/// has taught the Prelude, then each opens with its rush's monument,
/// the Spiritual Stones' after Barinade and the Five Sages' after the
/// five adult bosses. The Hero of Time's two never do.
#[test]
fn each_boss_rush_chest_opens_with_its_rush() {
    if no_names() {
        return;
    }
    let world = world(&[At::On(Setting::BossRushChests)]);
    let new_game = NewGame::default();
    let checks = dealt(&new_game);
    let held = all_of(&new_game, &checks);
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
        let got = got_without(&world, &held, &done, with);
        (1..=chests.len())
            .filter(|&n| got.contains(&chests[n - 1]))
            .collect::<Vec<_>>()
    };
    let every = [&sages[..], slice::from_ref(&barinade)].concat();
    assert_eq!(open(&every), Vec::<usize>::new(), "before the Prelude");
    let prelude = [prelude];
    assert_eq!(open(&prelude), Vec::<usize>::new());
    assert_eq!(open(&[&prelude[..], &[barinade]].concat()), [1, 2, 3]);
    let five = [&sages[..], &prelude].concat();
    assert_eq!(open(&five), [4, 5, 6, 7, 8]);
    assert_eq!(open(&done), [1, 2, 3, 4, 5, 6, 7, 8]);
}

/// The checks Link gets holding `held` but none of `done`, which no source
/// gives him either, plus `with`.
fn got_without(world: &World, held: &Have, done: &[String], with: &[String]) -> BTreeSet<u64> {
    let mut have = held.clone();
    have.items.retain(|i, _| !done.contains(i));
    with.iter().for_each(|w| have.add(w));
    let kept = |s: &Source| !done.contains(&s.item);
    let play = world.play_in(&[world.start], &|_| true, &kept, &have, &HashMap::new());
    let seen = world.seen(&play.have);
    (world.locations.iter())
        .filter(|l| seen[l.place] && l.need.met(&play.have, world.places[l.place].1))
        .map(|l| l.hash)
        .collect()
}

/// What breaks in the Dream World's rematch rooms: shut until a bed leads
/// there, then each room once its enemy is beaten outside. Ganondorf's
/// twelve pots never do, nor the pot in the Gerudo Thief's chained cell.
#[test]
fn dream_world_breakables_open_as_their_enemies_fall() {
    if no_names() {
        return;
    }
    // With Kakariko's gate open, a child without Gohma beaten still walks
    // from the Lost Woods, by Goron City and the trail, to a bed and Zelda.
    let on = [
        Setting::KakarikoGate,
        Setting::DreamBreakables,
        Setting::Pots,
        Setting::Crates,
        Setting::Grass,
    ]
    .map(At::On);
    let new_game = NewGame {
        on: Words::of(on),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let world = world_of(&new_game);
    let held = all_of(&new_game, &checks);
    let rooms: HashMap<u64, &str> = (checks.iter())
        .filter(|c| c.file.contains("/DreamWorld/"))
        .map(|c| (c.hash, zootr_game::placed::map_of(&c.file)))
        .collect();
    let sages = [
        Beat::PhantomGanon,
        Beat::Volvagia,
        Beat::Morpha,
        Beat::BongoBongo,
        Beat::Twinrova,
    ];
    let beats = [&[Beat::Gohma, Beat::Barinade][..], &sages].concat();
    let mut done: Vec<String> = beats.into_iter().map(Beat::id).collect();
    done.extend([Event::PreludeScene, Event::BeatGerudoThief].map(Event::id));
    // How many checks open in each room holding all but `without`: each of
    // `done` is held outright, so one lacking takes no other with it.
    let open = |without: &[String]| {
        let with: Vec<_> = (done.iter().filter(|d| !without.contains(d)))
            .cloned()
            .collect();
        let mut out: BTreeMap<&str, usize> = BTreeMap::new();
        for hash in got_without(&world, &held, &done, &with) {
            if let Some(room) = rooms.get(&hash) {
                *out.entry(room).or_default() += 1;
            }
        }
        out
    };
    let (gohma, wolfos) = ((map::GOHMA_STAGE.get(), 8), (map::WOLFOS_STAGE.get(), 3));
    let lizalfos = (map::LIZALFOS_STAGE.get(), 7);
    let thief = (map::GERUDO_THIEF_STAGE.get(), 4);
    assert_eq!(open(&[]), BTreeMap::from([gohma, wolfos, lizalfos, thief]));
    assert_eq!(open(&[Event::PreludeScene.id()]), BTreeMap::new());
    // Gohma's own rematch will do, without the Spiritual Stones' rush.
    assert_eq!(open(&[Beat::Barinade.id()])[gohma.0], gohma.1);
    let stones = [Beat::Gohma, Beat::Barinade].map(Beat::id);
    assert_eq!(open(&stones), BTreeMap::from([wolfos, lizalfos, thief]));
    let beaten = [Event::BeatGerudoThief.id()];
    assert_eq!(open(&beaten), BTreeMap::from([gohma, wolfos, lizalfos]));
}

/// A Spiritual Stone or a dungeon medallion waits for its boss: its
/// room's door asks nothing, so walking in mustn't give it (#1391).
/// The Light Medallion is Rauru's, with no boss.
#[test]
fn each_dungeon_reward_waits_for_its_boss() {
    if no_names() {
        return;
    }
    let world = world(&[]);
    let new_game = NewGame::default();
    let checks = dealt(&new_game);
    let all = all_of(&new_game, &checks);
    let beat = |id: &str| matches!(Deed::from_id(id), Some(Deed::Beat(_)));
    let mut unbeaten = all.clone();
    unbeaten.items.retain(|i, _| !beat(i));
    let from = [world.start];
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
/// off the Bolero pad and out of the Fire Temple alike, and so do the
/// Scarecrows' platforms over it, unless the trick goes without it. The
/// ledge on Goron City's side of the gap asks none, nor does the child's
/// copy: he can't wear one.
#[test]
fn the_crater_floor_asks_an_adult_for_the_goron_tunic_and_a_child_for_none() {
    if no_names() {
        return;
    }
    const ROCK: u64 = Check::DMCNearFireTempleRock1.hash();
    const RUPEE: u64 = Check::DMCPurpleRupee.hash();
    const POT: u64 = Check::DMCNearGCAdultPot1.hash();
    const SPIDER: u64 = Check::DMCGSBeanPatch.hash();
    let shuffled = [
        Setting::Rocks,
        Setting::GoldSkulltulas,
        Setting::LooseItems,
        Setting::Pots,
    ]
    .map(At::On);
    let plain = world(&shuffled);
    let trick = At::On(Setting::TrickNoGoronTunic);
    let trick = world(&[&shuffled[..], &[trick]].concat());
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
    let bare = rules::holding(&[Item::Hookshot, Item::BombBag]);
    let song = [Item::Longshot, Item::FairyOcarina, Item::ScarecrowsSong];
    let song = rules::holding(&song);
    // Goron City's side of the gap, for the floor, the floor itself, where
    // the pad and a start land him and Pierre lifts him to his platform,
    // and the temple.
    for (from, bare, check) in [
        (format!("{adult}#01c"), &bare, ROCK),
        (format!("{adult}#01b"), &bare, ROCK),
        (format!("{adult}#01b"), &song, RUPEE),
        (map::FIRE_TEMPLE.to_string(), &bare, ROCK),
    ] {
        let from = (from, Era::Adult);
        let mut dressed = bare.clone();
        dressed.add(ARMOR_ADULT_GORON.get());
        assert!(!gets(&plain, from.clone(), bare, check), "{from:?}, bare");
        assert!(gets(&plain, from.clone(), &dressed, check), "{from:?}");
        assert!(gets(&trick, from.clone(), bare, check), "{from:?}, trick");
    }
    // The ledge's own pot is out of the heat.
    let ledge = (format!("{adult}#01c"), Era::Adult);
    assert!(gets(&plain, ledge, &bare, POT), "the ledge asks no tunic");
    let pad = format!("{}#02b", map::DEATH_MOUNTAIN_CRATER_CHILD);
    // Bugs for the soil, and what beats the Skulltula.
    let mut kit = rules::holding(&[Item::BombBag]);
    kit.add(BOTTLE.get());
    assert!(gets(&plain, (pad, Era::Child), &kit, SPIDER));
}

/// Whether a child start with the Door of Time closed reaches an adult map
/// holding every item but `lacks`, where the story waits on `needs` and
/// `song` is what the door asks of its song.
fn grows_up(needs: ChildStory, song: DoorSong, lacks: &[&str]) -> bool {
    let mut new_game = NewGame {
        door: DoorOfTime::Closed,
        age: Era::Child,
        boss_moat: song == DoorSong::Played,
        songless_door: song == DoorSong::Unasked,
        ..NewGame::default()
    };
    new_game.on.insert(needs);
    let world = world_of(&new_game);
    let mut have = all_of(&new_game, &dealt(&new_game));
    // Each boss holds his own stone here, and one found elsewhere counts too.
    for stone in [STONE_FOREST, STONE_FIRE, STONE_WATER] {
        have.add(stone.get());
    }
    have.items.retain(|item, _| !lacks.contains(&item.as_ref()));
    let kept = |s: &Source| !lacks.contains(&s.item.as_ref());
    let play = world.play_in(&[world.start], &|_| true, &kept, &have, &HashMap::new());
    (world.places.iter().zip(world.seen(&play.have))).any(|(p, seen)| seen && p.1 == Era::Adult)
}

/// The Closed door opens after the moat scene, never before it, and once Link
/// has the Song of Time, with no ocarina to play it on. By Stones the scene
/// waits on each stone and no boss: a stone may lie anywhere. By Bosses it's
/// the other way round. An adult map's checks wait for the door (#1400).
#[test]
fn a_closed_door_waits_on_the_story_and_its_song() {
    if no_names() {
        return;
    }
    let moat = Deed::Event(Event::MoatScene).id();
    let bosses = [Beat::Gohma, Beat::KingDodongo, Beat::Barinade].map(|b| b.id());
    let bosses: Vec<&str> = bosses.iter().map(|b| &**b).collect();
    let stones = [STONE_FOREST, STONE_FIRE, STONE_WATER].map(|s| s.get());
    // Gohma still opens the way out of the forest.
    let by_stones = (ChildStory::Stones, &stones[..], &bosses[1..]);
    let by_bosses = (ChildStory::Bosses, &bosses[..], &stones[..]);
    for (needs, asked, spare) in [by_stones, by_bosses] {
        let held = |lacks: &[&str]| grows_up(needs, DoorSong::Held, lacks);
        assert!(held(&[&[OCARINA_TIME.get()], spare].concat()), "{needs:?}");
        for lack in [&[&*moat, MELODY_TIME_SONG.get()], asked].concat() {
            assert!(!held(&[lack]), "{needs:?} asks for {lack}");
        }
    }
}

/// A seed from when a Closed door asked for no song may hold the song behind
/// it.
#[test]
fn an_old_door_asks_for_no_song() {
    if no_names() {
        return;
    }
    let lacks = [MELODY_TIME_SONG.get(), OCARINA_TIME.get()];
    assert!(grows_up(ChildStory::Stones, DoorSong::Unasked, &lacks));
}

/// Adult Link puts the sword back with no boss beaten in a randomizer, or a
/// Closed door shuts him out of what the child still has to find. The game's
/// own pedestal waits on Phantom Ganon.
#[test]
fn a_closed_door_never_strands_the_adult() {
    if no_names() {
        return;
    }
    let boss = Beat::PhantomGanon.id();
    let back = |randomized: bool, beaten: bool| {
        let world = world_of(&NewGame {
            door: DoorOfTime::Closed,
            randomized,
            ..NewGame::default()
        });
        let at = |map: &str, era| {
            let place = |p: &(String, Era)| p.0 == map && p.1 == era;
            world.places.iter().position(place).unwrap()
        };
        let adult = at(map::MARKET_ADULT.get(), Era::Adult);
        let child = at(map::MARKET_CHILD.get(), Era::Child);
        let mut have = Have::default();
        if beaten {
            have.add(&boss);
        }
        let way = |e: &&Edge| e.from == Some(adult) && e.to == child;
        let way = world.edges.iter().find(way).expect("the pedestal's exit");
        way.need.met(&have, Era::Adult)
    };
    assert!(back(true, false));
    assert!(!back(false, false) && back(false, true));
}

/// A seed from before the stones did, and a game that's no randomizer, wait
/// on the bosses and the song.
#[test]
fn the_game_s_own_door_waits_on_the_bosses_and_the_song() {
    if no_names() {
        return;
    }
    let own = |lacks: &[&str]| grows_up(ChildStory::Bosses, DoorSong::Played, lacks);
    let stones = [STONE_FOREST, STONE_FIRE, STONE_WATER];
    assert!(own(&stones.map(|s| s.get())));
    for boss in [Beat::Gohma, Beat::KingDodongo, Beat::Barinade] {
        assert!(!own(&[&boss.id()]), "{boss:?}");
    }
    for item in [MELODY_TIME_SONG, OCARINA_TIME] {
        assert!(!own(&[item.get()]), "{item}");
    }
}

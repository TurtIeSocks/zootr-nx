//! What only a whole seed can show. Each mix of settings makes one, dealt
//! as the command line and the app deal it, and every question about that
//! mix is asked of it. What one function decides is tested beside it.
//!
//! A seed that comes back reaches every check logic can prove: the fill
//! throws out a try that doesn't, and gives up once its tries run out. How
//! often a mix does either is for `zootr probe seeds` to count.

use std::sync::Arc;

use oot_api::Check;
use ounce_romfs::Romfs;
use zootr_edits::carpenters;
use zootr_game::known::{ItemName, item};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::living::{self, Soul};
use zootr_ids::progressive::{Level, Lines};
use zootr_ids::settings::{
    BossKeys, DoorOfTime, DungeonEntrances, DungeonKeys, DungeonRewards, FortressKeys, IceTraps,
    KeyRings, LinksPocket, Logic, MapsCompasses, Setting, Settings, favorites,
};
use zootr_ids::vocab::Item;
use zootr_logic::holders::roster;
use zootr_logic::impossible::every_kind;
use zootr_logic::keys::maps;
use zootr_logic::logic::scope::Inside;
use zootr_logic::logic::{Data, World, held, worst};
use zootr_logic::rules::{Book, Ctx};
use zootr_logic::{check_names, keys};
use zootr_seed::boss_rewards;
use zootr_seed::generate::preview::preview;
use zootr_seed::generate::{Bench, Extras, Spot, bench};
use zootr_seed::layouts;

use crate::written::{Shared, every};

/// Seed 7 of the Randomizer favorite with `over` laid over it.
fn seed(romfs: &Romfs, over: Settings, extras: &Extras) -> Bench {
    let book = Arc::new(Book::load().unwrap());
    bench(romfs, 7, &favorites::randomizer_and(over), extras, &book).unwrap()
}

/// Which dungeon each check of `seed` is inside, on its own doors.
fn inside(romfs: &Romfs, seed: &Bench) -> Inside {
    let checks = roster::dealt(romfs, &seed.new_game).unwrap();
    let (book, ctx) = (Book::load().unwrap(), seed.new_game.ctx());
    Inside::of(&World::build(romfs, &book, &ctx, &checks).unwrap(), &checks)
}

/// What `seed` put at the check `hash`.
fn at(seed: &Bench, hash: u64) -> ItemName {
    let spot = seed.spots.iter().find(|s| s.hash == hash);
    ItemName::of(&spot.expect("a check of the seed").item)
}

fn is_reward(item: &ItemName) -> bool {
    boss_rewards::items().any(|i| i == item)
}

/// Every gift, song and reward in the pool.
fn every_gift() -> Settings {
    Settings::from([
        (Setting::NpcGifts, true.into()),
        (Setting::DungeonRewards, DungeonRewards::Anywhere.into()),
        (Setting::Songs, true.into()),
    ])
}

/// `settings` over every gift dealt.
fn with_gifts(settings: Settings) -> Settings {
    let mut all = every_gift();
    all.lay(settings);
    all
}

/// Every soul but the people of the quests': more than the favorite's pool
/// has rupees for, by more than the enemies nothing waits on.
#[test]
fn a_pool_short_of_room_starts_link_with_the_idle_souls() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let on = living::settings().filter(|&id| id != Setting::NpcSoulsQuests);
    let over: Settings = on.map(|id| (id, true.into())).collect();
    let seed = seed(&romfs, over, &Extras::default());
    let (started, dealt): (Vec<&Soul>, Vec<&Soul>) =
        living::waiting(&seed.new_game).partition(|s| seed.new_game.start.holds(s.item));
    let starts = |item: Item| started.iter().any(|s| s.item == item);
    // The last enemy in line, and a person after it.
    assert!(starts(Item::WallmasterSoul) && starts(Item::SwordTeacherSoul));
    // This seed's rules ask for these.
    let asked = [Item::KeeseSoul, Item::StalfosSoul, Item::RutoSoul];
    assert!(!asked.into_iter().any(starts));
    let copies = |s: &Soul| (seed.spots.iter().filter(|p| *s.actor == *p.item)).count();
    assert!(started.iter().all(|s| copies(s) == 0));
    assert!(dealt.iter().all(|s| copies(s) == 1));
}

#[test]
fn each_mix_of_settings_fills_a_seed() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let mixes = [
        Settings::new(),
        with_gifts(Settings::from([
            (Setting::Chests, false.into()),
            (Setting::ProgressiveItems, false.into()),
        ])),
        Settings::from([
            (Setting::DoorOfTime, DoorOfTime::Closed.into()),
            (Setting::Keys, DungeonKeys::Anywhere.into()),
        ]),
        Settings::from([
            (Setting::Keys, DungeonKeys::Anywhere.into()),
            (Setting::KeyRings, KeyRings::Random.into()),
        ]),
        Settings::from([
            (Setting::Keys, DungeonKeys::Anywhere.into()),
            (Setting::KeyRings, KeyRings::Random.into()),
            (Setting::BossKeys, BossKeys::Rings.into()),
        ]),
        with_gifts(Settings::from([
            (Setting::Keys, DungeonKeys::Anywhere.into()),
            (Setting::KeyRings, KeyRings::On.into()),
        ])),
        Settings::from([
            (Setting::Keys, DungeonKeys::Start.into()),
            (Setting::BossKeys, BossKeys::Start.into()),
            (Setting::FortressKeys, FortressKeys::Start.into()),
        ]),
    ];
    ounce_formats::par_map(&mixes, |mix| {
        let dealt = seed(&romfs, mix.clone(), &Extras::default());
        assert!(dealt.rounds > 1, "{mix:?}");
    });
}

#[test]
fn rewards_sit_with_their_givers_but_for_the_pockets_the_placed_and_the_excluded() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let bosses: Vec<u64> = (boss_rewards::givers().map(|g| g.hash()))
        .filter(|h| boss_rewards::NINTH != *h)
        .collect();
    let (placed, excluded) = (bosses[0], bosses[1]);
    let extras = Extras {
        place: [(placed, item::HOOKSHOT.to_string())].into(),
        exclude: vec![check_names::all()[&excluded].clone()],
        ..Extras::default()
    };
    let settings = Settings::from([
        (Setting::DungeonRewards, DungeonRewards::Bosses.into()),
        (Setting::LinksPocket, LinksPocket::Stone.into()),
        (Setting::NpcGifts, true.into()),
        (Setting::MapsCompasses, MapsCompasses::OwnDungeon.into()),
    ]);
    let dealt = seed(&romfs, settings, &extras);
    let stones = [item::STONE_FOREST, item::STONE_FIRE, item::STONE_WATER];
    assert!(stones.contains(&&at(&dealt, Check::LinksPocket.hash())));
    assert_eq!(at(&dealt, placed), *item::HOOKSHOT);
    for h in [excluded, boss_rewards::NINTH.hash()] {
        assert!(!is_reward(&at(&dealt, h)));
    }
    for &h in &bosses[2..] {
        assert!(is_reward(&at(&dealt, h)));
    }
    // The two pushed out still land.
    let rewards = (dealt.spots.iter()).filter(|s| is_reward(&ItemName::of(&s.item)));
    assert_eq!(rewards.count(), 9);
}

#[test]
fn a_seed_of_traps_and_fortress_keys_deals_both() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let settings = with_gifts(Settings::from([
        (Setting::IceTraps, IceTraps::Mayhem.into()),
        (Setting::FortressKeys, FortressKeys::Singles.into()),
    ]));
    let dealt = seed(&romfs, settings, &Extras::default());
    let items: Vec<ItemName> = dealt.spots.iter().map(|s| ItemName::of(&s.item)).collect();
    assert!(items.iter().any(zootr_content::ice_traps::is_trap));
    let keys: Vec<_> = (dealt.spots.iter())
        .filter(|s| keys::fortress() == *s.item)
        .collect();
    assert_eq!(keys.len(), 4);
    // The card waits on all four cells, so a key there locks itself in.
    assert!(keys.iter().all(|s| carpenters::CARD.get() != s.vanilla));
}

/// A seed with Zelda met and every rock a check: what no item reaches, and
/// what Link has been given before he starts.
fn met_and_rocks() -> Option<&'static Bench> {
    static SEED: Shared<Bench> = Shared::new();
    SEED.get(|| {
        let on = [Setting::MetZelda, Setting::Rocks];
        let settings = with_gifts(on.map(|id| (id, true.into())).into());
        Some(seed(
            &zootr_game::game::dev_dump()?,
            settings,
            &Extras::default(),
        ))
    })
}

#[test]
fn a_check_no_item_reaches_keeps_its_own() {
    let Some(dealt) = met_and_rocks() else {
        return;
    };
    // Past the big bridge in the child's map, which only an adult crosses.
    let rock = Check::GVNearBridgeChildRock.hash();
    let rock = dealt.spots.iter().find(|s| s.hash == rock).unwrap();
    assert!(rock.impossible && rock.kept, "{rock:?}");
    assert_eq!(rock.item, rock.vanilla);
    let moved = |s: &Spot| !s.impossible && s.item != s.vanilla;
    assert!(dealt.spots.iter().any(moved), "the rest still shuffle");
}

/// A second copy of a place, drawn as scenery, holds its twin's upgrade
/// too: shuffled, it would deal that upgrade twice.
#[test]
fn a_seed_deals_each_upgrade_once_for_each_of_its_levels() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let mut settings = every_kind();
    settings.set(Setting::ShuffleStickBag, true);
    settings.set(Setting::ShuffleNutBag, true);
    let seed = seed(&romfs, settings, &Extras::default());
    let dealt = |line: &[Level]| {
        let holds = |s: &&Spot| line.iter().any(|(drop, _)| **drop == *s.item);
        (seed.spots.iter().filter(|s| !s.impossible).filter(holds)).count()
    };
    let wrong: Vec<_> = Lines::of(&seed.new_game)
        .all()
        .map(|line| (line[0].0, line.len(), dealt(line)))
        .filter(|(_, levels, dealt)| levels != dealt)
        .collect();
    assert!(wrong.is_empty(), "(line, levels, dealt): {wrong:?}");
}

#[test]
fn zelda_met_gives_her_letter_and_deals_no_second_and_no_egg() {
    let Some(dealt) = met_and_rocks() else {
        return;
    };
    let letters = (dealt.spots.iter()).filter(|s| *item::ZELDA_LETTER == *s.item);
    let letters: Vec<_> = letters.collect();
    assert!(
        matches!(letters[..], [letter] if letter.given),
        "{letters:?}"
    );
    assert!(dealt.spots.iter().all(|s| *item::WEIRD_EGG != *s.item));
    let hers = [
        Check::HCSongFromImpa,
        Check::HCZeldasLetter,
        Check::HCMalonEgg,
    ];
    for check in hers {
        let spot = dealt.spots.iter().find(|s| s.hash == check.hash());
        assert!(spot.unwrap().given, "{check:?}");
    }
}

#[test]
fn maps_and_compasses_lie_where_their_setting_says() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let picks = [
        MapsCompasses::OwnDungeon,
        MapsCompasses::AnyDungeon,
        MapsCompasses::Overworld,
        MapsCompasses::Anywhere,
    ];
    let runs = [Logic::Glitchless, Logic::NoLogic].map(|l| picks.map(|p| (l, p)));
    ounce_formats::par_map(runs.as_flattened(), |&(logic, pick)| {
        let settings = Settings::from([
            (Setting::MapsCompasses, pick.into()),
            (Setting::Logic, logic.into()),
        ]);
        let dealt = seed(&romfs, settings, &Extras::default());
        let inside = inside(&romfs, &dealt);
        let mut copies = 0;
        let mut away = false;
        for s in &dealt.spots {
            let Some(home) = maps::dungeon(&ItemName::of(&s.item)) else {
                continue;
            };
            copies += 1;
            let at = inside.dungeon(s.hash);
            let own = at == Some(home);
            away |= !own;
            assert!(
                match pick {
                    MapsCompasses::OwnDungeon => own,
                    MapsCompasses::AnyDungeon => at.is_some(),
                    MapsCompasses::Overworld => at.is_none(),
                    _ => true,
                },
                "{logic:?} {pick:?}: {home}'s in {}",
                s.area
            );
        }
        assert_eq!(copies, 20, "{logic:?} {pick:?}");
        assert_eq!(
            away,
            pick != MapsCompasses::OwnDungeon,
            "{logic:?} {pick:?}"
        );
    });
}

/// With both on Own Dungeon, every small key, ring and boss key lies at a check
/// of its own dungeon, by the one list of them, however the keys come and
/// with logic or without.
#[test]
fn keys_kept_in_their_own_dungeon_lie_inside_it() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let rings = [KeyRings::On, KeyRings::Off, KeyRings::Random];
    let runs = [Logic::Glitchless, Logic::NoLogic].map(|l| rings.map(|r| (l, r)));
    ounce_formats::par_map(runs.as_flattened(), |&(logic, rings)| {
        let settings = Settings::from([
            (Setting::Keys, DungeonKeys::OwnDungeon.into()),
            (Setting::KeyRings, rings.into()),
            (Setting::BossKeys, BossKeys::OwnDungeon.into()),
            (Setting::Logic, logic.into()),
        ]);
        let dealt = seed(&romfs, settings, &Extras::default());
        let inside = inside(&romfs, &dealt);
        let modes = zootr_logic::keys::KeyModes::of(&dealt.new_game);
        let mut copies = 0;
        for s in &dealt.spots {
            let Some(home) = modes.pinned(&ItemName::of(&s.item)) else {
                continue;
            };
            copies += 1;
            let at = inside.dungeon(s.hash);
            assert_eq!(
                at,
                Some(home),
                "{logic:?} {rings:?}: {} in {}",
                s.item,
                s.area
            );
        }
        // Every key the modes deal is one the rows keep inside.
        assert_eq!(copies, modes.dealt().len(), "{logic:?} {rings:?}");
        assert!(copies >= 8 + 6, "{logic:?} {rings:?}: {copies}");
    });
}

/// A seed that lays a dungeon's small keys plays by that layout. With
/// chests the only spots, the Water Temple's keys and its ring take one.
/// Read back off what the seed's checks hold, the layout is where its
/// keys lie, the worst player can't break it, and with those keys held
/// back its rules shut what's past the temple's doors.
#[test]
fn keys_laid_inside_a_dungeon_open_it_by_their_layout() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let water = Dungeon::WaterTemple;
    ounce_formats::par_map(&[KeyRings::Off, KeyRings::On], |&rings| {
        let settings = Settings::from([
            (Setting::Keys, DungeonKeys::OwnDungeon.into()),
            (Setting::KeyRings, rings.into()),
        ]);
        let dealt = seed(&romfs, settings, &Extras::default());
        let new_game = &dealt.new_game;
        let checks = roster::dealt(&romfs, new_game).unwrap();
        let (book, ctx) = (Book::load().unwrap(), new_game.ctx());
        let mut data = Data::read(&romfs, &checks).unwrap();
        let world = World::from_data(&mut data, &book, &ctx, &checks).unwrap();
        let pick = layouts::Pick {
            book: &book,
            ctx: &ctx,
            world: &world,
            checks: &checks,
            new_game,
        };
        let laid = pick.laid(&data).unwrap();
        assert!(laid.contains(&water), "{rings:?}: {laid:?}");
        let at = layouts::held(&dealt.spots);
        let own = layouts::book(&mut data, &book, &ctx, &checks, new_game, &at).unwrap();
        let own = own.expect("a book of its own");
        for &d in &laid {
            let key = zootr_logic::keys::ring(d);
            let mut lying: Vec<u64> = (at.iter().filter(|(_, i)| **i == key.get()))
                .map(|(&hash, _)| hash)
                .collect();
            lying.sort_unstable();
            assert_eq!(worst::lying(&own, d), lying, "{rings:?} {d}");
            let mut trial = layouts::Trial::new(&world, &book, &ctx, d, &lying).unwrap();
            let all: Vec<usize> = (0..lying.len()).collect();
            assert!(trial.sound(&all), "{rings:?} {d}");
        }
        let world = World::from_data(&mut data, &own, &ctx, &checks).unwrap();
        let (start, inside) = (held::start(new_game), Inside::of(&world, &checks));
        let mut without = at.clone();
        for hash in worst::lying(&own, water) {
            without.insert(*hash, item::T_BOX_RUPEE_RED.get());
        }
        let [with, without] = [&at, &without].map(|at| world.play(&start, at).reached);
        let shut = |h: &&u64| inside.dungeon(**h) == Some(water);
        assert!(with.difference(&without).any(|h| shut(&h)), "{rings:?}");
    });
}

/// With Spare Small Keys on, the Water Temple and the Spirit Temple each
/// deal one key more than they have locks, and no other dungeon does.
/// Kept inside with chests the only spots, a Water Temple key then lies
/// at a check that asks every lock's key: one the pool without the spare
/// refuses.
#[test]
fn a_spare_key_lies_behind_every_lock_it_opens() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let settings = Settings::from([
        (Setting::Keys, DungeonKeys::OwnDungeon.into()),
        (Setting::SpareSmallKeys, true.into()),
    ]);
    let dealt = seed(&romfs, settings, &Extras::default());
    let lying = |d: Dungeon| {
        let key = zootr_logic::keys::ring(d);
        dealt.spots.iter().filter(move |s| s.item == key.get())
    };
    for d in keys::DUNGEONS {
        let spare = [Dungeon::WaterTemple, Dungeon::SpiritTemple].contains(&d);
        assert_eq!(lying(d).count() as u32, d.keys() + u32::from(spare), "{d}");
    }
    let today = layouts::spots(&romfs, &Book::load().unwrap(), 0).unwrap();
    let water = today.iter().find(|s| s.dungeon == Dungeon::WaterTemple);
    let water = water.expect("the Water Temple's spots");
    let behind = lying(water.dungeon).filter(|s| water.shut.contains(&s.hash));
    assert!(behind.count() > 0);
}

/// Each dungeon's small keys, lying where the vanilla game has them,
/// leave Link every check in the bare world however he spends them, and
/// a rule credits each. Two settings break that, which is why Vanilla
/// keys play by counting rules and the spend sim: Dungeon Shortcuts lets
/// the Shadow Temple's keys go where its last floor needs them, and with
/// Chests off the Fire Temple's loop door stays shut.
#[test]
fn vanilla_keys_leave_every_check_but_for_two_settings() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let book = Book::load().unwrap();
    let tried = |more: Settings| layouts::vanilla(&romfs, &book, more).unwrap();
    for v in tried(Settings::default()) {
        assert_eq!(v.lying.len() as u32, v.dungeon.keys(), "{}", v.dungeon);
        assert!(v.lost.is_empty() && v.gated.is_empty(), "{}", v.dungeon);
    }
    let breaks = [
        (Setting::DungeonShortcuts, true, Dungeon::ShadowTemple),
        (Setting::Chests, false, Dungeon::FireTemple),
    ];
    for (setting, value, broken) in breaks {
        let mut more = Settings::default();
        more.set(setting, value);
        for v in tried(more) {
            assert_eq!(v.lost.is_empty(), v.dungeon != broken, "{}", v.dungeon);
        }
    }
}

/// A small key set inside its dungeon by plando is part of the seed's
/// layout, and the rest are laid around it. With every key set where the
/// worst player gets stuck there's no layout left to draw, and the seed
/// fails by the dungeon's name.
#[test]
fn a_key_set_inside_its_dungeon_is_part_of_its_layout() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let (water, book) = (Dungeon::WaterTemple, Arc::new(Book::load().unwrap()));
    let key = zootr_logic::keys::ring(water);
    let settings = favorites::randomizer_and(Settings::from([(
        Setting::Keys,
        DungeonKeys::OwnDungeon.into(),
    )]));
    let set = |at: &[u64]| Extras {
        place: at.iter().map(|&hash| (hash, key.to_string())).collect(),
        ..Extras::default()
    };
    let dealt = |extras: &Extras| bench(&romfs, 7, &settings, extras, &book);
    let lying = |seed: &Bench| -> Vec<u64> {
        let keys = seed.spots.iter().filter(|s| s.item == key.get());
        keys.map(|s| s.hash).collect()
    };
    let own = dealt(&Extras::default()).unwrap();
    let first = lying(&own);
    assert_eq!(first.len(), 4, "{first:?}");
    let around = lying(&dealt(&set(&first[..1])).unwrap());
    assert!(
        around.contains(&first[0]) && around.len() == 4,
        "{around:?}"
    );
    // Four of the temple's checks the worst player can't get all of.
    let new_game = &own.new_game;
    let checks = roster::dealt(&romfs, new_game).unwrap();
    let ctx = new_game.ctx();
    let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
    let inside = Inside::of(&world, &checks);
    let within = own
        .spots
        .iter()
        .filter(|s| inside.dungeon(s.hash) == Some(water));
    let spots: Vec<u64> = within.map(|s| s.hash).collect();
    let mut trial = layouts::Trial::new(&world, &book, &ctx, water, &spots).unwrap();
    let stuck = (spots.windows(4).enumerate())
        .find(|(i, _)| !trial.sound(&[*i, i + 1, i + 2, i + 3]))
        .map(|(_, four)| four);
    let stuck = stuck.expect("four checks that strand a key");
    let lost = dealt(&set(stuck)).err().expect("no layout to draw");
    let lost = format!("{lost:#}");
    assert!(
        lost.contains("water-temple: no layout of its small keys"),
        "{lost}"
    );
}

/// The dungeons whose keys the Randomizer favorite with `over` lays,
/// before its doors are rolled: each shuffled door leads nowhere.
fn laid(romfs: &Romfs, over: Settings) -> Vec<Dungeon> {
    let new_game = zootr_edits::start_edits::new_game(&favorites::randomizer_and(over));
    let new_game = new_game.unwrap();
    let checks = roster::dealt(romfs, &new_game).unwrap();
    let (book, ctx) = (Book::load().unwrap(), Ctx::unrolled(&new_game));
    let data = Data::read(romfs, &checks).unwrap();
    let world = World::build(romfs, &book, &ctx, &checks).unwrap();
    let pick = layouts::Pick {
        book: &book,
        ctx: &ctx,
        world: &world,
        checks: &checks,
        new_game: &new_game,
    };
    pick.laid(&data).unwrap()
}

/// Keys anywhere, or a fill that reads no logic, lays no dungeon's keys.
/// How the seed's doors lead changes no pick: with every dungeon's door
/// shuffled and leading nowhere, the same dungeons take a layout.
#[test]
fn the_settings_alone_pick_the_dungeons_a_seed_lays() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let anywhere = (Setting::Keys, DungeonKeys::Anywhere.into());
    let inside = (Setting::Keys, DungeonKeys::OwnDungeon.into());
    let no_logic = (Setting::Logic, Logic::NoLogic.into());
    let doors = (
        Setting::ShuffleDungeonEntrances,
        DungeonEntrances::On.into(),
    );
    assert_eq!(laid(&romfs, Settings::from([anywhere])), []);
    let blind = Settings::from([inside.clone(), no_logic]);
    assert_eq!(laid(&romfs, blind), []);
    let own = laid(&romfs, Settings::from([inside.clone()]));
    assert!(own.contains(&Dungeon::WaterTemple), "{own:?}");
    assert_eq!(laid(&romfs, Settings::from([inside, doors])), own);
}

/// No fill keeps them there: the random deal trades what logic reads away
/// from them.
#[test]
fn a_seed_with_no_logic_leaves_filler_at_the_excluded_checks() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let extras = Extras {
        exclude: check_names::all().values().step_by(4).cloned().collect(),
        ..Extras::default()
    };
    let settings = Settings::from([(Setting::Logic, Logic::NoLogic.into())]);
    let dealt = seed(&romfs, settings, &extras);
    let checks = roster::dealt(&romfs, &dealt.new_game).unwrap();
    let (book, ctx) = (Book::load().unwrap(), Ctx::unrolled(&dealt.new_game));
    let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
    let needed = world.items();
    let excluded: Vec<&Spot> = dealt.spots.iter().filter(|s| s.excluded).collect();
    assert!(excluded.len() > 20, "{} excluded", excluded.len());
    for spot in excluded {
        assert!(!needed.contains(&*spot.item), "{spot:?}");
    }
}

/// What the app counts beside the settings is what a seed dealt from them
/// reports: its checks, and how many of them the shuffle moved.
#[test]
fn the_preview_counts_what_a_seed_deals() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let (over, extras) = (Settings::new(), Extras::default());
    let dealt = seed(&romfs, over.clone(), &extras);
    let said = preview(&romfs, &favorites::randomizer_and(over), &extras.place).unwrap();
    let kept = dealt.spots.iter().filter(|s| s.kept).count();
    assert_eq!(said.checks, dealt.spots.len(), "{said:?}");
    assert_eq!(said.shuffled, dealt.spots.len() - kept, "{said:?}");
    assert!(said.shuffled > 0 && kept > 0, "{said:?}");
}

/// The preview reads the checks with the doors where the vanilla game leaves
/// them, so its count holds with the doors shuffled too: a seed dealt from
/// the same settings moves the same checks.
#[test]
fn the_preview_counts_what_a_seed_deals_with_doors_shuffled() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let mut over = Settings::new();
    over.set(Setting::ShuffleDungeonEntrances, true);
    over.set(Setting::ShuffleOverworldEntrances, true);
    let extras = Extras::default();
    let dealt = seed(&romfs, over.clone(), &extras);
    let said = preview(&romfs, &favorites::randomizer_and(over), &extras.place).unwrap();
    let kept = dealt.spots.iter().filter(|s| s.kept).count();
    assert_eq!(said.checks, dealt.spots.len(), "{said:?}");
    assert_eq!(said.shuffled, dealt.spots.len() - kept, "{said:?}");
    assert!(said.real > 0 && said.real <= said.shuffled, "{said:?}");
}

/// One without a name of its own goes by its place and its holder, which
/// moves with them, and a YAML that names it breaks.
#[test]
fn every_check_dealt_has_a_name_of_its_own() {
    let Some(made) = every() else {
        return;
    };
    let unnamed = |s: &&Spot| check_names::of(s.hash).is_none();
    let unnamed: Vec<&Spot> = made.report.spots.iter().filter(unnamed).collect();
    assert!(unnamed.is_empty(), "{unnamed:#?}");
}

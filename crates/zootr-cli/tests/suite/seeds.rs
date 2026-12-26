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
use zootr_edits::{carpenters, narrowing};
use zootr_game::known::{AreaName, ItemName, item};
use zootr_ids::settings::{
    BossKeys, DoorOfTime, DungeonKeys, DungeonRewards, FortressKeys, IceTraps, LinksPocket, Logic,
    MapsCompasses, Setting, Settings, favorites,
};
use zootr_logic::holders::roster;
use zootr_logic::keys::maps;
use zootr_logic::logic::World;
use zootr_logic::rules::{Book, Ctx};
use zootr_logic::{check_names, keys};
use zootr_seed::boss_rewards;
use zootr_seed::generate::{Bench, Extras, Spot, bench};

use crate::written::{Shared, every};

/// Seed 7 of the Randomizer favorite with `over` laid over it.
fn seed(romfs: &Romfs, over: Settings, extras: &Extras) -> Bench {
    let book = Arc::new(Book::load().unwrap());
    bench(romfs, 7, &favorites::randomizer_and(over), extras, &book).unwrap()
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
            (Setting::Keys, DungeonKeys::Singles.into()),
        ]),
        Settings::from([(Setting::Keys, DungeonKeys::Mixed.into())]),
        Settings::from([
            (Setting::Keys, DungeonKeys::Mixed.into()),
            (Setting::BossKeys, BossKeys::Rings.into()),
        ]),
        with_gifts(Settings::from([(Setting::Keys, DungeonKeys::Rings.into())])),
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
        let mut copies = 0;
        let mut away = false;
        for s in &dealt.spots {
            let item = ItemName::of(&s.item);
            let Some(home) = maps::copy_name(&item, |a| a.to_string()) else {
                continue;
            };
            copies += 1;
            let area = AreaName::of(&s.area);
            let own = home.starts_with(area.get());
            away |= !own;
            assert!(
                match pick {
                    MapsCompasses::OwnDungeon => own,
                    MapsCompasses::AnyDungeon => narrowing::is_dungeon(&area),
                    MapsCompasses::Overworld => !narrowing::is_dungeon(&area),
                    _ => true,
                },
                "{logic:?} {pick:?}: {home} in {area}"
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

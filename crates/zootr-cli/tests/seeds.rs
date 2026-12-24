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
use zootr_ids::settings::{
    DoorOfTime, DungeonKeys, DungeonRewards, FortressKeys, IceTraps, LinksPocket, MapsCompasses,
    Setting, Settings, favorites,
};
use zootr_logic::rules::Book;
use zootr_logic::{check_names, keys};
use zootr_seed::boss_rewards;
use zootr_seed::generate::{Bench, Extras, bench};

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
        with_gifts(Settings::from([(Setting::Keys, DungeonKeys::Rings.into())])),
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

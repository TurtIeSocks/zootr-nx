//! The shipped rules over our own settings: what a soul, a door key or a Both
//! Ages toggle opens.

use std::collections::BTreeSet;

use oot_api::Ability;

use super::tests::ctx;
use super::{Book, Ctx, Have, holding};
use crate::buildings::{ACTORS, BUILDINGS};
use crate::known::ours::name;
use crate::known::{ItemName, item};
use crate::npcs::{self, NPCS};
use crate::settings::{At, NewGame, Setting, Settings, Trial, Trials, schema};
use crate::vocab::{Beat, Item};
use crate::world::Era;
use zootr_ids::living::{self, SOULS};

/// A new game with each of `on` turned on.
fn game(on: &[Setting]) -> NewGame {
    let settings: Settings = (on.iter()).map(|&id| (id, true.into())).collect();
    NewGame::from_settings(&settings).unwrap()
}

/// Each item with a Both Ages toggle: at its own age with the toggle
/// off, at either age with it on, and no other toggle opens it.
#[test]
fn each_both_ages_toggle_opens_its_item_to_the_other_age() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let cases = [
        (Ability::KokiriSword, Item::KokiriSword, Era::Child),
        (Ability::MasterSword, Item::MasterSword, Era::Adult),
        (Ability::BiggoronsSword, Item::BiggoronsSword, Era::Adult),
        (Ability::DekuShield, Item::DekuShieldChest, Era::Child),
        (Ability::MirrorShield, Item::MirrorShield, Era::Adult),
        (Ability::Bow, Item::Bow, Era::Adult),
        (Ability::Slingshot, Item::Slingshot, Era::Child),
        (Ability::Hammer, Item::MegatonHammer, Era::Adult),
        (Ability::Hookshot, Item::Hookshot, Era::Adult),
        (Ability::Longshot, Item::Longshot, Era::Adult),
        (Ability::Boomerang, Item::Boomerang, Era::Child),
        (Ability::Sticks, Item::StickBag, Era::Child),
        (Ability::IronBoots, Item::IronBoots, Era::Adult),
        (Ability::HoverBoots, Item::HoverBoots, Era::Adult),
        (Ability::ZoraTunic, Item::ZoraTunic, Era::Adult),
        (Ability::GoronTunic, Item::GoronTunic, Era::Adult),
        (Ability::SilverGauntlets, Item::SilverGauntlets, Era::Adult),
        (Ability::GoldGauntlets, Item::GoldenGauntlets, Era::Adult),
    ];
    let toggle = |ability: Ability| match ability {
        Ability::BiggoronsSword => "biggoron-sword",
        Ability::Sticks => "deku-sticks",
        Ability::GoldGauntlets => "golden-gauntlets",
        other => other.word(),
    };
    let every: Vec<_> = (schema().iter().map(|d| d.id))
        .filter(|id| id.word().starts_with("both-ages-"))
        .collect();
    for (ability, item, home) in cases {
        let word = format!("both-ages-{}", toggle(ability));
        let (ours, others): (Vec<_>, Vec<_>) = every.iter().partition(|t| t.word() == word);
        assert_eq!(ours.len(), 1, "no toggle {word}");
        let held = holding(&[item]);
        let eras = |on: Vec<Setting>| {
            let on: Vec<At> = on.into_iter().map(At::On).collect();
            let need = book.resolve(ability, &ctx(false, &on)).unwrap();
            [Era::Child, Era::Adult].map(|era| need.met(&held, era))
        };
        let home_only = [home == Era::Child, home == Era::Adult];
        assert_eq!(eras(vec![]), home_only, "{ability} off");
        assert_eq!(eras(others), home_only, "{ability} off, the rest on");
        assert_eq!(eras(ours), [true, true], "{ability} on");
    }
}

/// The Golden Gauntlets lift what the Silver do, so a child with either
/// toggle on lifts a silver rock in the Golden, and in the Silver only
/// with their own.
#[test]
fn a_child_lifts_silver_rocks_in_the_golden_gauntlets_too() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let (silver, gold) = (
        Setting::BothAgesSilverGauntlets,
        Setting::BothAgesGoldenGauntlets,
    );
    let lifts = |on: &[Setting], held| {
        let on: Vec<At> = on.iter().copied().map(At::On).collect();
        let need = (book.resolve(Ability::SilverGauntlets, &ctx(false, &on))).unwrap();
        need.met(&holding(&[held]), Era::Child)
    };
    for (on, in_silver, in_gold) in [
        (&[][..], false, false),
        (&[silver], true, true),
        (&[gold], false, true),
        (&[silver, gold], true, true),
    ] {
        assert_eq!(lifts(on, Item::SilverGauntlets), in_silver, "{on:?}");
        assert_eq!(lifts(on, Item::GoldenGauntlets), in_gold, "{on:?}");
    }
}

/// Each door's word is met with the doors unlocked, and with them
/// locked by its own key alone, at either age.
#[test]
fn each_door_asks_its_own_key() {
    needs_names!();
    let book = Book::built_in().unwrap();
    for b in &BUILDINGS {
        let met = |on: bool, have: &Have, era: Era| {
            let on = on.then_some(Setting::LockOverworldDoors);
            let game = game(on.as_slice());
            let need = book.resolve(b.word(), &Ctx::unrolled(&game)).unwrap();
            need.met(have, era)
        };
        let (mut own, mut others) = (Have::default(), Have::default());
        own.add(b.actor);
        (ACTORS.iter())
            .filter(|a| **a != b.actor)
            .for_each(|a| others.add(a));
        for era in [Era::Child, Era::Adult] {
            assert!(met(false, &Have::default(), era), "{}", b.item);
            assert!(!met(true, &others, era), "{}", b.item);
            assert!(met(true, &own, era), "{}", b.item);
        }
    }
}

/// Each soul's word is met while it isn't shuffled, and once it is, by that
/// soul alone.
#[test]
fn each_soul_s_word_asks_for_it_alone() {
    needs_names!();
    let book = Book::built_in().unwrap();
    for s in &SOULS {
        let met = |on: bool, have: &Have| {
            let settings = Settings::from([(s.setting, on.into())]);
            let game = NewGame::from_settings(&settings).unwrap();
            let need = book.resolve(s.word, &Ctx::unrolled(&game)).unwrap();
            need.met(have, Era::Child) && need.met(have, Era::Adult)
        };
        let (mut own, mut others) = (Have::default(), Have::default());
        own.add(s.actor);
        (living::ACTORS.iter())
            .filter(|a| **a != s.actor)
            .for_each(|a| others.add(a));
        assert!(met(false, &Have::default()), "{}", s.item);
        assert!(!met(true, &others), "{}", s.item);
        assert!(met(true, &own), "{}", s.item);
    }
}

/// What the table says rests on a person is there: each check has a rule,
/// and each item or event one vanilla source.
#[test]
fn what_rests_on_a_person_is_in_the_rules_once() {
    needs_names!();
    let book = Book::built_in().unwrap();
    for (n, rests) in NPCS
        .iter()
        .flat_map(|n| n.rests.iter().map(move |r| (n, r)))
    {
        match rests.what {
            npcs::What::Check(check) => {
                assert!(book.check(check.hash()).is_some(), "{check:?}")
            }
            what => {
                let id = what.id().unwrap();
                let sources = book.sources.iter().filter(|s| s.item == id).count();
                assert_eq!(sources, 1, "{}: {id}", n.soul.item);
            }
        }
    }
}

/// What beats each boss: the soul and the items that do it.
fn beaten() -> [(Beat, &'static ItemName, Era); 8] {
    [
        (Beat::Gohma, name::SOUL_GOHMA, Era::Child),
        (Beat::KingDodongo, name::SOUL_KING_DODONGO, Era::Child),
        (Beat::Barinade, name::SOUL_BARINADE, Era::Child),
        (Beat::PhantomGanon, name::SOUL_PHANTOM_GANON, Era::Adult),
        (Beat::Volvagia, name::SOUL_VOLVAGIA, Era::Adult),
        (Beat::Morpha, name::SOUL_MORPHA, Era::Adult),
        (Beat::BongoBongo, name::SOUL_BONGO_BONGO, Era::Adult),
        (Beat::Twinrova, name::SOUL_TWINROVA, Era::Adult),
    ]
}

/// Every boss's soul in [`beaten`].
fn souls() -> [&'static ItemName; 8] {
    beaten().map(|(_, soul, _)| soul)
}

/// Link holding every item a rule names but the souls.
fn all_but_souls() -> Have {
    let mut have = Have::default();
    let items = Item::all_held().map(|(_, a)| a.get());
    items
        .filter(|a| !souls().iter().any(|s| s == a) && name::SOUL_GANON != *a)
        .for_each(|a| have.add(a));
    have
}

/// With souls shuffled, each boss's defeat, its reward and its heart
/// wait for its own soul and no other. Unshuffled, none does.
#[test]
fn a_boss_falls_only_once_its_soul_is_held() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let (off, on) = (game(&[]), game(&[Setting::ShuffleBossSouls]));
    for (boss, soul, era) in beaten() {
        let source = (book.sources.iter()).find(|s| s.item == boss.id()).unwrap();
        let heart = format!("soul-{boss}");
        let gated: Vec<_> = (book.checks())
            .filter(|(_, c)| c.needs.to_string().contains(&heart))
            .map(|(_, c)| &c.needs)
            .collect();
        assert_eq!(gated.len(), 2, "{boss}'s reward and heart");
        for needs in gated.into_iter().chain([&source.expr]) {
            let met = |new_game: &NewGame, have: &Have| {
                let need = book.need(needs, &Ctx::unrolled(new_game)).unwrap();
                need.met(have, era)
            };
            let mut have = all_but_souls();
            assert!(met(&off, &have), "{boss}, souls unshuffled");
            let others = souls().into_iter().chain([name::SOUL_GANON]);
            others.filter(|s| *s != soul).for_each(|s| have.add(s));
            assert!(!met(&on, &have), "{boss} on the other souls");
            have.add(soul);
            assert!(met(&on, &have), "{boss} on its soul");
        }
    }
}

#[test]
fn unshuffled_souls_leave_their_words_true() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let words: BTreeSet<String> = beaten().iter().map(|(b, ..)| format!("soul-{b}")).collect();
    let held = |on: &[Setting], word: &str| {
        let need = book.resolve(word, &Ctx::unrolled(&game(on))).unwrap();
        need.met(&Have::default(), Era::Adult)
    };
    for word in &words {
        assert!(held(&[], word) && held(&[Setting::ShuffleGanonsSoul], word));
        assert!(!held(&[Setting::ShuffleBossSouls], word), "{word}");
    }
    assert!(held(
        &[Setting::ShuffleBossSouls],
        Ability::SoulGanon.word()
    ));
    assert!(!held(
        &[Setting::ShuffleGanonsSoul],
        Ability::SoulGanon.word()
    ));
    assert!(game(&[]).on.has(At::Off(Setting::ShuffleBossSouls)));
}

/// Each trial's word is met with the doors open, and with them barred by
/// its own medallion alone. The tower's asks all six then.
#[test]
fn each_trial_asks_its_own_medallion() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let trials = [
        (Ability::ForestTrialOpen, item::MEDAL_FOREST),
        (Ability::FireTrialOpen, item::MEDAL_FIRE),
        (Ability::WaterTrialOpen, item::MEDAL_WATER),
        (Ability::SpiritTrialOpen, item::MEDAL_SPIRIT),
        (Ability::ShadowTrialOpen, item::MEDAL_SHADOW),
        (Ability::LightTrialOpen, item::MEDAL_LIGHT),
    ];
    for (word, own) in trials {
        let met = |on: bool, have: &Have| {
            let on = on.then_some(Setting::TrialsNeedMedallions);
            let game = game(on.as_slice());
            let need = book.resolve(word, &Ctx::unrolled(&game)).unwrap();
            need.met(have, Era::Adult)
        };
        let (mut mine, mut others) = (Have::default(), Have::default());
        mine.add(own);
        (trials.iter())
            .filter(|(_, m)| *m != own)
            .for_each(|(_, m)| others.add(m));
        assert!(met(false, &Have::default()), "{word:?}");
        assert!(!met(true, &others), "{word:?}");
        assert!(met(true, &mine), "{word:?}");
    }
}

/// The barrier asks for the medallion of each trial the seed leaves up,
/// and of no other: with none up, for nothing.
#[test]
fn the_barrier_asks_only_for_the_standing_trials() {
    needs_names!();
    let book = Book::built_in().unwrap();
    // In `Trial::ALL`'s order.
    let trials = [
        (Ability::LightTrialCleared, item::MEDAL_LIGHT),
        (Ability::ForestTrialCleared, item::MEDAL_FOREST),
        (Ability::WaterTrialCleared, item::MEDAL_WATER),
        (Ability::ShadowTrialCleared, item::MEDAL_SHADOW),
        (Ability::FireTrialCleared, item::MEDAL_FIRE),
        (Ability::SpiritTrialCleared, item::MEDAL_SPIRIT),
    ];
    for count in 0..=6 {
        for seed in 0..10 {
            let settings = Settings::from([
                (Setting::GanonsTrials, Trials::Number.into()),
                (Setting::GanonsTrialsCount, count.into()),
                (Setting::TrialsNeedMedallions, true.into()),
            ]);
            let game = NewGame {
                seed,
                ..NewGame::from_settings(&settings).unwrap()
            };
            let ctx = Ctx::unrolled(&game);
            let down = game.trials_down();
            // With nothing held, only a cleared trial is met.
            for (trial, (word, _)) in Trial::ALL.into_iter().zip(trials) {
                let need = book.resolve(word, &ctx).unwrap();
                let met = need.met(&Have::default(), Era::Adult);
                assert_eq!(met, down.contains(&trial), "{word:?} on {seed}");
            }
            let barrier = book.resolve("trials-cleared", &ctx).unwrap();
            let met = barrier.met(&Have::default(), Era::Adult);
            assert_eq!(met, count == 0, "{count} on {seed}");
        }
    }
}

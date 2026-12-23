//! The shipped rules over our own items: what a soul, a door key or a Both
//! Ages toggle opens.

use std::collections::BTreeSet;

use oot_api::Ability;

use super::{Book, Ctx, Have, holding};
use crate::buildings::{BUILDINGS, NAMES};
use crate::known::Name;
use crate::known::ours::name;
use crate::settings::{At, NewGame, Setting, Settings};
use crate::vocab::{Beat, Item};
use crate::world::Era;

/// A new game with each of `on` turned on.
fn game(on: &[Setting]) -> NewGame {
    let settings: Settings = (on.iter()).map(|&id| (id, true.into())).collect();
    NewGame::from_settings(&settings).unwrap()
}

/// The Golden Gauntlets lift what the Silver do, so a child with either
/// toggle on lifts a silver rock in the Golden, and in the Silver only
/// with their own.
#[test]
fn a_child_lifts_silver_rocks_in_the_golden_gauntlets_too() {
    needs_names!();
    let book = Book::load().unwrap();
    let (silver, gold) = (
        Setting::BothAgesSilverGauntlets,
        Setting::BothAgesGoldenGauntlets,
    );
    let lifts = |on: &[Setting], held| {
        let ctx = Ctx {
            progressive: false,
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Ctx::for_checks()
        };
        let need = book.resolve(Ability::SilverGauntlets, &ctx).unwrap();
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
    let book = Book::load().unwrap();
    for b in &BUILDINGS {
        let met = |on: bool, have: &Have, era: Era| {
            let on = on.then_some(Setting::LockOverworldDoors);
            let game = game(on.as_slice());
            let need = book.resolve(b.word(), &Ctx::unrolled(&game)).unwrap();
            need.met(have, era)
        };
        let (mut own, mut others) = (Have::default(), Have::default());
        own.add(b.actor);
        (NAMES.iter())
            .filter(|n| **n != b.actor)
            .for_each(|n| others.add(n));
        for era in [Era::Child, Era::Adult] {
            assert!(met(false, &Have::default(), era), "{}", b.item);
            assert!(!met(true, &others, era), "{}", b.item);
            assert!(met(true, &own, era), "{}", b.item);
        }
    }
}

/// What beats each boss: the soul and the items that do it.
fn beaten() -> [(Beat, &'static Name, Era); 8] {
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
fn souls() -> [&'static Name; 8] {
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
    let book = Book::load().unwrap();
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
    let book = Book::load().unwrap();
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

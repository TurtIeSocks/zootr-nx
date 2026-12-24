//! The Dev map's bench: a seed dealt in memory, with no mod written.

use std::sync::Arc;

use oot_api::{Ability, Check};
use zootr_game::gamedata::GameData;
use zootr_ids::settings::{Settings, favorites};
use zootr_logic::rules::Book;
use zootr_logic::rules::data::tree;
use zootr_seed::generate::{Extras, Spot, bench};
use zootr_seed::standing::Standing;

use crate::written;

#[test]
fn a_bench_deals_what_generate_installs() {
    let Some(every) = written::every() else {
        return;
    };
    let book = Arc::new(Book::load().unwrap());
    let bench = bench(&every.romfs, 7, &every.settings, &every.extras, &book).unwrap();
    let report = &every.report;
    // Each check's card reads its rule: the bench words it as a seed does.
    let read = |s: &Spot| {
        (
            s.hash,
            s.item.clone(),
            s.round,
            s.hero,
            s.need_words.clone(),
        )
    };
    let all = |spots: &[Spot]| spots.iter().map(read).collect::<Vec<_>>();
    assert_eq!(all(&bench.spots), all(&report.spots));
    assert!(bench.spots.iter().all(|s| !s.need_words.is_empty()));
    assert_eq!(bench.events, report.events);
    assert!(bench.rounds > 1 && bench.spots.iter().any(|s| s.hero));
    assert_eq!(bench.opened.len(), bench.reached.len());
}

/// The built-in book with Cuccos added to what `explosives` takes, as an
/// edit to a rule file in the Dev app would have it.
fn edited_book() -> Arc<Book> {
    let (from, to) = (
        r#"needs = "bombs or bombchus""#,
        r#"needs = "bombs or bombchus or item:cucco""#,
    );
    let files = tree().iter();
    let files: Vec<(&str, String)> = files.map(|(p, t)| (*p, t.replace(from, to))).collect();
    assert!(files.iter().any(|(_, t)| t.contains(to)));
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (*p, t.as_str())).collect();
    Arc::new(Book::from_tree(&files).unwrap())
}

/// The checks' rules and the ways in on their cards.
#[test]
fn a_bench_reads_its_cards_with_the_book_it_was_played_with() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let book = edited_book();
    let settings = favorites::randomizer();
    let bench = bench(&romfs, 7, &settings, &Extras::default(), &book).unwrap();
    let gd = GameData::load(&romfs).unwrap();
    let standing = Standing::dealt(&romfs, &book, &bench.new_game, &bench.spots, &gd).unwrap();
    let ways_in = |hash: u64| standing.details(hash).steps.into_iter().map(|s| s.words);
    let rules = bench.spots.iter().map(|s| s.need_words.clone());
    let said: Vec<String> = rules
        .chain(bench.spots.iter().flat_map(|s| ways_in(s.hash)))
        .map(|words| words.to_lowercase())
        .collect();
    let explosives = Ability::Explosives.word();
    assert!(said.iter().any(|w| w.contains(explosives)));
    // How the built-in book reads the edited rule.
    let built_in = format!("{explosives} or wake-up cucco");
    let built_in: Vec<_> = said.iter().filter(|w| w.contains(&built_in)).collect();
    assert!(built_in.is_empty(), "{built_in:?}");
    // The trail's chest asks for the cracked wall on the way in, though at
    // the chest it takes nothing.
    let walled: Vec<String> = ways_in(Check::DMTChest.hash()).collect();
    assert!(walled.iter().any(|w| w.contains(explosives)), "{walled:?}");
}

/// It has no fill, but its spheres still run.
#[test]
fn a_vanilla_bench_still_plays() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let extras = Extras {
        vanilla: true,
        ..Extras::default()
    };
    let book = Arc::new(Book::load().unwrap());
    let bench = bench(&romfs, 7, &Settings::new(), &extras, &book).unwrap();
    assert!(bench.spots.iter().all(|s| s.item == s.vanilla));
    assert!(bench.rounds > 1 && !bench.reached.is_empty());
}

//! What a seed says of itself: its report and its spoiler.

use std::collections::{BTreeSet, HashSet};

use ounce_formats::par_join;
use zootr_game::progress::Step;
use zootr_logic::check_names;
use zootr_seed::generate::{IMPOSSIBLE, Spot};
use zootr_seed::icons::icons;

use crate::written;

#[test]
fn the_same_seed_and_settings_make_the_same_mod() {
    let again = || written::every_anew("suite-again");
    let (Some(first), Some(again)) = par_join(written::every, again) else {
        return;
    };
    assert!(first.paths().eq(again.paths()));
    for rel in first.paths() {
        assert!(first.raw(rel) == again.raw(rel), "{rel} differs");
    }
    assert!(first.report == again.report, "the reports differ");
    assert!(first.spoiler == again.spoiler, "the spoilers differ");
    // The lights and the rest of what only shows come after it.
    let icons = icons(7, &first.settings, &first.extras);
    assert!(first.spoiler.starts_with(&first.report.spoiler(&icons)));
}

#[test]
fn a_seed_goes_through_its_steps_in_order() {
    let Some(off) = written::off() else {
        return;
    };
    use Step::*;
    let writing = [Events, Text, Items, Models, Pickups, Maps, Looks];
    let steps = [&[Checks, Logic, Placing][..], &writing, &[Spoiler]].concat();
    assert_eq!(off.steps, steps);
}

#[test]
fn the_exclusion_list_marks_its_checks_alone() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let marked = every.report.spots.iter().filter(|s| s.excluded);
    let marked: HashSet<u64> = marked.map(|s| s.hash).collect();
    assert_eq!(marked, written::EXCLUDED.map(|c| c.hash()).into());
    let said: BTreeSet<&str> = every.report.excluded.iter().map(String::as_str).collect();
    let names = written::EXCLUDED.map(|c| check_names::of(c.hash()).unwrap());
    assert_eq!(said, names.into());
    assert!(off.report.excluded.is_empty());
}

#[test]
fn each_spot_keeps_its_round_its_rule_and_whether_the_way_needs_it() {
    let Some(every) = written::every() else {
        return;
    };
    let report = &every.report;
    let rounds: BTreeSet<u16> = (report.spots.iter().filter_map(|s| s.round))
        .chain(report.events.iter().map(|e| e.round))
        .collect();
    let last = *rounds.last().unwrap();
    assert_eq!(rounds, (1..=last).collect(), "from 1 without gaps");
    let heroes: Vec<&Spot> = report.spots.iter().filter(|s| s.hero).collect();
    assert!(!heroes.is_empty() && heroes.iter().all(|s| s.round.is_some()));
    assert!(report.spots.iter().any(|s| !s.need_items.is_empty()));
    for s in report.spots.iter().filter(|s| s.round.is_some()) {
        assert!(!s.need.is_empty(), "{} has no rule", s.name());
        assert!(s.need_items.iter().all(|i| s.need.contains(i.as_str())));
        // Every key dealt is a copy that says its dungeon.
        assert!(!s.need.contains("small-key"), "{}", s.need);
    }
    let left = format!("\n{IMPOSSIBLE}\n");
    for part in ["\nWay of the Hero\n", "\nPlaythrough\n  Round 1\n", &left] {
        assert!(every.spoiler.contains(part), "{part}");
    }
}

use std::collections::BTreeSet;

use zootr_ids::settings::{Setting, Settings};
use zootr_seed::ap_seed::deal::{Dealt, base};
use zootr_seed::ap_seed::no_row::app_reads_off;
use zootr_seed::ap_seed::options::turns_on;

use super::*;

/// What `new_game` starts with that `world`'s rules can ask for: its
/// items, and each flag one of them names.
fn asked(new_game: &NewGame, world: &World) -> (Have, BTreeSet<String>) {
    let start = held::start(new_game);
    let mut flags = BTreeSet::new();
    let edges = world.edges.iter().map(|e| &e.need);
    let checks = world.locations.iter().map(|l| &l.need);
    let sources = world.sources.iter().map(|s| &s.need);
    let goal = world.goal.iter().map(|(_, need)| need);
    for need in edges.chain(checks).chain(sources).chain(goal) {
        need.flags(&mut flags);
    }
    assert!(!flags.is_empty(), "no rule names a flag");
    let held = flags.into_iter().filter(|f| start.flag(f));
    let held = held.map(str::to_owned).collect();
    (start, held)
}

/// The AP export builds no seed for a setting only the app reads, so none
/// may change what's dealt, what Link starts with that a rule asks for, or
/// what the rules ask. One that turns others on counts as those.
#[test]
fn a_setting_only_the_app_reads_changes_no_logic_and_no_pool() {
    if no_names() {
        return;
    }
    let mut plain = base();
    let children = app_reads_off().flat_map(|(id, _)| turns_on(id));
    plain.extend(children.map(|child| (child, true.into())));
    let mut off = base();
    off.extend(app_reads_off());

    let dealt = |settings: &Settings| Dealt::new(dump(), settings).unwrap();
    let (plain, off) = (dealt(&plain), dealt(&off));
    assert!(off.new_game.on.has(Setting::RutoInJabu));
    assert_eq!(off.free, plain.free);
    assert_eq!(off.kept, plain.kept);
    assert_eq!(off.before, plain.before);
    assert_eq!(off.pool, plain.pool);

    let world = |d: &Dealt| built(&Ctx::new(&d.new_game, &Entrances::default()), &d.checks);
    let (plain_world, off_world) = (world(&plain), world(&off));
    // Not `assert_eq`: a whole graph printed twice says nothing.
    assert!(off_world.graph == plain_world.graph);
    let (had, had_flags) = asked(&plain.new_game, &plain_world);
    let (has, has_flags) = asked(&off.new_game, &off_world);
    assert_eq!(has.items, had.items);
    assert_eq!(has_flags, had_flags);
}

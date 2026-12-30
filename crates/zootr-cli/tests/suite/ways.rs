//! A seed whose doors, ways and starts move. How they roll is tested beside
//! the roll.

use std::collections::BTreeSet;

use oot_api::Placement;
use zootr_content::ice_traps;
use zootr_game::flows::{self, BANC_CHANGE};
use zootr_game::known::{ItemName, field, flow, item};
use zootr_game::progress::{Run, Step};
use zootr_game::world::Era;
use zootr_logic::entrances::{Kind, Table};
use zootr_seed::generate::{Door, DoorKind, Report, Spot, frozen};

use crate::written;

#[test]
fn the_report_lists_each_shuffled_way_once_each_way() {
    let Some(ways) = written::ways() else {
        return;
    };
    let table = Table::read(&ways.romfs).unwrap();
    let overworld = table.of_kind(Kind::Overworld).count();
    let doors = &ways.report.entrances;
    for (kind, count) in [
        (DoorKind::Dungeon, 11),
        (DoorKind::Boss, 8),
        (DoorKind::Overworld, overworld),
    ] {
        let of_kind: Vec<&Door> = doors.iter().filter(|d| d.kind == kind).collect();
        assert_eq!(of_kind.len(), count, "{kind:?}");
        let to: BTreeSet<&str> = of_kind.iter().map(|d| &*d.dungeon).collect();
        assert_eq!(to.len(), count, "{kind:?}: each arrival taken once");
        assert!(of_kind.iter().any(|d| d.id != d.dungeon), "{kind:?} moved");
    }
    assert_eq!(doors.len(), 11 + 8 + overworld);
    assert!((doors.iter()).any(|d| d.name() == "Fire Temple to Volvagia's Room"));
    for door in doors {
        assert!(ways.spoiler.contains(&door.name()), "{}", door.name());
    }
}

/// Whoever the Gerudo catch lands where their fortress's gate leads, by the
/// event that marks the way found, and never in the valley outside it.
#[test]
fn the_gerudo_throw_link_out_through_their_gate() {
    let Some(ways) = written::ways() else {
        return;
    };
    let valley = field::GERUDO_VALLEY_FROM_GERUDO_FORTRESS.get();
    for name in [flow::SAGE_OF_SPIRIT, flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER] {
        let flow = ways.flow(name);
        let to = flows::events(&flow, BANC_CHANGE);
        assert!(!to.is_empty(), "{name}");
        for (_, params) in to {
            assert_ne!(flows::param(params, field::NEXT_START_POS), Some(valley));
            let boots = flows::param(params, field::BOOT_EVENT_NAME);
            assert!(boots.is_some_and(|b| !b.is_empty()), "{name}");
        }
    }
}

#[test]
fn a_seed_rolls_its_doors_until_logic_can_beat_them_in_one_step() {
    let Some(ways) = written::ways() else {
        return;
    };
    let rolled = ways.details.iter().any(|d| d.starts_with("door layout "));
    assert!(rolled, "{:?}", ways.details);
    let looked = ways.steps.iter().filter(|s| **s == Step::Logic).count();
    assert_eq!(looked, 1, "{:?}", ways.steps);
}

#[test]
fn each_age_starts_where_the_report_says() {
    let (Some(ways), Some(every)) = (written::ways(), written::every()) else {
        return;
    };
    let spawns = &ways.report.spawns;
    assert!(!spawns.is_vanilla());
    for (age, era) in [("Child", Era::Child), ("Adult", Era::Adult)] {
        let name = &spawns.of(era).name;
        assert!(ways.spoiler.contains(&format!("{age} spawn")));
        assert!(ways.report.return_to.contains(&(age.into(), name.clone())));
    }
    // Off, nothing moves.
    let still = &every.report;
    assert!(still.spawns.is_vanilla() && still.entrances.is_empty());
}

/// Under another seed number, whose fill would draw another seed, and from
/// a report with a crate that was a check when it was made.
#[test]
fn a_seed_built_again_from_its_report_keeps_what_it_says() {
    let Some(ways) = written::ways() else {
        return;
    };
    let made = &ways.report;
    let mut report = made.clone();
    report.spots.push(Spot {
        hash: Placement::DMCGSLateCrate.hash(),
        item: item::OBJ_HEART.to_string(),
        ..Default::default()
    });
    let dir = scratch::dir("suite-frozen");
    let again = frozen(
        &ways.romfs,
        &dir,
        8,
        &ways.settings,
        &ways.extras,
        &report,
        &Run::silent(),
    )
    .unwrap();
    // A trap's disguise is drawn again, from the seed: it stays a trap.
    let item = |s: &Spot| match ItemName::of(&s.item) {
        held if ice_traps::is_trap(&held) => ice_traps::pooled(),
        held => held,
    };
    let items = |r: &Report| -> BTreeSet<(u64, ItemName, bool)> {
        let spots = r.spots.iter();
        spots.map(|s| (s.hash, item(s), s.excluded)).collect()
    };
    let held = items(made);
    assert!(held.iter().any(|(_, i, _)| ice_traps::is_trap(i)));
    assert!(held.iter().any(|(.., excluded)| *excluded));
    assert_eq!(items(&again), held);
    assert_eq!(again.entrances, made.entrances);
    assert_eq!(again.spawns, made.spawns);
    assert_eq!(again.stones, made.stones);
    assert_eq!(again.start, made.start);
}

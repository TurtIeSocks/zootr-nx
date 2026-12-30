//! What the night sweep, its drills and the gauntlet make of a whole seed.
//! How one spot is planned, and what a round pins, is tested beside each.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use oot_api::Check;
use zootr_edits::{cows, scrubs};
use zootr_game::checks::CHEST;
use zootr_game::known::{AreaName, MapName, item};
use zootr_game::placed::{self, Pose};
use zootr_live::dev;
use zootr_live::sweep::drills::{DRILLS, Drill, matched};
use zootr_live::sweep::gauntlet::cast::{Cast, NO_TRIGGER, kind_of};
use zootr_live::sweep::gauntlet::grid::{Cell, HOLDERS, Run};
use zootr_live::sweep::gauntlet::loads;
use zootr_live::sweep::gauntlet::{self, Pin};
use zootr_live::sweep::night;
use zootr_live::sweep::plan::{Planned, Trigger};
use zootr_logic::rules::Book;
use zootr_seed::generate::bench;

use crate::written::{Shared, every};

/// [`every`]'s spots, as a night of the sweep plans them.
fn planned() -> Option<&'static [Planned]> {
    static PLANNED: Shared<Vec<Planned>> = Shared::new();
    let planned = PLANNED.get(|| {
        let every = every()?;
        let places = dev::places(&every.romfs).unwrap();
        Some(night::planned(&every.romfs, &every.report.spots, &places).unwrap())
    });
    planned.map(Vec::as_slice)
}

#[test]
fn a_seeds_spots_are_each_planned_in_order() {
    let (Some(every), Some(planned)) = (every(), planned()) else {
        return;
    };
    let spots = &every.report.spots;
    assert_eq!(planned.len(), spots.len());
    assert!(planned.iter().zip(spots).all(|(p, s)| p.spot == *s));
    let kinds: BTreeSet<&str> = planned.iter().map(|p| night::kind(&p.trigger)).collect();
    assert_eq!(
        kinds,
        ["lure", "open", "play", "shoot", "skip", "slay", "talk"].into()
    );
}

#[test]
fn nearly_every_chest_opens_from_a_landing_inside_its_map() {
    let (Some(every), Some(planned)) = (every(), planned()) else {
        return;
    };
    let mut areas: HashMap<AreaName, BTreeMap<MapName, HashMap<u64, Pose>>> = HashMap::new();
    let (mut chests, mut opens) = (0, 0);
    for p in (planned.iter()).filter(|p| p.spot.holder.starts_with(CHEST)) {
        chests += 1;
        let Trigger::Open { map, at, .. } = &p.trigger else {
            continue;
        };
        opens += 1;
        let area = AreaName::of(&p.spot.area);
        let maps = (areas.entry(area)).or_insert_with(|| {
            let maps = placed::poses_in(&every.romfs, &area).unwrap();
            maps.into_iter().collect()
        });
        for (i, v) in at.iter().enumerate() {
            let along = maps[map].values().map(|pose| pose.at[i]);
            let (lo, hi) = along.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
            let inside = (lo - 5.0..=hi + 5.0).contains(v);
            assert!(
                inside,
                "{} {map}: {at:?} outside {lo} to {hi}",
                p.spot.holder
            );
        }
        assert!(at.iter().any(|&v| v != 0.0), "{} {map}", p.spot.holder);
        assert_eq!(p.child, placed::era(map).or(p.spot.child), "{map}");
    }
    // Eleven stand in maps only an event reaches: the boss rush's ten, and
    // one of Kakariko's.
    assert!(opens * 100 >= chests * 94, "{opens} of {chests}");
}

#[test]
fn every_song_and_fairy_plays_an_event_or_says_why_not() {
    let Some(planned) = planned() else { return };
    let own = |p: &&Planned| {
        let song = item::MELODY_FIRE_BOLERO.stem();
        p.spot.vanilla.starts_with(song) || p.spot.holder.contains("Great Fairy")
    };
    let mut of = 0;
    for p in planned.iter().filter(own) {
        of += 1;
        let says = match &p.trigger {
            Trigger::Talk { then, .. } => then.is_some(),
            Trigger::Play { event, .. } => !event.is_empty(),
            Trigger::Skip(why) => !why.is_empty(),
            Trigger::Open { .. } => false,
        };
        assert!(says, "{}: {:?}", p.spot.holder, p.trigger);
    }
    // Thirteen songs (Bonooru's since #1405) and six Great Fairies.
    assert_eq!(of, 13 + 6);
}

#[test]
fn every_cow_plays_an_event_of_its_own() {
    let Some(planned) = planned() else { return };
    let mut events = BTreeSet::new();
    for p in planned.iter().filter(|p| cows::is_holder(&p.spot.holder)) {
        let Trigger::Play {
            map: Some(map),
            event,
            ..
        } = &p.trigger
        else {
            panic!("{}: {:?}", p.spot.holder, p.trigger);
        };
        assert!(map.starts_with(&p.spot.area), "{map}");
        assert_eq!(p.child, placed::era(map));
        assert!(events.insert(event), "{event} twice");
    }
    assert_eq!(events.len(), 8);
}

#[test]
fn a_scrubs_sale_sets_only_flags_the_game_has() {
    let (Some(every), Some(planned)) = (every(), planned()) else {
        return;
    };
    let gd = every.game_data();
    let mut talks = 0;
    for p in (planned.iter()).filter(|p| p.spot.holder.starts_with(scrubs::HOLDER)) {
        let Trigger::Talk { ready, .. } = &p.trigger else {
            continue;
        };
        talks += 1;
        for flag in ready {
            let hash = ounce_formats::murmur3(flag);
            assert_eq!(gd.kind(hash), Some("Bool"), "{flag}");
        }
    }
    assert!(talks > 10, "{talks} scrubs talk");
}

/// Red ice stands in few places, and a pour is asked only beside it.
#[test]
fn few_holders_are_frozen_in_red_ice() {
    let Some(planned) = planned() else { return };
    let poured = |p: &&Planned| matches!(&p.trigger, Trigger::Open { wield: Some(w), .. } if w.item == item::BOTTLE_BLUE_FIRE);
    let frozen = planned.iter().filter(poured).count();
    assert!((3..10).contains(&frozen), "{frozen}");
}

#[test]
fn every_drill_has_a_holder_the_sweep_can_use() {
    let Some(planned) = planned() else { return };
    let drills: Vec<&Drill> = DRILLS.iter().collect();
    for (d, p) in matched(&drills, planned).unwrap() {
        let skipped = matches!(p.trigger, Trigger::Skip(_));
        assert!(!skipped, "{}: {:?}", d.name, p.trigger);
    }
}

/// Every check in play has a trigger and a kind in the gauntlet, or a
/// reason it has no trigger. A new one joins a kind, or its reason's count
/// is changed on purpose.
#[test]
fn every_check_has_a_kind_in_the_gauntlet_or_a_reason() {
    let Some(planned) = planned() else { return };
    let mut skipped = NO_TRIGGER.map(|u| (u.name, 0));
    let mut stray = BTreeMap::<String, usize>::new();
    for p in planned {
        match (&p.trigger, kind_of(&p.spot)) {
            (Trigger::Skip(why), _) => match NO_TRIGGER.iter().position(|u| (u.is)(&p.spot, why)) {
                Some(reason) => skipped[reason].1 += 1,
                None => *stray.entry(why.clone()).or_default() += 1,
            },
            (_, Some(kind)) => assert!(HOLDERS.iter().any(|h| h.name == kind), "{kind}"),
            (_, None) => *stray.entry(p.spot.holder.clone()).or_default() += 1,
        }
    }
    assert!(stray.is_empty(), "neither a kind nor a reason: {stray:#?}");
    assert_eq!(skipped, NO_TRIGGER.map(|u| (u.name, u.checks)));
    for h in &HOLDERS {
        let spot = planned.iter().find(|p| p.spot.hash == h.holder);
        let kind = spot.and_then(|p| kind_of(&p.spot));
        assert_eq!(kind, Some(h.name), "{:?} is of its own kind", h.holder);
    }
}

/// A run picks from its seed's own spots, which say what Link can't get, as
/// the silver rocks only the child's Goron City has. None stands for a kind.
#[test]
fn the_gauntlets_choices_tell_what_link_cant_get() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let settings = gauntlet::settings().unwrap();
    let places = dev::places(&romfs).unwrap();
    let choices = Cast::choices(&romfs, &settings, &places, 1).unwrap();
    let cant = |c: Check| {
        let spot = choices.iter().find(|p| p.spot.hash == c);
        spot.expect("a spot of the seed").spot.impossible
    };
    assert!(cant(Check::GCMazeChildSilverRock8));
    let named: Vec<_> = HOLDERS.iter().filter(|h| cant(h.holder)).collect();
    assert!(named.is_empty(), "{named:?}");
}

/// The gauntlet's seeds: an item of each kind at every kind of holder, every
/// item in a chest, and two kinds in turn at every holder a logic module
/// makes. The last pins no key, so each key chest it pins must leave its
/// stand-in to the keys. Its later rounds aren't dealt here.
#[test]
fn the_gauntlets_rounds_deal() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let settings = gauntlet::settings().unwrap();
    let holders = loads::holders(&romfs, &settings, &dev::places(&romfs).unwrap()).unwrap();
    let loads = loads::rounds(&holders, &loads::kinds(&loads::QUICK, &[]));
    let cell = |c: Cell| (c.holder, c.item_kind);
    let cells = |run: Run| run.cells().into_iter().map(cell).collect();
    let rounds: [(&str, Vec<Pin>); 3] = [
        ("holders", cells(Run::Holders)),
        ("items", cells(Run::Items)),
        (
            "loads",
            loads[0].iter().map(|l| (l.holder, l.item_kind)).collect(),
        ),
    ];
    let book = Book::built_in().unwrap();
    for (round, pins) in rounds {
        let why = gauntlet::refused(&romfs, &settings, &pins).unwrap();
        let taken = pins.iter().zip(&why).filter(|(_, why)| why.is_none());
        let taken: Vec<Pin> = taken.map(|(&pin, _)| pin).collect();
        let extras = gauntlet::plando(&taken);
        let dealt = bench(&romfs, 1, &settings, &extras, book);
        let dealt = dealt.unwrap_or_else(|e| panic!("{round}: {e:#}"));
        let held: HashMap<u64, &str> = (dealt.spots.iter())
            .map(|s| (s.hash, s.item.as_str()))
            .collect();
        for (holder, item) in &extras.place {
            // An ice trap is dealt as a copy of its own.
            assert!(held[holder].starts_with(item), "{round}: {holder}");
        }
    }
}

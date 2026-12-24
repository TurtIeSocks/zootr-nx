//! A run's timeline: every check Link got that the Items grid has art for,
//! and every area he loaded, in the order they happened.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::Serialize;

use zootr_game::known::{AreaName, ItemName, MapName};
use zootr_game::names::Names;
use zootr_game::placed;
use zootr_seed::generate::{Report, Spot};
use zootr_seed::standing::Age;
use zootr_seed::tracker::Got;
use zootr_services::history::Entry;

/// Something that happened in a run.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Moment {
    /// Unix seconds, when the app saw it.
    pub time: Option<u32>,
    pub what: What,
}

/// What a [`Moment`] was.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum What {
    /// A check done, and what it gave.
    Check {
        #[serde(with = "zootr_seed::generate::u64_text")]
        #[cfg_attr(feature = "specta", specta(type = String))]
        hash: u64,
        name: String,
        area_name: String,
        item_name: String,
        got: Got,
    },
    /// Link arrived in an area.
    /// Its age, from the map, when the map has one: a dungeon's has none.
    Area { area_name: String, age: Option<Age> },
}

/// A run's checks and area loads.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Timeline {
    /// Checks done before any tick time: before tracking, or while the app
    /// was closed.
    pub untimed: Vec<Moment>,
    /// Oldest first. A check and a load in the same second keep the load
    /// first.
    pub moments: Vec<Moment>,
}

/// The spots of `entry` known to be done without a tracker watching: those
/// with a tick time and those marked got by hand.
pub fn checked_by(entry: &Entry) -> BTreeSet<u64> {
    let by_hand = entry
        .marks
        .iter()
        .filter(|(_, m)| **m == zootr_services::history::Mark::Got);
    let ticked = entry.ticks.keys().copied();
    ticked.chain(by_hand.map(|(h, _)| *h)).collect()
}

/// `entry`'s timeline, over `report`'s spots in `checked` (the tracker's
/// set for the installed seed) or [`checked_by`] `entry`, with each map
/// named by `romfs`.
pub fn timeline(
    entry: &Entry,
    report: &Report,
    checked: &BTreeSet<u64>,
    romfs: &Romfs,
) -> Result<Timeline> {
    let names = Names::load(romfs, std::iter::empty())?;
    // Each map's area, found once: the lookup walks the Banc folder.
    let mut found: HashMap<String, Option<AreaName>> = HashMap::new();
    let area = |map: &str| {
        let area = found
            .entry(map.to_owned())
            .or_insert_with(|| placed::area_of(romfs, &MapName::of(map)).ok());
        area.as_ref().map(|id| (id.to_string(), names.area(id)))
    };
    Ok(assemble(entry, report, checked, area))
}

/// The age a map is of, when it has one.
fn age_of(map: &str) -> Option<Age> {
    placed::era(map).map(|child| if child { Age::Child } else { Age::Adult })
}

/// [`timeline`] with `area` naming each map: its area's id, and its name.
/// `None` leaves the map out.
fn assemble(
    entry: &Entry,
    report: &Report,
    checked: &BTreeSet<u64>,
    mut area: impl FnMut(&str) -> Option<(String, String)>,
) -> Timeline {
    // A tick stays once kept: a tracker reading another save, or none,
    // doesn't take a check back off the run.
    let checked: BTreeSet<u64> = checked.union(&checked_by(entry)).copied().collect();
    let mut timeline = Timeline::default();
    let mut moments = Vec::new();
    // Two maps of one area in a row are one load, the first.
    let mut last = None;
    for visit in &entry.visits {
        let Some((id, area_name)) = area(&visit.map) else {
            continue;
        };
        if last.as_ref() == Some(&id) {
            continue;
        }
        last = Some(id);
        moments.push(Moment {
            time: Some(visit.time),
            what: What::Area {
                area_name,
                age: age_of(&visit.map),
            },
        });
    }
    for spot in report.spots.iter().filter(|s| checked.contains(&s.hash)) {
        let Some(got) = Got::of(&ItemName::of(&spot.item)) else {
            continue;
        };
        let time = entry.ticks.get(&spot.hash).copied();
        let moment = Moment {
            time,
            what: check(spot, got),
        };
        match time {
            Some(_) => moments.push(moment),
            None => timeline.untimed.push(moment),
        }
    }
    // Stable, so a load stays ahead of a check ticked the same second.
    moments.sort_by_key(|m| m.time);
    timeline.moments = moments;
    timeline
}

/// What `spot` was, once `got` is what it gave.
fn check(spot: &Spot, got: Got) -> What {
    let name = match spot.name() {
        "" => &spot.vanilla,
        name => name,
    };
    let mut area = [&spot.area_name, &spot.area].into_iter();
    What::Check {
        hash: spot.hash,
        name: name.to_owned(),
        area_name: area.find(|a| !a.is_empty()).cloned().unwrap_or_default(),
        item_name: spot.item_name.clone(),
        got,
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use zootr_game::known::{item, map};
    use zootr_game::world::alternative_map;
    use zootr_ids::settings::Settings;
    use zootr_seed::generate::Extras;
    use zootr_services::history::{History, Label, Mark};

    /// A seed whose `spots` hold `items`, and its history.
    fn seed(items: &[&str]) -> (History, Report) {
        let mut history = History::default();
        let spots = (items.iter().enumerate())
            .map(|(n, item)| Spot {
                hash: n as u64 + 1,
                area: format!("FakeArea{n}"),
                area_name: format!("Fake Area {n}"),
                place: format!("Fake Place {n}"),
                item: item.to_string(),
                item_name: format!("Fake Item {n}"),
                ..Default::default()
            })
            .collect();
        let report = Report {
            spots,
            ..zootr_seed::generate::fixture::report(0)
        };
        history.add(
            Settings::new(),
            Extras::default(),
            Label::default(),
            report.clone(),
        );
        (history, report)
    }

    /// The map name's first part, less its number, names the area. No
    /// area for a nowhere.
    fn fake_area(map: &str) -> Option<(String, String)> {
        let id = map.split('_').next()?.trim_end_matches(char::is_numeric);
        (id != "FakeNowhere").then(|| (id.to_owned(), format!("Fake {id}")))
    }

    fn visit(history: &mut History, map: &str, at: u32) {
        history.visit(1, map, at).unwrap();
    }

    fn built(history: &History, report: &Report, checked: &[u64]) -> Timeline {
        let checked = checked.iter().copied().collect();
        assemble(history.get(1).unwrap(), report, &checked, fake_area)
    }

    fn what(m: &Moment) -> String {
        match &m.what {
            What::Check { hash, .. } => format!("check {hash}"),
            What::Area { area_name, age } => format!("{area_name} {age:?}"),
        }
    }

    fn moments(t: &Timeline) -> Vec<(Option<u32>, String)> {
        t.moments.iter().map(|m| (m.time, what(m))).collect()
    }

    #[test]
    fn checks_and_visits_come_in_time_order_with_the_unticked_apart() {
        // Matching an actor to its cell needs the game's names.
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let items = [
            item::HOOKSHOT.get(),
            item::HOOKSHOT.get(),
            item::HOOKSHOT.get(),
        ];
        let (mut history, report) = seed(&items);
        visit(&mut history, "FakeHill_Child", 100);
        visit(&mut history, "FakeDale_Adult", 300);
        history.tick(1, &[2], &[], 200).unwrap();
        history.tick(1, &[1], &[], 400).unwrap();
        let t = built(&history, &report, &[1, 2, 3]);
        assert_eq!(
            moments(&t),
            [
                (Some(100), "Fake FakeHill Some(Child)".to_string()),
                (Some(200), "check 2".to_string()),
                (Some(300), "Fake FakeDale Some(Adult)".to_string()),
                (Some(400), "check 1".to_string()),
            ]
        );
        assert_eq!(t.untimed.len(), 1);
        assert_eq!(what(&t.untimed[0]), "check 3");
        assert_eq!(t.untimed[0].time, None);
        // Only the checked ones.
        assert_eq!(built(&history, &report, &[1]).untimed, []);
    }

    #[test]
    fn a_kept_tick_stays_when_the_tracker_reads_it_unchecked() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let (mut history, report) = seed(&[item::HOOKSHOT.get(), item::HOOKSHOT.get()]);
        history.tick(1, &[1], &[], 100).unwrap();
        let t = built(&history, &report, &[]);
        assert_eq!(moments(&t), [(Some(100), "check 1".to_string())]);
        assert_eq!(t.untimed, []);
    }

    #[test]
    fn junk_goes_and_a_trap_and_anothers_item_stay() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let trap = format!("{}001", zootr_content::ice_traps::POOLED);
        let items = [
            item::OBJ_RUPEE_GREEN.get(),
            &trap,
            &zootr_content::foreign::actor(1),
            item::HOOKSHOT.get(),
        ];
        let (mut history, report) = seed(&items);
        history.tick(1, &[1, 2, 3, 4], &[], 50).unwrap();
        let t = built(&history, &report, &[1, 2, 3, 4]);
        let got: Vec<_> = (t.moments.iter())
            .filter_map(|m| match &m.what {
                What::Check { hash, got, .. } => Some((*hash, got.clone())),
                What::Area { .. } => None,
            })
            .collect();
        let hookshot = Got::Item {
            icon: item::HOOKSHOT.to_string(),
            glyph: zootr_edits::inventory::Glyph::Hookshot,
        };
        assert_eq!(got, [(2, Got::Trap), (3, Got::Elsewhere), (4, hookshot)]);
    }

    #[test]
    fn a_check_names_its_place_area_and_item() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let (mut history, report) = seed(&[item::HOOKSHOT.get()]);
        history.tick(1, &[1], &[], 50).unwrap();
        let t = built(&history, &report, &[1]);
        let What::Check {
            name,
            area_name,
            item_name,
            ..
        } = &t.moments[0].what
        else {
            panic!("a check");
        };
        assert_eq!(
            (name.as_str(), area_name.as_str(), item_name.as_str()),
            ("Fake Place 0", "Fake Area 0", "Fake Item 0")
        );
    }

    #[test]
    fn maps_of_one_area_in_a_row_are_one_load_the_first() {
        let (mut history, report) = seed(&[]);
        visit(&mut history, "FakeHill_Child", 10);
        visit(&mut history, "FakeHill2_Child", 20);
        visit(&mut history, "FakeHill_Child", 30);
        visit(&mut history, "FakeDale_Child", 40);
        visit(&mut history, "FakeHill_Adult_Alternative", 50);
        visit(&mut history, "FakeHill_Adult", 52);
        visit(&mut history, "FakeCave", 55);
        // A map the game has no area for.
        visit(&mut history, "FakeNowhere_Child", 60);
        let t = built(&history, &report, &[]);
        assert_eq!(
            moments(&t),
            [
                (Some(10), "Fake FakeHill Some(Child)".to_string()),
                (Some(40), "Fake FakeDale Some(Child)".to_string()),
                (Some(50), "Fake FakeHill Some(Adult)".to_string()),
                (Some(55), "Fake FakeCave None".to_string()),
            ]
        );
    }

    #[test]
    fn the_game_names_each_visit_s_area_and_age() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let (mut history, report) = seed(&[]);
        visit(&mut history, map::KOKIRI_FOREST_CHILD.get(), 10);
        visit(&mut history, map::FIRE_TEMPLE.get(), 20);
        let alternative = alternative_map(map::KAKARIKO_VILLAGE_ADULT);
        visit(&mut history, &alternative, 30);
        let entry = history.get(1).unwrap();
        let t = timeline(entry, &report, &BTreeSet::new(), &romfs).unwrap();
        let names = Names::load(&romfs, std::iter::empty()).unwrap();
        let area = |map: &MapName| names.area(&placed::area_of(&romfs, map).unwrap());
        let ages: Vec<_> = (t.moments.iter())
            .map(|m| match &m.what {
                What::Area { area_name, age } => (area_name.clone(), *age),
                What::Check { .. } => panic!("a visit"),
            })
            .collect();
        assert_eq!(
            ages,
            [
                (area(map::KOKIRI_FOREST_CHILD), Some(Age::Child)),
                (area(map::FIRE_TEMPLE), None),
                (area(map::KAKARIKO_VILLAGE_ADULT), Some(Age::Adult)),
            ]
        );
        assert!(ages.iter().all(|(name, _)| !name.is_empty()));
    }

    /// A run as the app records it: the watcher's changes flip the tracker
    /// and keep ticks and visits, and the timeline reads them back.
    #[test]
    fn a_played_run_reads_back_in_order_with_its_areas() {
        use ounce_formats::BOOL;
        use zootr_game::gamedata::GameData;
        use zootr_game::savefile::Change;
        use zootr_seed::tracker::Tracker;

        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        // Three chests and each one's opened flag.
        let chests = [
            (Check::KFMidosTopRightChest.hash(), 0xc8643846),
            (Check::KFMidosBottomRightChest.hash(), 0x467020fd),
            (Check::KFMidosBottomLeftChest.hash(), 0x316d8a20),
        ];
        let items = [
            item::HOOKSHOT.get(),
            item::OBJ_RUPEE_GREEN.get(),
            item::HOOKSHOT.get(),
        ];
        let spots: Vec<_> = (chests.iter().zip(items))
            .map(|(&(hash, _), item)| Spot {
                hash,
                item: item.to_string(),
                ..Default::default()
            })
            .collect();
        let gd = GameData::load(&romfs).unwrap();
        let mut tracker = Tracker::new(&gd, &spots).unwrap();
        let (mut history, _) = seed(&[]);
        let report = Report {
            spots,
            ..zootr_seed::generate::fixture::report(0)
        };
        let (forest, field) = (
            map::KOKIRI_FOREST_CHILD.get(),
            map::HYRULE_FIELD_CHILD.get(),
        );
        let open = |tracker: &mut Tracker, history: &mut History, n: usize, at| {
            let change = Change::new(&gd, chests[n].1, BOOL, "false -> true");
            let flips = tracker.change(&change);
            history
                .tick(1, &flips.checked, &flips.unchecked, at)
                .unwrap();
        };
        visit(&mut history, forest, 100);
        open(&mut tracker, &mut history, 0, 110);
        open(&mut tracker, &mut history, 1, 120);
        // The same map again, then another.
        visit(&mut history, forest, 130);
        visit(&mut history, field, 200);
        open(&mut tracker, &mut history, 2, 210);

        let entry = history.get(1).unwrap();
        let t = timeline(entry, &report, tracker.checked(), &romfs).unwrap();
        let names = Names::load(&romfs, std::iter::empty()).unwrap();
        let area = |map: &str| names.area(&placed::area_of(&romfs, &MapName::of(map)).unwrap());
        let seen: Vec<_> = (t.moments.iter())
            .map(|m| match &m.what {
                What::Area { area_name, .. } => (m.time, area_name.clone()),
                What::Check { hash, .. } => (m.time, hash.to_string()),
            })
            .collect();
        assert_eq!(
            seen,
            [
                (Some(100), area(forest)),
                (Some(110), chests[0].0.to_string()),
                (Some(200), area(field)),
                (Some(210), chests[2].0.to_string()),
            ]
        );
        assert_ne!(area(forest), area(field));
        assert!(t.untimed.is_empty());
    }

    #[test]
    fn a_check_marked_got_by_hand_counts_without_a_tick() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let (mut history, report) = seed(&[item::HOOKSHOT.get(), item::HOOKSHOT.get()]);
        history.mark(1, 2, Some(Mark::Got)).unwrap();
        history.tick(1, &[1], &[], 9).unwrap();
        let checked = checked_by(history.get(1).unwrap());
        assert_eq!(checked, BTreeSet::from([1, 2]));
        let t = assemble(history.get(1).unwrap(), &report, &checked, fake_area);
        assert_eq!(moments(&t), [(Some(9), "check 1".to_string())]);
        assert_eq!(what(&t.untimed[0]), "check 2");
    }
}

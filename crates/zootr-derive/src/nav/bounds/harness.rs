//! The judge's reliability on a labelled set of spots (`spots.tsv`), run
//! against the dump: precision and recall for in and out of bounds, and
//! every miss with the verdict it got.

use std::collections::BTreeMap;

use super::*;
use zootr_game::known::{MapName, map};

/// Spots labelled apart from the judge's tuning, from playtest reports,
/// research notes and the dump's placements, scored as they came.
const HELDOUT: &str = include_str!("heldout.tsv");

/// The labelled spots: map, age, `x,y,z`, `in` or `out`, where the label
/// comes from, and `derive` when the room files disagree with the label
/// (they reach a pocket, or never a ledge Link walked).
const SPOTS: &str = include_str!("spots.tsv");

/// The sources of spots over the floor, which Link settles onto: a
/// check's front (its warp's target) and a person's placement (its
/// origin, at its middle).
const SETTLED: &[&str] = &["check front", "NPC placement"];

/// The maps the set names, by their const's name.
const MAPS: &[(&str, &MapName)] = &[
    (
        "DEATH_MOUNTAIN_TRAIL_CHILD",
        map::DEATH_MOUNTAIN_TRAIL_CHILD,
    ),
    (
        "DEATH_MOUNTAIN_TRAIL_ADULT",
        map::DEATH_MOUNTAIN_TRAIL_ADULT,
    ),
    ("GORON_CITY_CHILD", map::GORON_CITY_CHILD),
    ("GORON_CITY_ADULT", map::GORON_CITY_ADULT),
    (
        "SACRED_FOREST_MEADOW_CHILD",
        map::SACRED_FOREST_MEADOW_CHILD,
    ),
    (
        "SACRED_FOREST_MEADOW_ADULT",
        map::SACRED_FOREST_MEADOW_ADULT,
    ),
    ("KOKIRI_FOREST_CHILD", map::KOKIRI_FOREST_CHILD),
    ("KOKIRI_FOREST_ADULT", map::KOKIRI_FOREST_ADULT),
    ("LOST_WOOD_CHILD", map::LOST_WOOD_CHILD),
    ("LOST_WOOD_ADULT", map::LOST_WOOD_ADULT),
    ("SHADOW_TEMPLE", map::SHADOW_TEMPLE),
    ("FIRE_TEMPLE", map::FIRE_TEMPLE),
    ("WATER_TEMPLE", map::WATER_TEMPLE),
    ("SPIRIT_TEMPLE", map::SPIRIT_TEMPLE),
    ("INSIDE_GANON_CASTLE", map::INSIDE_GANON_CASTLE),
    ("INSIDE_THE_DEKU_TREE", map::INSIDE_THE_DEKU_TREE),
    ("DODONGO_CAVERN", map::DODONGO_CAVERN),
    ("BOTTOM_OF_THE_WELL", map::BOTTOM_OF_THE_WELL),
    ("FOREST_TEMPLE", map::FOREST_TEMPLE),
    ("ICE_CAVERN", map::ICE_CAVERN),
    (
        "DEATH_MOUNTAIN_CRATER_ADULT",
        map::DEATH_MOUNTAIN_CRATER_ADULT,
    ),
    (
        "DEATH_MOUNTAIN_CRATER_CHILD",
        map::DEATH_MOUNTAIN_CRATER_CHILD,
    ),
    ("GERUDO_FORTRESS_ADULT", map::GERUDO_FORTRESS_ADULT),
    ("GERUDO_VALLEY_ADULT", map::GERUDO_VALLEY_ADULT),
    ("GERUDO_VALLEY_CHILD", map::GERUDO_VALLEY_CHILD),
    ("GRAVEYARD_ADULT", map::GRAVEYARD_ADULT),
    ("GRAVEYARD_CHILD", map::GRAVEYARD_CHILD),
    ("HYRULE_FIELD_ADULT", map::HYRULE_FIELD_ADULT),
    ("HYRULE_FIELD_CHILD", map::HYRULE_FIELD_CHILD),
    ("ZORA_DOMAIN_ADULT", map::ZORA_DOMAIN_ADULT),
    ("ZORA_RIVER_ADULT", map::ZORA_RIVER_ADULT),
    ("ZORA_RIVER_CHILD", map::ZORA_RIVER_CHILD),
];

/// One labelled spot.
struct Spot<'s> {
    map: &'static MapName,
    child: bool,
    at: [f32; 3],
    out: bool,
    from: &'s str,
    /// The room files disagree with the label: a matter for derive, which
    /// the judge follows.
    derive: bool,
}

fn spots(text: &'static str) -> Vec<Spot<'static>> {
    (text.lines())
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert!(f.len() >= 5, "spots.tsv: {l}");
            let map = (MAPS.iter().find(|(n, _)| *n == f[0]))
                .unwrap_or_else(|| panic!("spots.tsv: no map {}", f[0]))
                .1;
            let at = zootr_game::warp::point(f[2]).unwrap_or_else(|| panic!("spots.tsv: {}", f[2]));
            Spot {
                map,
                child: f[1] == "child",
                at,
                out: f[3] == "out",
                from: f[4],
                derive: f.get(5) == Some(&"derive"),
            }
        })
        .collect()
}

#[test]
fn the_set_is_big_enough_and_mixed() {
    let spots = spots(SPOTS);
    let outs = spots.iter().filter(|s| s.out).count();
    assert!(outs >= 30 && spots.len() - outs >= 30, "{outs} out");
    let maps: std::collections::BTreeSet<_> = spots.iter().map(|s| s.map).collect();
    assert!(maps.len() >= 8, "{maps:?}");
}

/// The labelled set, on which the judge was tuned.
#[test]
#[ignore = "minutes: the nightly sweep runs it, and a PR that touches derive or nav"]
fn the_judge_on_the_labelled_spots() {
    score(SPOTS);
}

/// The held-out set, scored with no tuning on it but the four fixes its
/// first read named (dev where spec, reliability).
#[test]
#[ignore = "minutes: the nightly sweep runs it, and a PR that touches derive or nav"]
fn the_judge_on_the_held_out_spots() {
    score(HELDOUT);
}

/// Prints precision and recall per class, and every miss; with
/// `ZOOTR_WHERE_ALL` set, every spot. Fails only on a spot the judge
/// can't read: the numbers are for people (dev where spec, reliability).
/// An `unknown` verdict counts as neither class; one on a map with no
/// room files yet is counted apart. The spots where derive disagrees with
/// the label are their own row: how many the judge reads as derive does
/// (the label's opposite).
fn score(text: &'static str) {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let book = Book::load().unwrap();
    let spots = spots(text);
    let mut by_map: BTreeMap<(&MapName, bool), Vec<&Spot>> = BTreeMap::new();
    for s in &spots {
        by_map.entry((s.map, s.child)).or_default().push(s);
    }
    // (label out, predicted): predicted is Some(out) or None for unknown.
    let mut results: Vec<(bool, Option<bool>)> = vec![];
    let mut misses = vec![];
    let (mut derived, mut followed, mut unlive) = (0, 0, 0);
    for ((map, child), spots) in by_map {
        let level = crate::nav::kept::floored_off(&romfs, map, child).unwrap();
        let rooms = rooms_on(&book, map);
        let ctxs = Ctx::for_checks().at_levels(&book.places, map);
        let every = parts::every_item(&book, &ctxs, &rooms).unwrap();
        let sight = Sight::of(&romfs, &level, &book, &every).unwrap();
        for s in spots {
            let at = match SETTLED.iter().any(|f| s.from.starts_with(f)) {
                true => sight
                    .footing(s.at)
                    .2
                    .map_or(s.at, |h| [s.at[0], h, s.at[2]]),
                false => s.at,
            };
            let w = sight.at(at);
            let predicted = match &w.verdict {
                Verdict::InBounds => Some(false),
                Verdict::OutOfBounds(_) => Some(true),
                Verdict::Unknown(_) => None,
            };
            if s.derive {
                derived += 1;
                followed += usize::from(predicted == Some(!s.out));
                println!(
                    "derive: {} {} {}: {} [{}]",
                    s.map, w.at, s.child, w.verdict, s.from
                );
                continue;
            }
            if sight.logic.is_none() {
                unlive += 1;
                continue;
            }
            results.push((s.out, predicted));
            if std::env::var_os("ZOOTR_WHERE_ALL").is_some() {
                println!(
                    "spot: {} {} {} -> {} (on {}, part {:?})",
                    s.out, s.map, w.at, w.verdict, w.under, w.part
                );
            }
            if predicted != Some(s.out) {
                let label = if s.out { "out" } else { "in" };
                misses.push(format!(
                    "{label:3} {} {} {:?}: {} (on {}, part {:?}) [{}]",
                    s.map, w.at, s.child, w.verdict, w.under, w.part, s.from
                ));
            }
        }
    }
    for class in [false, true] {
        let name = if class { "out" } else { "in" };
        let labelled = results.iter().filter(|r| r.0 == class).count();
        let said = results.iter().filter(|r| r.1 == Some(class)).count();
        let right = results
            .iter()
            .filter(|r| r.0 == class && r.1 == Some(class))
            .count();
        let unknown = results
            .iter()
            .filter(|r| r.0 == class && r.1.is_none())
            .count();
        println!(
            "{name}: {labelled} labelled, {said} said, {right} right: precision {:.2}, recall {:.2}, {unknown} unknown",
            right as f32 / said.max(1) as f32,
            right as f32 / labelled.max(1) as f32,
        );
    }
    println!("no room files: {unlive} spots on maps not live yet");
    println!("derive: {derived} spots the room files disagree on, {followed} read as derive does");
    for m in &misses {
        println!("miss: {m}");
    }
}

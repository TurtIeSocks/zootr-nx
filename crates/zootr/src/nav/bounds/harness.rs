//! The judge's reliability on a labelled set of spots (`spots.tsv`), run
//! against the dump: precision and recall for in and out of bounds, and
//! every miss with the verdict it got.

use std::collections::BTreeMap;
use std::path::Path;

use super::*;
use crate::known::{Name, map};

/// The labelled spots: map, age, `x,y,z`, `in` or `out`, and where the
/// label comes from.
const SPOTS: &str = include_str!("spots.tsv");

/// The maps the set names, by their const's name.
const MAPS: &[(&str, &Name)] = &[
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
];

/// One labelled spot.
struct Spot<'s> {
    map: &'static str,
    child: bool,
    at: [f32; 3],
    out: bool,
    from: &'s str,
}

fn spots() -> Vec<Spot<'static>> {
    (SPOTS.lines())
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert!(f.len() >= 5, "spots.tsv: {l}");
            let map = (MAPS.iter().find(|(n, _)| *n == f[0]))
                .unwrap_or_else(|| panic!("spots.tsv: no map {}", f[0]))
                .1
                .get();
            let at = crate::warp::point(f[2]).unwrap_or_else(|| panic!("spots.tsv: {}", f[2]));
            Spot {
                map,
                child: f[1] == "child",
                at,
                out: f[3] == "out",
                from: f[4],
            }
        })
        .collect()
}

#[test]
fn the_set_is_big_enough_and_mixed() {
    let spots = spots();
    let outs = spots.iter().filter(|s| s.out).count();
    assert!(outs >= 30 && spots.len() - outs >= 30, "{outs} out");
    let maps: std::collections::BTreeSet<_> = spots.iter().map(|s| s.map).collect();
    assert!(maps.len() >= 8, "{maps:?}");
}

/// Prints precision and recall per class, and every miss; with
/// `ZOOTR_WHERE_ALL` set, every spot. Fails only on a spot the judge
/// can't read: the numbers are for people (dev where spec, reliability).
/// An `unknown` verdict counts as neither class.
#[test]
fn the_judge_on_the_labelled_spots() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let game = Path::new(crate::game::DEV_DUMP);
    let book = Book::load().unwrap();
    let spots = spots();
    let mut by_map: BTreeMap<(&str, bool), Vec<&Spot>> = BTreeMap::new();
    for s in &spots {
        by_map.entry((s.map, s.child)).or_default().push(s);
    }
    // (label out, predicted): predicted is Some(out) or None for unknown.
    let mut results: Vec<(bool, Option<bool>)> = vec![];
    let mut misses = vec![];
    for ((map, child), spots) in by_map {
        let level = level(&romfs, game, map, child).unwrap();
        let rooms = rooms_on(&book, map);
        let every = parts::every_item(&book, &Ctx::for_checks(), &rooms).unwrap();
        let sight = Sight::of(&romfs, &level, &book, &every).unwrap();
        for s in spots {
            let w = sight.at(s.at);
            let predicted = match &w.verdict {
                Verdict::InBounds => Some(false),
                Verdict::OutOfBounds(_) => Some(true),
                Verdict::Unknown(_) => None,
            };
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
    for m in &misses {
        println!("miss: {m}");
    }
}

//! Room plans' names (room plans spec): a grotto's from its checks'
//! names, a room past its picture's edge its place's, and no two rooms of
//! one host on one map alike.

use std::collections::HashMap;

use super::room_plans::{Keep, Room};
use zootr_game::known::MapName;
use zootr_seed::map::art::Area;

/// Places past a picture's edge, by words their checks' names hold: the
/// name, and whether it says which area's it is ("Great Fairy Fountain at
/// Zora's Fountain").
const PLACES: [(&str, &str, bool); 8] = [
    ("Great Fairy", "Great Fairy Fountain", true),
    ("Treasure Chest Game", "Treasure Chest Game", false),
    ("Rauru", "Temple of Time", false),
    ("Master Sword", "Temple of Time", false),
    ("Sheik at Temple", "Temple of Time", false),
    ("Courtyard", "Hyrule Castle Courtyard", false),
    ("Zeldas Letter", "Hyrule Castle Courtyard", false),
    ("Impa", "Hyrule Castle Courtyard", false),
];

/// The word a grotto's checks' names hold, after the grotto's own name.
const GROTTO: &str = "Grotto";
/// The words that end a grotto's own name in its checks' names: a grave
/// and Dampe's race are the graveyard's grottos, the Deku Theater the
/// Lost Woods'.
const OWN_ENDS: [&str; 4] = [GROTTO, "Grave", "Race", "Theater"];

/// A room's name, from its checks' names (`name`) and logic regions.
///
/// A grotto takes its own: the words its checks' names give it, most of
/// them alike, its host's name for their short one ("DMT Storms Grotto
/// Chest" is in "Death Mountain Trail Storms Grotto"), else "`<host>`
/// Grotto". A room past the picture's edge takes its place's
/// (`PLACES`), else the logic region holding its checks, else its
/// host's.
pub fn label<'a>(
    room: &Room,
    host: &Area,
    name: impl Fn(u64) -> Option<&'a str>,
    region: impl Fn(u64) -> Option<String>,
) -> String {
    let mut names: Vec<&str> = room.checks.iter().filter_map(|&h| name(h)).collect();
    names.sort_unstable();
    if let Keep::Under(_) = room.keep {
        return match grotto_name(&names) {
            Some(own) => format!("{} {own}", host.label),
            None => format!("{} {GROTTO}", host.label),
        };
    }
    let place = (names.iter()).find_map(|n| PLACES.iter().find(|p| n.contains(p.0)));
    if let Some(&(_, place, at)) = place {
        return match at {
            true => format!("{place} at {}", host.label),
            false => place.to_owned(),
        };
    }
    match room.checks.iter().find_map(|&h| region(h)) {
        Some(r) => words(&r),
        None => host.label.clone(),
    }
}

/// A grotto's own name from its checks' `names`, past their short area
/// name: the words up to one of [`OWN_ENDS`] most of them share ("Storms
/// Grotto"), a Gold Skulltula's "GS" aside. None where no name says it.
fn grotto_name(names: &[&str]) -> Option<String> {
    let mut seen: Vec<(String, usize)> = Vec::new();
    for name in names {
        let words: Vec<&str> = name.split_whitespace().skip(1).collect();
        let Some(end) = words.iter().position(|w| OWN_ENDS.contains(w)) else {
            continue;
        };
        let own: Vec<&str> = (words[..=end].iter())
            .filter(|w| **w != "GS")
            .copied()
            .collect();
        let own = own.join(" ");
        match seen.iter_mut().find(|(s, _)| *s == own) {
            Some((_, n)) => *n += 1,
            None => seen.push((own, 1)),
        }
    }
    // Most alike, then first by name.
    let most = seen.iter().map(|s| s.1).max()?;
    seen.into_iter().find(|s| s.1 == most).map(|s| s.0)
}

/// A room with its host and the name it takes.
pub struct Named<'a> {
    pub room: &'a Room,
    pub host: &'a Area,
    pub label: String,
}

/// Tells apart the rooms of one host on one map whose names are the same
/// (a field's grottos with no checks): each says which way its door lies
/// from its host's picture's middle, then numbers those still alike.
pub fn distinct(named: &mut [Named]) {
    let key = |n: &Named| (n.host.name.clone(), n.room.map, n.label.clone());
    let alike = |named: &[Named]| -> Vec<usize> {
        (0..named.len())
            .filter(|&i| (0..named.len()).any(|j| j != i && key(&named[j]) == key(&named[i])))
            .collect()
    };
    for i in alike(named) {
        let way = way(named[i].host, named[i].room.door);
        named[i].label = format!("{} ({way})", named[i].label);
    }
    let mut counted: HashMap<(String, MapName, String), usize> = HashMap::new();
    for i in alike(named) {
        let n = counted.entry(key(&named[i])).or_default();
        *n += 1;
        named[i].label = format!("{} {n}", named[i].label);
    }
}

/// Which way `at` lies from `host`'s picture's middle, on the picture
/// (north up, toward -z).
fn way(host: &Area, at: [f32; 3]) -> &'static str {
    const WAYS: [&str; 8] = [
        "east",
        "south-east",
        "south",
        "south-west",
        "west",
        "north-west",
        "north",
        "north-east",
    ];
    let [left, top, w, d] = host.frame.unwrap_or_default();
    let (dx, dz) = (at[0] - (left + w / 2.0), at[2] - (top + d / 2.0));
    let turn = dz.atan2(dx).rem_euclid(std::f32::consts::TAU);
    WAYS[((turn / std::f32::consts::FRAC_PI_4).round() as usize) % 8]
}

/// A logic region in words: `death-mountain-trail-great-fairy` is "Death
/// Mountain Trail Great Fairy".
fn words(region: &str) -> String {
    (region.split('-'))
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::room_plans::tests::{hill, room};

    /// A grotto takes the name most of its checks' names give it, its
    /// host's name for their short one; a room past the edge its place's,
    /// else its region's, else its host's.
    #[test]
    fn a_room_is_named_by_its_checks_names_else_its_region_else_its_host() {
        let hill = hill("Fake Hill");
        let names = |h: u64| match h {
            1 => Some("FH Storms Grotto Chest"),
            2 => Some("FH Storms Grotto Pot 1"),
            3 => Some("FH GS Fake Grotto"),
            4 => Some("FH Great Fairy Reward"),
            5 => Some("FH Fake Chest"),
            6 => Some("FH Fake Theater Fake Mask"),
            7 => Some("FH Fake Theater Other Mask"),
            8 => Some("FH Fake Grave Chest"),
            _ => None,
        };
        let none = |_| None;
        let grotto = |checks: Vec<u64>| Room {
            checks,
            ..room([0.0; 3], Keep::Under(0.0))
        };
        let named = |r: &Room| label(r, &hill, names, none);
        assert_eq!(named(&grotto(vec![1, 2, 3])), "Fake Hill Storms Grotto");
        assert_eq!(named(&grotto(vec![3])), "Fake Hill Fake Grotto");
        assert_eq!(named(&grotto(vec![])), "Fake Hill Grotto");
        assert_eq!(named(&grotto(vec![6, 7])), "Fake Hill Fake Theater");
        assert_eq!(named(&grotto(vec![5])), "Fake Hill Grotto");
        assert_eq!(named(&grotto(vec![8])), "Fake Hill Fake Grave");
        let past = |checks: Vec<u64>| Room {
            checks,
            ..room([0.0; 3], Keep::Outside([0.0; 4]))
        };
        assert_eq!(named(&past(vec![4])), "Great Fairy Fountain at Fake Hill");
        assert_eq!(named(&past(vec![5])), "Fake Hill");
        let region = |_| Some("fake-hill-summit".to_owned());
        assert_eq!(
            label(&past(vec![5]), &hill, names, region),
            "Fake Hill Summit"
        );
    }

    /// Two rooms of one host on one map named alike say which way their
    /// doors lie, then are numbered.
    #[test]
    fn no_two_rooms_of_a_host_share_a_name() {
        let hill = hill("Fake Hill");
        let at = |x: f32, z: f32| Room {
            door: [x, 0.0, z],
            ..room([0.0; 3], Keep::Under(0.0))
        };
        let rooms = [at(90.0, 50.0), at(10.0, 50.0), at(5.0, 50.0), at(50.0, 5.0)];
        let mut named: Vec<Named> = (rooms.iter())
            .map(|room| Named {
                room,
                host: &hill,
                label: "Fake Hill Grotto".into(),
            })
            .collect();
        named[3].label = "Fake Hill Storms Grotto".into();
        distinct(&mut named);
        let labels: Vec<&str> = named.iter().map(|n| n.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Fake Hill Grotto (east)",
                "Fake Hill Grotto (west) 1",
                "Fake Hill Grotto (west) 2",
                "Fake Hill Storms Grotto"
            ]
        );
    }

    #[test]
    fn a_region_reads_as_words() {
        assert_eq!(words("fake-hill-great-fairy"), "Fake Hill Great Fairy");
    }
}

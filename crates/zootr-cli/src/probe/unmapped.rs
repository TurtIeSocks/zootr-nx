//! `zootr probe unmapped`: every check the app's map lists under "Not on
//! the map", with why. It pins every check as the app does (`map_state`),
//! then holds each pin to the app's `shows` (`app/src/lib/map/levels.ts`).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::map::art::{self, Area, Floor};
use crate::map::pins::{self, LEFT_OUT, Pin};

/// Why a check has no pin the map shows.
#[derive(Debug, PartialEq)]
enum Why {
    /// Neither its hash nor a stand-in's has a pose in its area's maps.
    NoPose,
    /// Its pins stand only in maps with no picture: `LEFT_OUT`, or a map no
    /// area lists.
    NoPicture(Vec<String>),
    /// Pinned, but `shows` hides each pin: why, pin by pin.
    Hidden(Vec<String>),
    /// It rides on another pin's `also`, which `offMap` doesn't read.
    Also(u64),
    /// Its pin lies in a grotto whose mouth `shows` would draw, but
    /// `shows` reads the pin's own spot.
    Grotto(String),
}

impl Why {
    fn reason(&self) -> &'static str {
        match self {
            Why::NoPose => "no-pose",
            Why::NoPicture(_) => "no-picture",
            Why::Hidden(_) => "hidden",
            Why::Also(_) => "also",
            Why::Grotto(_) => "grotto",
        }
    }

    fn detail(&self) -> String {
        match self {
            Why::NoPose => String::new(),
            Why::NoPicture(maps) | Why::Hidden(maps) => maps.join("; "),
            Why::Also(hash) => format!("on pin {hash}"),
            Why::Grotto(id) => format!("mouth of {id} shows"),
        }
    }
}

/// The app's `shows`: whether `pin` draws on `area` at `age`.
fn shows(floors: &BTreeMap<String, Vec<Floor>>, area: &Area, age: usize, pin: &Pin) -> bool {
    if area.maps[age].as_deref() != Some(pin.map.as_str()) {
        return false;
    }
    if area.pictures[0] == area.pictures[1] {
        return (floors.get(&area.pictures[0]))
            .is_some_and(|f| f.iter().any(|f| Some(&f.label) == pin.floor.as_ref()));
    }
    area.frame.is_some_and(|[left, top, w, d]| {
        (left..=left + w).contains(&pin.at[0]) && (top..=top + d).contains(&pin.at[2])
    })
}

/// Whether any area shows `pin` at either age, as `offMap` asks.
fn shown(floors: &BTreeMap<String, Vec<Floor>>, areas: &[Area], pin: &Pin) -> bool {
    !LEFT_OUT.contains(&pin.map.as_str())
        && (areas.iter()).any(|a| (0..2).any(|age| shows(floors, a, age, pin)))
}

/// Why `shows` hides `pin` on every area listing its map, or `None` where
/// no area lists it.
fn hidden(floors: &BTreeMap<String, Vec<Floor>>, areas: &[Area], pin: &Pin) -> Option<String> {
    let listing: Vec<&Area> = (areas.iter())
        .filter(|a| a.maps.contains(&Some(pin.map.clone())))
        .collect();
    if listing.is_empty() {
        return None;
    }
    let why: Vec<String> = (listing.iter())
        .map(|a| match (a.pictures[0] == a.pictures[1], a.frame) {
            (true, _) => match floors.get(&a.pictures[0]) {
                None => format!("{}: no floor pictures", a.name),
                Some(drawn) => format!(
                    "{}: floor {} not drawn ({})",
                    a.name,
                    pin.floor.as_deref().unwrap_or("none"),
                    drawn
                        .iter()
                        .map(|f| f.label.as_str())
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            },
            (false, None) => format!("{}: no frame", a.name),
            (false, Some(_)) => format!("{}: outside its frame", a.name),
        })
        .collect();
    let at = format!("{:.0},{:.0}", pin.at[0], pin.at[2]);
    Some(format!("{} at {at}: {}", pin.map, why.join(", ")))
}

/// Why check `hash` shows on no level of the map, or `None` where it shows.
/// `mouths` are the grottos' mouths, by id.
fn why_off(
    floors: &BTreeMap<String, Vec<Floor>>,
    areas: &[Area],
    mouths: &HashMap<String, [f32; 3]>,
    pins: &[Pin],
    hash: u64,
) -> Option<Why> {
    let own: Vec<&Pin> = pins.iter().filter(|p| p.hash == hash).collect();
    if own.iter().any(|p| shown(floors, areas, p)) {
        return None;
    }
    if let Some(p) = (pins.iter()).find(|p| p.also.contains(&hash)) {
        return Some(Why::Also(p.hash));
    }
    let at_mouth = |p: &Pin| {
        let at = *mouths.get(p.grotto.as_ref()?)?;
        let moved = Pin { at, ..p.clone() };
        shown(floors, areas, &moved)
            .then(|| p.grotto.clone())
            .flatten()
    };
    if let Some(id) = own.iter().find_map(|p| at_mouth(p)) {
        return Some(Why::Grotto(id));
    }
    if own.is_empty() {
        return Some(Why::NoPose);
    }
    let mut blank = Vec::new();
    let mut hid = Vec::new();
    for p in own {
        match LEFT_OUT.contains(&p.map.as_str()) {
            true => blank.push(format!("{}: left out", p.map)),
            false => match hidden(floors, areas, p) {
                Some(why) => hid.push(why),
                None => blank.push(format!("{}: no area lists it", p.map)),
            },
        }
    }
    Some(match hid.is_empty() {
        true => Why::NoPicture(blank),
        false => Why::Hidden(hid.into_iter().chain(blank).collect()),
    })
}

/// Prints every check off the map as TSV: name, area, kind, hash, reason,
/// detail. The checks are the Plando page's, every check any settings
/// deal, pinned again here to keep `LEFT_OUT`'s. A check with no pose
/// names its stand-ins and the maps outside its area placing it or one.
pub(super) fn unmapped(romfs: &Romfs, game: &Path) -> Result<()> {
    use crate::map::{givers, sketch, with_plans};
    let heights = with_plans::floors(romfs, game)?;
    let spots = crate::generate::plando::pins(romfs, &heights)?.spots;
    let pins = pins::pins_on(romfs, &heights, &spots)?;
    let mut areas = art::areas(romfs, game)?;
    areas.extend(sketch::areas(romfs, game)?);
    let names = art::names(&with_plans::baked(romfs, game)?)?;
    let floors: BTreeMap<String, Vec<Floor>> = (areas.iter())
        .filter(|a| a.pictures[0] == a.pictures[1])
        .map(|a| {
            let drawn = art::floors(&a.pictures[0], names.iter().map(String::as_str));
            (a.pictures[0].clone(), drawn)
        })
        .filter(|(_, f)| !f.is_empty())
        .collect();
    let mouths: HashMap<String, [f32; 3]> = (crate::map::grottos::grottos()?.pins.iter())
        .map(|g| (g.id.clone(), g.at))
        .collect();
    let stand_ins = givers::givers(romfs)?;
    let mut placed: HashMap<u64, Vec<String>> = HashMap::new();
    for (map, list) in crate::warp::placed_by_map(romfs, |_| true)? {
        for hash in list.iter().filter_map(|p| p.hash) {
            placed.entry(hash).or_default().push(map.clone());
        }
    }
    println!("name\tarea\tkind\thash\treason\tdetail");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &spots {
        let Some(why) = why_off(&floors, &areas, &mouths, &pins, c.hash) else {
            continue;
        };
        let reason = why.reason();
        *counts.entry(reason).or_default() += 1;
        let detail = match why {
            Why::NoPose => {
                let givers = stand_ins.get(&c.hash).cloned().unwrap_or_default();
                let elsewhere: Vec<&str> = (std::iter::once(&c.hash).chain(&givers))
                    .flat_map(|h| placed.get(h).into_iter().flatten())
                    .map(String::as_str)
                    .collect();
                format!(
                    "stand-ins {givers:?}; placed in {}",
                    match elsewhere.is_empty() {
                        true => "no map".to_owned(),
                        false => elsewhere.join(","),
                    }
                )
            }
            why => why.detail(),
        };
        let kind = c.kind.map_or("?".to_owned(), |k| format!("{k:?}"));
        println!(
            "{}\t{}\t{kind}\t{}\t{reason}\t{detail}",
            c.name(),
            c.area,
            c.hash,
        );
    }
    eprintln!("{} checks", spots.len());
    for (reason, n) in counts {
        eprintln!("{n}\t{reason}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(hash: u64, map: &str, at: [f32; 3], floor: Option<&str>) -> Pin {
        Pin {
            hash,
            also: Vec::new(),
            map: map.into(),
            at,
            floor: floor.map(str::to_owned),
            grotto: None,
        }
    }

    fn area(name: &str, maps: [&str; 2], pictures: [&str; 2], frame: Option<[f32; 4]>) -> Area {
        Area {
            name: name.into(),
            label: name.into(),
            maps: maps.map(|m| Some(m.to_owned())),
            pictures: pictures.map(str::to_owned),
            frame,
            world: None,
            plan: false,
        }
    }

    #[test]
    fn each_check_off_the_map_says_why() {
        let areas = [
            area(
                "FakeMeadow",
                ["FakeMeadow_Child", "FakeMeadow_Adult"],
                ["FakeMeadow_Child_00", "FakeMeadow_Adult_00"],
                Some([0.0, 0.0, 100.0, 100.0]),
            ),
            area(
                "FakeCave",
                ["FakeCave", "FakeCave"],
                ["FakeCave", "FakeCave"],
                None,
            ),
        ];
        let floors = BTreeMap::from([(
            "FakeCave".to_owned(),
            vec![Floor {
                label: "1F".into(),
                layers: vec![],
            }],
        )]);
        let mut twin = pin(6, "FakeCave", [0.0; 3], Some("1F"));
        twin.also.push(7);
        let mut dug = pin(9, "FakeMeadow_Child", [50.0, -20.0, 150.0], None);
        dug.grotto = Some("FakeMeadow_Child#a".into());
        let mouths = HashMap::from([("FakeMeadow_Child#a".to_owned(), [40.0, 0.0, 60.0])]);
        let pins = [
            pin(1, "FakeMeadow_Adult", [50.0, 0.0, 50.0], None),
            pin(2, "FakeMeadow_Child", [150.0, 0.0, 50.0], None),
            pin(3, "FakeCave", [0.0; 3], Some("B1")),
            pin(4, LEFT_OUT[0], [0.0; 3], None),
            pin(5, "FakeShed", [0.0; 3], None),
            twin,
            dug,
        ];
        let why = |h| why_off(&floors, &areas, &mouths, &pins, h);
        assert_eq!(why(1), None);
        assert_eq!(why(6), None);
        assert_eq!(
            why(2),
            Some(Why::Hidden(vec![
                "FakeMeadow_Child at 150,50: FakeMeadow: outside its frame".into()
            ]))
        );
        assert_eq!(
            why(3),
            Some(Why::Hidden(vec![
                "FakeCave at 0,0: FakeCave: floor B1 not drawn (1F)".into()
            ]))
        );
        let left = format!("{}: left out", LEFT_OUT[0]);
        assert_eq!(why(4), Some(Why::NoPicture(vec![left])));
        assert_eq!(
            why(5),
            Some(Why::NoPicture(vec!["FakeShed: no area lists it".into()]))
        );
        assert_eq!(why(7), Some(Why::Also(6)));
        assert_eq!(why(8), Some(Why::NoPose));
        assert_eq!(why(9), Some(Why::Grotto("FakeMeadow_Child#a".into())));
    }
}

//! `zootr probe unmapped`: every check the app's map lists under "Not on
//! the map", with why. It pins every check as the app does (`map_state`),
//! then holds each pin to the app's `shows` (`app/src/lib/map/levels.ts`).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::generate::Spot;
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
}

impl Why {
    fn reason(&self) -> &'static str {
        match self {
            Why::NoPose => "no-pose",
            Why::NoPicture(_) => "no-picture",
            Why::Hidden(_) => "hidden",
        }
    }

    fn detail(&self) -> String {
        match self {
            Why::NoPose => String::new(),
            Why::NoPicture(maps) | Why::Hidden(maps) => maps.join("; "),
        }
    }
}

/// What the map knows beside its areas: each dungeon's drawn floors by
/// picture.
struct Drawn<'a> {
    floors: &'a BTreeMap<String, Vec<Floor>>,
}

/// The app's `shows`: whether `pin` draws on `area` at `age`. A pin in a
/// room plan draws on that plan alone, and a room plan draws only its own.
fn shows(drawn: &Drawn, area: &Area, age: usize, pin: &Pin) -> bool {
    if area.maps[age].as_deref() != Some(pin.map.as_str()) {
        return false;
    }
    let room = area.host.as_ref().map(|_| &area.name);
    if pin.room.as_ref() != room {
        return false;
    }
    if area.dungeon {
        return (drawn.floors.get(&area.pictures[0]))
            .is_some_and(|f| f.iter().any(|f| Some(&f.label) == pin.floor.as_ref()));
    }
    area.frame.is_some_and(|frame| inside(frame, pin.at))
}

/// Whether `at` lies in `frame`, seen from above.
fn inside([left, top, w, d]: [f32; 4], at: [f32; 3]) -> bool {
    (left..=left + w).contains(&at[0]) && (top..=top + d).contains(&at[2])
}

/// Whether any area shows `pin` at either age, as `offMap` asks.
fn shown(drawn: &Drawn, areas: &[Area], pin: &Pin) -> bool {
    !LEFT_OUT.contains(&pin.map.as_str())
        && (areas.iter()).any(|a| (0..2).any(|age| shows(drawn, a, age, pin)))
}

/// Why `shows` hides `pin` on every area listing its map, or `None` where
/// no area lists it.
fn hidden(floors: &BTreeMap<String, Vec<Floor>>, areas: &[Area], pin: &Pin) -> Option<String> {
    // Another room's plan on the map is no reason.
    let listing: Vec<&Area> = (areas.iter())
        .filter(|a| a.maps.contains(&Some(pin.map.clone())))
        .filter(|a| a.host.is_none() || pin.room.as_ref() == Some(&a.name))
        .collect();
    if listing.is_empty() {
        return None;
    }
    let why: Vec<String> = (listing.iter())
        .map(|a| match (a.dungeon, a.frame) {
            _ if a.host.is_none() && pin.room.is_some() => {
                format!("{}: in room {}", a.name, pin.room.as_deref().unwrap_or(""))
            }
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

/// Why check `hash` shows on no level of the map, or `None` where it
/// shows: on its own pin, or on another's it stands on (`also`).
fn why_off(drawn: &Drawn, areas: &[Area], pins: &[Pin], hash: u64) -> Option<Why> {
    let on = (pins.iter()).filter(|p| p.hash == hash || p.also.contains(&hash));
    if on.clone().any(|p| shown(drawn, areas, p)) {
        return None;
    }
    let own: Vec<&Pin> = on.collect();
    if own.is_empty() {
        return Some(Why::NoPose);
    }
    let mut blank = Vec::new();
    let mut hid = Vec::new();
    for p in own {
        match LEFT_OUT.contains(&p.map.as_str()) {
            true => blank.push(format!("{}: left out", p.map)),
            false => match hidden(drawn.floors, areas, p) {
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

/// What the app's map reads from a dump: its areas, each dungeon's drawn
/// floors, and the Plando page's checks (every check any settings deal)
/// pinned again here to keep `LEFT_OUT`'s.
struct Dumped {
    spots: Vec<Spot>,
    pins: Vec<Pin>,
    areas: Vec<Area>,
    floors: BTreeMap<String, Vec<Floor>>,
}

impl Dumped {
    fn read(romfs: &Romfs, game: &Path) -> Result<Self> {
        use crate::map::{sketch, with_plans};
        let heights = with_plans::floors(romfs, game)?;
        let spots = crate::generate::plando::pins(romfs, &heights)?.spots;
        let pins = pins::pins_on(romfs, &heights, &spots)?;
        let mut areas = art::areas(romfs, game)?;
        areas.extend(sketch::areas(romfs, game)?);
        let names = art::names(&with_plans::baked(romfs, game)?)?;
        let floors = art::drawn_floors(&mut areas, &names);
        Ok(Dumped {
            spots,
            pins,
            areas,
            floors,
        })
    }

    /// Each check the map lists under "Not on the map", with why.
    fn off(&self) -> Vec<(&Spot, Why)> {
        let drawn = Drawn {
            floors: &self.floors,
        };
        (self.spots.iter())
            .filter_map(|c| Some((c, why_off(&drawn, &self.areas, &self.pins, c.hash)?)))
            .collect()
    }
}

/// Prints every check off the map as TSV: name, area, kind, hash, reason,
/// detail. A check with no pose names its stand-ins and the maps outside
/// its area placing it or one.
pub(super) fn unmapped(romfs: &Romfs, game: &Path) -> Result<()> {
    let dumped = Dumped::read(romfs, game)?;
    let stand_ins = crate::map::givers::givers(romfs)?;
    let mut placed: HashMap<u64, Vec<String>> = HashMap::new();
    for (map, list) in crate::placed::placed_by_map(romfs, |_| true)? {
        for hash in list.iter().filter_map(|p| p.hash) {
            placed.entry(hash).or_default().push(map.clone());
        }
    }
    println!("name\tarea\tkind\thash\treason\tdetail");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (c, why) in dumped.off() {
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
    eprintln!("{} checks", dumped.spots.len());
    for (reason, n) in counts {
        eprintln!("{n}\t{reason}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::map;

    /// Every check any settings deal shows on some level of the map.
    #[test]
    fn every_check_is_on_the_map() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dumped = Dumped::read(&romfs, Path::new(crate::game::DEV_DUMP)).unwrap();
        let off: Vec<String> = (dumped.off().iter())
            .map(|(c, why)| format!("{} ({}: {})", c.name(), why.reason(), why.detail()))
            .collect();
        assert!(off.is_empty(), "off the map: {off:#?}");
    }

    /// Every check in a room plan draws on that plan, inside its frame,
    /// and every room plan's badge stands inside its host's frame, on a
    /// map the host draws (room plans spec).
    #[test]
    fn every_room_plan_holds_its_checks_and_shows_its_badge() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dumped = Dumped::read(&romfs, Path::new(crate::game::DEV_DUMP)).unwrap();
        let drawn = Drawn {
            floors: &dumped.floors,
        };
        let named = |a: &str| dumped.areas.iter().find(|x| x.name == a);
        let mut wrong = Vec::new();
        for p in (dumped.pins.iter()).filter(|p| p.room.is_some()) {
            let room = p.room.as_deref().unwrap_or_default();
            let on = named(room).is_some_and(|a| {
                a.frame.is_some_and(|f| inside(f, p.at))
                    && (0..2).any(|age| shows(&drawn, a, age, p))
            });
            if !on {
                let frame = named(room).and_then(|a| a.frame);
                wrong.push(format!(
                    "{} {} at {:?} not on {room} {frame:?}",
                    p.map, p.hash, p.at
                ));
            }
        }
        let rooms: Vec<&Area> = dumped.areas.iter().filter(|a| a.host.is_some()).collect();
        for a in &rooms {
            let host = a.host.as_deref().and_then(named);
            let door = a.door.unwrap_or_default();
            let shown = host.is_some_and(|h| {
                h.host.is_none()
                    && h.frame.is_some_and(|f| inside(f, door))
                    && (0..2).any(|age| a.maps[age].is_some() && h.maps[age] == a.maps[age])
            });
            // The app serves a picture by a plain name alone.
            let plain = (a.pictures.iter())
                .all(|p| p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            if !plain {
                wrong.push(format!(
                    "{}: picture {:?} isn't a plain name",
                    a.name, a.pictures
                ));
            }
            if !shown || !a.dungeon {
                wrong.push(format!("{}: badge {shown}, floors {}", a.name, a.dungeon));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // Every grotto, and the five rooms past their pictures in each map.
        assert!(rooms.len() > 70, "only {} room plans", rooms.len());
    }

    /// Outside Ganon's Castle draws as an area, not a dungeon, with its
    /// door into the trials on its picture, and the trials' map behind it.
    #[test]
    fn outside_ganon_s_castle_draws_its_door_into_the_trials() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let dumped = Dumped::read(&romfs, game).unwrap();
        let ogc = (dumped.areas.iter())
            .find(|a| a.name == map::GANON_CASTLE.get())
            .unwrap();
        assert!(!ogc.dungeon, "{ogc:?}");
        let trials = (dumped.areas.iter())
            .find(|a| a.maps[0].as_deref() == Some(map::INSIDE_GANON_CASTLE.get()));
        assert!(trials.is_some_and(|a| a.dungeon), "{trials:?}");
        let heights = crate::map::with_plans::floors(&romfs, game).unwrap();
        let regions = crate::map::regions::Regions::all(&romfs).unwrap();
        let links = crate::map::links::links(&romfs, &heights, &regions).unwrap();
        let [left, top, w, d] = ogc.frame.unwrap();
        let door = (pins::doors(&links).into_iter()).find(|door| {
            door.dungeon == map::INSIDE_GANON_CASTLE.get()
                && ogc.maps.contains(&Some(door.map.clone()))
                && (left..=left + w).contains(&door.at[0])
                && (top..=top + d).contains(&door.at[2])
        });
        assert!(door.is_some(), "no door into the trials on {ogc:?}");
    }

    fn pin(hash: u64, map: &str, at: [f32; 3], floor: Option<&str>) -> Pin {
        Pin {
            hash,
            also: Vec::new(),
            map: map.into(),
            at,
            floor: floor.map(str::to_owned),
            room: None,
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
            dungeon: false,
            host: None,
            door: None,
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
            Area {
                dungeon: true,
                ..area(
                    "FakeCave",
                    ["FakeCave", "FakeCave"],
                    ["FakeCave", "FakeCave"],
                    None,
                )
            },
            // One picture for both ages and no floors: drawn in its frame.
            area(
                "FakeYard",
                ["FakeYard", "FakeYard"],
                ["FakeYard_Adult_00", "FakeYard_Adult_00"],
                Some([0.0, 0.0, 100.0, 100.0]),
            ),
            // A grotto's room plan, under the meadow's picture.
            Area {
                maps: [Some("FakeMeadow_Child".into()), None],
                dungeon: true,
                host: Some("FakeMeadow".into()),
                door: Some([40.0, 0.0, 60.0]),
                ..area(
                    "FakeMeadow_Child#a",
                    ["FakeMeadow_Child", "FakeMeadow_Child"],
                    ["Room_FakeMeadow_Child_a", "Room_FakeMeadow_Child_a"],
                    Some([30.0, 130.0, 40.0, 40.0]),
                )
            },
        ];
        let one = || {
            vec![Floor {
                label: "1F".into(),
                layers: vec![],
                variants: vec![],
            }]
        };
        let floors = BTreeMap::from([
            ("FakeCave".to_owned(), one()),
            ("Room_FakeMeadow_Child_a".to_owned(), one()),
        ]);
        let mut twin = pin(6, "FakeCave", [0.0; 3], Some("1F"));
        twin.also.push(7);
        // A grotto's check, on its room plan where it stands.
        let mut dug = pin(9, "FakeMeadow_Child", [50.0, -20.0, 150.0], Some("1F"));
        dug.room = Some("FakeMeadow_Child#a".into());
        // A check in the meadow's map under the grotto's plan's frame.
        let under = pin(11, "FakeMeadow_Child", [50.0, -20.0, 140.0], None);
        let pins = [
            pin(1, "FakeMeadow_Adult", [50.0, 0.0, 50.0], None),
            pin(2, "FakeMeadow_Child", [150.0, 0.0, 50.0], None),
            pin(3, "FakeCave", [0.0; 3], Some("B1")),
            pin(4, LEFT_OUT[0], [0.0; 3], None),
            pin(5, "FakeShed", [0.0; 3], None),
            twin,
            dug,
            pin(10, "FakeYard", [50.0, 0.0, 50.0], None),
            under,
        ];
        let drawn = Drawn { floors: &floors };
        let why = |h| why_off(&drawn, &areas, &pins, h);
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
        assert_eq!(why(7), None, "on pin 6, which shows");
        assert_eq!(why(8), Some(Why::NoPose));
        assert_eq!(why(9), None, "a grotto's pin shows on its plan");
        assert_eq!(
            why(11),
            Some(Why::Hidden(vec![
                "FakeMeadow_Child at 50,140: FakeMeadow: outside its frame".into()
            ])),
            "a room plan shows its own pins alone"
        );
        assert_eq!(why(10), None, "an area with no floors isn't a dungeon");
    }
}

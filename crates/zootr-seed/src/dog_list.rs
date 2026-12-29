//! The tracker's Dogs list: each dog in the colors its seed gives it, whether
//! Link holds its soul, and where he found it.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::murmur3;
use serde::Serialize;
use zootr_ids::dogs::{Dog, HUNTED};

use crate::colors::{self, Colors, Picked, hex};
use crate::gamedata::got_flag;
use crate::generate::Report;
use crate::known::area;
use crate::savefile::Change;
use crate::settings::{self, Setting};

/// One dog of the list.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DogLine {
    pub name: String,
    /// Its coat and its face, as `#rrggbb`.
    pub coat: String,
    pub face: String,
    /// Whether Link holds its soul. `None` in a seed that doesn't shuffle
    /// them.
    pub soul: Option<bool>,
    /// The area Link found it in. `None` until he has, so the list never
    /// tells where a dog is.
    pub found: Option<String>,
}

/// Whether `report`'s seed shuffles the dogs' souls.
fn souled(report: &Report) -> bool {
    let label = settings::def(Setting::DogSouls).label;
    report.start.settings.iter().any(|s| s == label)
}

/// Whether `report`'s seed asks Link for the dogs, has moved them or shuffles
/// their souls.
pub fn listed(report: &Report) -> bool {
    let hunted = || report.goals.iter().any(|g| g.text == HUNTED);
    !report.dogs.is_empty() || hunted() || souled(report)
}

/// One dog, and the Bools its line reads.
struct Listed {
    /// Its line as found.
    line: DogLine,
    found: u32,
    soul: Option<u32>,
}

/// The dogs of a seed that lists them, and which Link has found.
#[derive(Default)]
pub struct DogList {
    dogs: Vec<Listed>,
    values: HashMap<u32, bool>,
}

impl DogList {
    /// `report`'s dogs in `picked`'s colors. Empty when it lists none.
    pub fn new(report: &Report, picked: &Colors) -> Result<Self> {
        if !listed(report) {
            return Ok(Self::default());
        }
        let souled = souled(report);
        let market = zootr_ids::areas::area(area::MARKET)?;
        let line = |&dog: &Dog| {
            let palette = colors::dog_palette(dog);
            let picked = picked.get(palette.id);
            let slots = picked.map(|p: &Picked| p.slots(palette)).transpose()?;
            let slots = slots.unwrap_or_else(|| palette.vanilla.to_vec());
            let area = report.dogs.get(&dog).map_or(market, |s| s.area.as_str());
            let line = DogLine {
                name: dog.name(),
                coat: hex(slots[0]),
                face: hex(slots[1]),
                soul: None,
                found: Some(area.to_owned()),
            };
            Ok(Listed {
                line,
                found: murmur3(dog.found()),
                soul: souled.then(|| murmur3(got_flag(dog.soul().actor))),
            })
        };
        Ok(Self {
            dogs: Dog::ALL.iter().map(line).collect::<Result<_>>()?,
            values: HashMap::new(),
        })
    }

    /// Takes the values a save or a running game holds.
    pub fn load(&mut self, value: impl Fn(u32) -> Option<u32>) {
        let read = self
            .flags()
            .filter_map(|flag| Some((flag, value(flag)? != 0)));
        let read: Vec<_> = read.collect();
        self.values.extend(read);
    }

    /// Every Bool the list reads.
    fn flags(&self) -> impl Iterator<Item = u32> {
        self.dogs
            .iter()
            .flat_map(|d| [d.found].into_iter().chain(d.soul))
    }

    /// Takes one change the watcher saw. True when it changed the list.
    pub fn change(&mut self, change: &Change) -> bool {
        let ours = self.flags().any(|flag| flag == change.hash);
        let Some(value) = change.value().filter(|_| ours) else {
            return false;
        };
        let on = value as u32 != 0;
        self.values.insert(change.hash, on) != Some(on)
    }

    /// Each dog's line, its area left out until Link has found it.
    pub fn lines(&self) -> Vec<DogLine> {
        let on = |flag: u32| self.values.get(&flag).copied().unwrap_or_default();
        (self.dogs.iter())
            .map(|dog| DogLine {
                soul: dog.soul.map(on),
                found: dog.line.found.clone().filter(|_| on(dog.found)),
                ..dog.line.clone()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::fixture::report;
    use crate::goals::{Gate, SeedGoal};

    fn hunt() -> Report {
        Report {
            goals: vec![SeedGoal {
                gate: Gate::Win,
                text: HUNTED.into(),
            }],
            ..report(1)
        }
    }

    #[test]
    fn a_dogs_area_shows_once_it_is_found() {
        let mut hunt = hunt();
        let mut spot = crate::dog_spots::all()[0].clone();
        spot.area = "Lake Hylia".into();
        hunt.dogs.insert(Dog::Richard, spot);
        let picked = Picked {
            hex: "#112233".into(),
            split: vec!["#445566".into()],
        };
        let colors = Colors::from([("dog-richard".to_owned(), picked)]);
        let mut list = DogList::new(&hunt, &colors).unwrap();
        assert!(list.lines().iter().all(|d| d.found.is_none()));

        let flags = [Dog::Biscuit, Dog::Richard].map(|d| murmur3(d.found()));
        list.load(|h| flags.contains(&h).then_some(1));
        let lines = list.lines();
        let found = lines
            .iter()
            .filter_map(|d| Some((&*d.name, d.found.as_deref()?)));
        let want = [("Biscuit", "Market"), ("Richard", "Lake Hylia")];
        assert_eq!(found.collect::<Vec<_>>(), want);
        let richard = lines.last().unwrap();
        assert_eq!((&*richard.coat, &*richard.face), ("#112233", "#445566"));
    }

    #[test]
    fn a_dogs_soul_shows_where_theyre_shuffled() {
        let list = DogList::new(&hunt(), &Colors::new()).unwrap();
        assert!(list.lines().iter().all(|d| d.soul.is_none()));

        let mut souls = report(1);
        let label = settings::def(Setting::DogSouls).label;
        souls.start.settings = vec![label.to_owned()];
        let mut list = DogList::new(&souls, &Colors::new()).unwrap();
        let mochi = murmur3(got_flag(Dog::Mochi.soul().actor));
        list.load(|h| (h == mochi).then_some(1));
        let held = |d: &DogLine| d.soul == Some(d.name == "Mochi");
        assert!(list.lines().iter().all(held));
        assert!(list.lines().iter().all(|d| d.found.is_none()));
    }

    #[test]
    fn a_seed_that_leaves_the_dogs_alone_lists_none() {
        assert!(!listed(&report(1)));
        let list = DogList::new(&report(1), &Colors::new()).unwrap();
        assert_eq!(list.lines(), []);
    }
}

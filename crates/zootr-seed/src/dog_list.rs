//! The tracker's Dogs list: each dog in the colors its seed gives it, and
//! where Link found it.

use std::collections::HashMap;

use anyhow::Result;
use serde::Serialize;
use zootr_ids::dogs::{Dog, HUNTED};

use crate::colors::{self, Colors, Picked, hex};
use crate::generate::Report;
use crate::known::area;
use crate::savefile::Change;

/// One dog of the list.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DogLine {
    pub name: String,
    /// Its coat and its face, as `#rrggbb`.
    pub coat: String,
    pub face: String,
    /// The area Link found it in. `None` until he has, so the list never
    /// tells where a dog is.
    pub found: Option<String>,
}

/// Whether `report`'s seed asks Link for the dogs, or has moved them.
pub fn listed(report: &Report) -> bool {
    !report.dogs.is_empty() || report.goals.iter().any(|g| g.text == HUNTED)
}

/// The dogs of a seed that lists them, and which Link has found.
#[derive(Default)]
pub struct DogList {
    /// Each dog's line as found, by the Bool that says it is.
    dogs: Vec<(u32, DogLine)>,
    values: HashMap<u32, bool>,
}

impl DogList {
    /// `report`'s dogs in `picked`'s colors. Empty when it lists none.
    pub fn new(report: &Report, picked: &Colors) -> Result<Self> {
        if !listed(report) {
            return Ok(Self::default());
        }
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
                found: Some(area.to_owned()),
            };
            Ok((ounce_formats::murmur3(dog.found()), line))
        };
        Ok(Self {
            dogs: Dog::ALL.iter().map(line).collect::<Result<_>>()?,
            values: HashMap::new(),
        })
    }

    /// Takes the values a save or a running game holds.
    pub fn load(&mut self, value: impl Fn(u32) -> Option<u32>) {
        let read = (self.dogs.iter()).filter_map(|(flag, _)| Some((*flag, value(*flag)? != 0)));
        self.values.extend(read);
    }

    /// Takes one change the watcher saw. True when a dog was found by it.
    pub fn change(&mut self, change: &Change) -> bool {
        let ours = self.dogs.iter().any(|(flag, _)| *flag == change.hash);
        let Some(value) = change.value().filter(|_| ours) else {
            return false;
        };
        let found = value as u32 != 0;
        self.values.insert(change.hash, found) != Some(found)
    }

    /// Each dog's line, its area left out until Link has found it.
    pub fn lines(&self) -> Vec<DogLine> {
        let found = |flag: &u32| self.values.get(flag).copied().unwrap_or_default();
        (self.dogs.iter())
            .map(|(flag, line)| DogLine {
                found: line.found.clone().filter(|_| found(flag)),
                ..line.clone()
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

        let flags = [Dog::Biscuit, Dog::Richard].map(|d| ounce_formats::murmur3(d.found()));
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
    fn a_seed_that_leaves_the_dogs_alone_lists_none() {
        assert!(!listed(&report(1)));
        let list = DogList::new(&report(1), &Colors::new()).unwrap();
        assert_eq!(list.lines(), []);
    }
}

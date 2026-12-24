//! The events, boss defeats and planted soils as the game shows them: each
//! one's save value and the values that say it's done ([`vocab::Done`]), a
//! live change read as the save holds it, and where each one happens in a
//! seed's world.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use oot_api::Step;
use ounce_formats::murmur3;

use crate::gamedata::GameData;
use crate::logic::{Gives, World};
use crate::rules::rooms::BEAN;
use crate::rules::{Book, Have, Words};
use crate::savefile::Change;
use crate::vocab::{self, Deed, Done};

/// An event, boss defeat or planted soil as the save shows it
/// ([`vocab::Done`]).
pub(super) struct Event {
    /// What its source gives: an item, `Beat_` or `Event_` and its name,
    /// or a soil's flag.
    pub(super) item: String,
    /// Whether [`Self::item`] is an item or a flag.
    gives: Gives,
    /// The save value that says it's done.
    pub(super) key: u32,
    /// The quest step that says it's done, itself or past it. None for a
    /// Bool, done once set.
    done: Option<Step>,
}

impl Event {
    /// Each [`vocab::done`] row.
    pub(super) fn all() -> Result<Vec<Self>> {
        let event = |(deed, done): (Deed, Done)| -> Result<Self> {
            let key = vocab::done_key(deed, done)?;
            let done = match done {
                Done::Step(step) => Some(step),
                Done::Bool | Done::Played => None,
            };
            let key = murmur3(key);
            Ok(Self {
                item: deed.id(),
                gives: Gives::Item,
                key,
                done,
            })
        };
        vocab::done().map(event).collect()
    }

    /// Each soil a rule plants a bean in (a `[[bean]]`'s flag), done once
    /// the save says it's planted ([`crate::beans::planted`]).
    pub(super) fn soils(
        world: &World,
        book: &Book,
        gd: &GameData,
        plant: bool,
    ) -> Result<Vec<Self>> {
        let soils: BTreeSet<&str> = (world.sources.iter())
            .filter(|s| s.gives == Gives::Flag && s.item.starts_with(BEAN))
            .map(|s| s.item.as_str())
            .collect();
        let event = |item: &str| -> Result<Self> {
            let bean = book.beans().find(|b| b.word() == item);
            let soil = bean
                .with_context(|| format!("no [[bean]] is `{item}`"))?
                .soil;
            Ok(Self {
                item: item.to_owned(),
                gives: Gives::Flag,
                key: crate::beans::planted(gd, soil, plant)?,
                done: None,
            })
        };
        soils.into_iter().map(event).collect()
    }

    /// Gives `have` what Link holds once it's done: its item or its flag.
    pub(super) fn give(&self, have: &mut Have) {
        match self.gives {
            Gives::Item => {
                have.items.entry(self.item.clone()).or_insert(1);
            }
            Gives::Flag => have.set(&self.item),
        }
    }

    /// Whether `value`, its save value, says it's done.
    pub(super) fn by(&self, value: Option<u32>) -> bool {
        match (&self.done, value) {
            (_, None) => false,
            (Some(step), Some(v)) => step.reached(v),
            (None, Some(v)) => v != 0,
        }
    }
}

/// Each event's and boss defeat's item, and the areas its sources stand
/// in. A boss's room stands in no area of its own: it's in the area whose
/// door leads in, so with the bosses shuffled Volvagia fought behind the
/// Forest Temple's door is in the Forest Temple.
pub(super) fn event_areas(world: &World, words: &Words) -> Vec<(String, Vec<String>)> {
    let area = |p: usize| -> Vec<String> {
        let node = &world.places[p].0;
        if let Some(area) = words.area_of(node) {
            return vec![area];
        }
        let doors = (world.edges.iter()).filter(|e| e.to == p && e.from != Some(p));
        let mut areas: Vec<String> = doors
            .filter_map(|e| words.area_of(&world.places[e.from?].0))
            .collect();
        if areas.is_empty() {
            areas.push(words.area(node));
        }
        areas
    };
    let mut at: Vec<(String, Vec<String>)> = Vec::new();
    for s in world
        .sources
        .iter()
        .filter(|s| Deed::from_id(&s.item).is_some())
    {
        let i = match at.iter().position(|(item, _)| *item == s.item) {
            Some(i) => i,
            None => {
                at.push((s.item.clone(), vec![]));
                at.len() - 1
            }
        };
        for found in s.places.iter().flat_map(|&p| area(p)) {
            if !at[i].1.contains(&found) {
                at[i].1.push(found);
            }
        }
    }
    at
}

/// The value a change set, as the save holds it: a Bool as 0 or 1, a
/// number, or an Enum's word, the hash of the step's name a live change
/// reads as.
pub(super) fn raw(c: &Change) -> Option<u32> {
    if c.kind == "Enum" {
        let (_, name) = c.change.rsplit_once("-> ")?;
        return Some(murmur3(name.trim()));
    }
    Some(c.value()?.max(0) as u32)
}

#[cfg(test)]
mod tests {
    use oot_api::GetStoneOfFire;
    use zootr_logic::engine::fixture::{at, item as one, source};

    use super::super::tests::*;
    use super::super::{CheckStatus, Standing};
    use super::*;
    use crate::gamedata::got_key;
    use crate::known::item::MAGIC_BEAN;
    use crate::rules::Need;

    #[test]
    fn a_live_enum_change_reads_as_the_word_the_save_holds() {
        let change = Change {
            hash: 1,
            name: String::new(),
            label: None,
            kind: "Enum".into(),
            change: format!("Fake -> {}", GetStoneOfFire::Complete.name()),
        };
        assert_eq!(raw(&change), Some(murmur3(GetStoneOfFire::Complete.name())));
        let flag = Change {
            kind: "Bool".into(),
            change: "false -> true".into(),
            ..change
        };
        assert_eq!(raw(&flag), Some(1));
    }

    /// The soil below the Lost Woods bridge, as rules call its bean.
    const SOIL: &str = "bean:lw-bridge";

    /// A made-up world with a bean seller child Link can walk up to, a soil
    /// to plant one in, and a check the plant's leaf carries the adult to.
    /// With `plant`, as Plant Beans has it.
    fn bean_ride(plant: bool) -> Option<Standing> {
        let bean = one(MAGIC_BEAN.get());
        let sources = vec![
            source(HILL, MAGIC_BEAN.get(), Gives::Item, Need::Always),
            source(HILL, SOIL, Gives::Flag, bean),
        ];
        let ride = at(1, OLD_HILL, Need::Flag(SOIL.into()));
        let hills = hills(Need::Always, vec![ride], sources);
        standing_of(World::of(hills), plant)
    }

    /// The soil's planted save value.
    fn planted(s: &Standing) -> u32 {
        s.events.iter().find(|e| e.item == SOIL).unwrap().key
    }

    /// The seller stands where child Link can walk up to him, but no bean
    /// is Link's until he buys one, and no soil is planted until he plants
    /// it. One planted stays so with every bean spent.
    #[test]
    fn a_bean_spot_opens_once_its_soil_is_planted() {
        let Some(mut s) = bean_ride(false) else {
            return;
        };
        let (held, got) = (key(&s, MAGIC_BEAN), got_key(MAGIC_BEAN));
        assert_ne!(held, got, "the pouch counts beans");
        saved(&mut s, &[]);
        let never = needs(&s, 1).map(BTreeSet::from_iter);
        let both = BTreeSet::from([MAGIC_BEAN.to_string(), SOIL.to_owned()]);
        assert_eq!(never, Some(both));
        saved(&mut s, &[held, got]);
        assert_eq!(needs(&s, 1), Some(vec![SOIL.to_owned()]), "held");
        let plant = planted(&s);
        saved(&mut s, &[got, plant]);
        assert_eq!(s.status(1, false), CheckStatus::InLogic, "none left");
    }

    /// The live watcher's change of a soil's planted Bool opens its spot.
    #[test]
    fn planting_a_bean_opens_its_spot_as_it_happens() {
        let Some(mut s) = bean_ride(false) else {
            return;
        };
        saved(&mut s, &[got_key(MAGIC_BEAN)]);
        assert_ne!(s.status(1, false), CheckStatus::InLogic);
        assert!(s.change(&Change {
            hash: planted(&s),
            name: String::new(),
            label: None,
            kind: "Bool".into(),
            change: "false -> true".into(),
        }));
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(s.status(1, false), CheckStatus::InLogic);
    }

    /// Plant Beans points every soil's planted value at the bean's `IsGet`.
    #[test]
    fn with_plant_beans_a_bean_held_once_plants_every_soil() {
        let Some(mut s) = bean_ride(true) else {
            return;
        };
        saved(&mut s, &[]);
        assert_ne!(s.status(1, false), CheckStatus::InLogic);
        saved(&mut s, &[got_key(MAGIC_BEAN)]);
        assert_eq!(s.status(1, false), CheckStatus::InLogic);
    }

    /// A boss's room stands in no area of its own: the boss is beaten in
    /// the area whose door leads in.
    #[test]
    fn a_boss_is_beaten_in_the_area_whose_door_leads_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap().clone();
        let words = Words::new(&romfs, book, crate::rules::Ctx::for_checks()).unwrap();
        let king = vocab::Beat::KingDodongo.id();
        let beaten = source(KEEP, &king, Gives::Item, Need::Always);
        let mut world = World::of(hills(Need::Always, vec![], vec![beaten]));
        world.places[OLD_HILL].0 = vocab::Place::WaterTemple.name().to_string();
        world.places[KEEP].0 = vocab::Place::KingDodongoRoom.name().to_string();
        let at = event_areas(&world, &words);
        assert_eq!(at, [(king, vec!["Water Temple".to_owned()])]);
    }
}

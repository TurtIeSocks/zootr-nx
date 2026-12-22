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
use crate::rules::vocab::{self, Deed, Done};
use crate::rules::{Book, Have, Words};
use crate::savefile::Change;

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
            let key = murmur3(key.as_bytes());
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
        return Some(murmur3(name.trim().as_bytes()));
    }
    Some(c.value()?.max(0) as u32)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use oot_api::{Check, GetStoneOfFire};

    use super::super::tests::*;
    use super::super::{CheckStatus, Standing};
    use super::*;
    use crate::inventory::got_key;
    use crate::rules::Need;
    use crate::settings::Settings;

    #[test]
    fn a_live_enum_change_reads_as_the_word_the_save_holds() {
        let change = Change {
            hash: 1,
            name: String::new(),
            label: None,
            kind: "Enum".into(),
            change: format!("Fake -> {}", GetStoneOfFire::Complete.name()),
        };
        assert_eq!(
            raw(&change),
            Some(murmur3(GetStoneOfFire::Complete.name().as_bytes()))
        );
        let flag = Change {
            kind: "Bool".into(),
            change: "false -> true".into(),
            ..change
        };
        assert_eq!(raw(&flag), Some(1));
    }

    /// Lost Woods' ledge chest by the bridge: the adult rides the leaf of
    /// the bean in the soil below.
    const LW_LEDGE: u64 = Check::LWLedgeNearBridgeChest.hash();

    /// The Magic Beans.
    fn bean() -> String {
        crate::known::item::MAGIC_BEAN.get().to_owned()
    }

    /// The word and the planted save value of the soil the check `hash`
    /// names.
    fn soil(s: &Standing, hash: u64) -> (String, u32) {
        let mut flags = BTreeSet::new();
        let at = (s.world.locations.iter()).filter(|l| l.hash == hash);
        at.for_each(|l| l.need.flags(&mut flags));
        let event = (s.events.iter()).find(|e| flags.contains(e.item.as_str()));
        let event = event.expect("a soil the check's rule names");
        (event.item.clone(), event.key)
    }

    /// Link holds nine of every item but beans, with each of `saved` set
    /// in the save too.
    fn but_beans(s: &mut Standing, saved: &[u32]) {
        let bean = bean();
        let kept: HashSet<u32> = (s.keys.iter())
            .filter(|(a, _)| *a != bean)
            .map(|(_, k)| *k)
            .collect();
        s.load(|k| match saved.contains(&k) {
            true => Some(1),
            false => kept.contains(&k).then_some(9),
        });
        s.update(&[], &[], &BTreeSet::new());
    }

    /// The seller stands where child Link can walk up to him, but no bean
    /// is Link's until he buys one, and no soil is planted until he plants
    /// it. One planted stays so with every bean spent.
    #[test]
    fn a_bean_spot_opens_once_its_soil_is_planted() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        let (held, got) = (
            s.keys.iter().find(|(a, _)| *a == bean()).unwrap().1,
            got_key(&bean()),
        );
        assert_ne!(held, got, "the pouch counts beans");
        let (word, planted) = soil(&s, LW_LEDGE);
        but_beans(&mut s, &[]);
        let never = needs(&s, LW_LEDGE).map(BTreeSet::from_iter);
        assert_eq!(never, Some(BTreeSet::from([bean(), word.clone()])));
        but_beans(&mut s, &[held, got]);
        assert_eq!(needs(&s, LW_LEDGE), Some(vec![word]), "held");
        let steps = s.details(LW_LEDGE).steps;
        let met = |w: &str| steps.iter().find(|st| st.words == w).map(|st| st.met);
        assert_eq!(met("Magic Beans"), Some(true), "{steps:?}");
        assert_eq!(
            met("Magic Beans planted (LW Bridge)"),
            Some(false),
            "{steps:?}"
        );
        but_beans(&mut s, &[got, planted]);
        assert_eq!(s.status(LW_LEDGE, false), CheckStatus::InLogic, "none left");
    }

    /// A bean opens nothing until it's planted: a check or a way asks for
    /// its soil's `bean:` word, never for a bean held.
    #[test]
    fn no_rule_but_a_soil_s_asks_for_a_bean() {
        let Some(s) = standing(&crate::impossible::every_kind(), &[]) else {
            return;
        };
        let asks = |need: &Need| {
            let mut items = BTreeSet::new();
            need.items(&mut items);
            items.contains(bean().as_str())
        };
        let checks: Vec<u64> = (s.world.locations.iter())
            .filter(|l| asks(&l.need))
            .map(|l| l.hash)
            .collect();
        assert!(checks.is_empty(), "{checks:?}");
        assert!(!s.world.edges.iter().any(|e| asks(&e.need)));
        assert!(s.world.sources.iter().any(|x| asks(&x.need)));
    }

    /// The live watcher's change of a soil's planted Bool opens its spot.
    #[test]
    fn planting_a_bean_opens_its_spot_as_it_happens() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        but_beans(&mut s, &[got_key(&bean())]);
        assert_ne!(s.status(LW_LEDGE, false), CheckStatus::InLogic);
        assert!(s.change(&Change {
            hash: soil(&s, LW_LEDGE).1,
            name: String::new(),
            label: None,
            kind: "Bool".into(),
            change: "false -> true".into(),
        }));
        s.update(&[], &[], &BTreeSet::new());
        assert_eq!(s.status(LW_LEDGE, false), CheckStatus::InLogic);
    }

    /// Plant Beans points every soil's planted value at the bean's `IsGet`.
    #[test]
    fn with_plant_beans_a_bean_held_once_plants_every_soil() {
        let settings = Settings::from([
            (crate::settings::BEANS.into(), "shuffled".into()),
            (crate::settings::PLANT_BEANS.into(), true.into()),
        ]);
        let Some(mut s) = standing(&settings, &[]) else {
            return;
        };
        but_beans(&mut s, &[]);
        assert_ne!(s.status(LW_LEDGE, false), CheckStatus::InLogic);
        but_beans(&mut s, &[got_key(&bean())]);
        assert_eq!(s.status(LW_LEDGE, false), CheckStatus::InLogic);
    }
}

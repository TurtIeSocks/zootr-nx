//! The events and boss defeats as the game shows them: each one's save
//! value and the values that say it's done ([`vocab::Done`]), a live
//! change read as the save holds it, and where each one happens in a
//! seed's world.

use anyhow::Result;
use oot_api::Step;
use ounce_formats::murmur3;

use crate::logic::World;
use crate::rules::Words;
use crate::rules::vocab::{self, Done};
use crate::savefile::Change;

/// An event or boss defeat as the save shows it ([`vocab::Done`]).
pub(super) struct Event {
    /// The item its source gives: `Beat_` or `Event_` and its name.
    pub(super) item: String,
    /// The save value that says it's done.
    pub(super) key: u32,
    /// The quest step that says it's done, itself or past it. None for a
    /// Bool, done once set.
    done: Option<Step>,
}

impl Event {
    /// Each [`vocab::done`] row.
    pub(super) fn all() -> Result<Vec<Self>> {
        let event = |(word, done): (&str, Done)| -> Result<Self> {
            let key = vocab::done_key(word, done)?;
            let done = match done {
                Done::Step(step) => Some(step),
                Done::Bool | Done::Played => None,
            };
            let key = murmur3(key.as_bytes());
            let item = vocab::id(word)?;
            Ok(Self { item, key, done })
        };
        vocab::done().map(event).collect()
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
        .filter(|s| vocab::word_of(&s.item).is_some())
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
    use super::*;
    use oot_api::GetStoneOfFire;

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
}

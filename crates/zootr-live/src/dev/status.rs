//! `zootr dev state` and `dev switches`: what the game is doing, and the
//! dev switches it holds.

use std::fmt;

use anyhow::Result;
use serde::Serialize;

use super::rescue::Rescue;
use super::{Dev, State, Switches};
use crate::live::Memory;

/// What the game is doing, and the black screen rescue's record when the
/// seed keeps one.
#[derive(Serialize)]
pub struct Stated {
    #[serde(flatten)]
    pub state: State,
    pub rescue: Option<Rescue>,
}

impl fmt::Display for Stated {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let State {
            map,
            child,
            loading,
            event,
            ..
        } = &self.state;
        let age = if *child { "child" } else { "adult" };
        write!(f, "{map} as {age}")?;
        let busy = [(*loading, ", loading"), (*event, ", event playing")];
        for (_, words) in busy.iter().filter(|b| b.0) {
            f.write_str(words)?;
        }
        match &self.rescue {
            Some(rescue) => write!(f, "\n{rescue}"),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Switches {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let held = [
            ("health", self.health),
            ("magic", self.magic),
            ("resources", self.resources),
        ];
        let on: Vec<_> = held.iter().filter(|(_, on)| *on).map(|(n, _)| *n).collect();
        match on.is_empty() {
            true => write!(f, "no switches on"),
            false => write!(f, "on: {}", on.join(", ")),
        }
    }
}

impl Dev {
    /// [`Dev::state`] with the rescue's record.
    pub fn stated(&self) -> Result<Stated> {
        Ok(Stated {
            state: self.state()?,
            rescue: self.rescue()?,
        })
    }
}

impl<M: Memory> Dev<M> {
    /// The dev switches the hook holds, after turning them to `set` when
    /// given.
    pub fn switched(&self, set: Option<Switches>) -> Result<Switches> {
        if let Some(switches) = set {
            self.set_switches(switches)?;
        }
        self.switches()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stated(child: bool, loading: bool, event: bool, rescue: Option<Rescue>) -> String {
        let state = State {
            map: "FakeHill_Child".into(),
            child,
            loading,
            event,
            switches: Switches::default(),
        };
        Stated { state, rescue }.to_string()
    }

    #[test]
    fn the_state_says_the_age_and_what_keeps_the_game_busy() {
        assert_eq!(stated(true, false, false, None), "FakeHill_Child as child");
        assert_eq!(
            stated(false, true, false, None),
            "FakeHill_Child as adult, loading"
        );
        assert_eq!(
            stated(false, false, true, None),
            "FakeHill_Child as adult, event playing"
        );
        assert_eq!(
            stated(true, true, true, None),
            "FakeHill_Child as child, loading, event playing"
        );
    }

    #[test]
    fn the_rescue_is_a_line_after_the_state() {
        let rescue = Rescue {
            stage: 0,
            count: 0,
            last: "FakeVillage_Child/FakeGate".into(),
            failed: "FakeCastle/FakeEntrance".into(),
        };
        assert_eq!(
            stated(true, false, false, Some(rescue)),
            "FakeHill_Child as child\nrescues: 0, last good arrival FakeVillage_Child/FakeGate"
        );
    }

    #[test]
    fn the_switches_name_those_on() {
        let none = Switches::default();
        assert_eq!(none.to_string(), "no switches on");
        let some = Switches {
            health: true,
            resources: true,
            ..none
        };
        assert_eq!(some.to_string(), "on: health, resources");
        let all = Switches::from_word(7);
        assert_eq!(all.to_string(), "on: health, magic, resources");
    }
}

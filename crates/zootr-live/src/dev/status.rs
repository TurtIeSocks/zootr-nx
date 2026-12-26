//! `zootr dev state` and `dev switches`: what the game is doing, and the
//! dev switches it holds.

use std::fmt;

use anyhow::{Result, ensure};
use clap::ValueEnum;
use serde::Serialize;

use super::rescue::Rescue;
use super::timing::timed;
use super::{Dev, State, Switches};
use crate::live::{self, Memory};
use zootr_game::saved::SCREEN;
use zootr_game::world::Era;
use zootr_hook::switches;

/// [`SCREEN`] while Link is in play: no menu, title or load.
pub(crate) const SCREEN_PLAY: &str = "None";

/// What the game is doing, and the black screen rescue's record when the
/// seed keeps one.
#[derive(Serialize)]
pub struct Stated {
    #[serde(flatten)]
    pub state: State,
    /// Link has no hearts left ([`Dev::dead`]).
    pub dead: bool,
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
        write!(f, "{map} as {}", Era::from(*child))?;
        let busy = [
            (self.dead, ", dead"),
            (*loading, ", loading"),
            (*event, ", event playing"),
        ];
        for (_, words) in busy.iter().filter(|b| b.0) {
            f.write_str(words)?;
        }
        match &self.rescue {
            Some(rescue) => write!(f, "\n{rescue}"),
            None => Ok(()),
        }
    }
}

/// A dev switch `dev switches` names.
#[derive(Clone, Copy, Debug, PartialEq, clap::ValueEnum)]
pub enum Switch {
    Health,
    Magic,
    Resources,
}

impl Switch {
    /// Its bit in the hook's switches word.
    pub(super) fn bit(self) -> u32 {
        match self {
            Switch::Health => switches::HEALTH,
            Switch::Magic => switches::MAGIC,
            Switch::Resources => switches::RESOURCES,
        }
    }

    fn name(self) -> String {
        let value = self.to_possible_value().expect("no switch is skipped");
        value.get_name().to_owned()
    }
}

/// Every switch's name.
fn names() -> Vec<String> {
    Switch::value_variants().iter().map(|s| s.name()).collect()
}

impl Switches {
    /// The switches `on` names on and the rest off.
    pub fn of(on: &[Switch]) -> Self {
        Self::from_word(on.iter().fold(0, |word, switch| word | switch.bit()))
    }

    /// The switches `names` names on and the rest off. Refuses every name
    /// that isn't a switch's at once.
    pub fn named(names: &[String]) -> Result<Self> {
        let read = |name: &String| Switch::from_str(name, false).ok();
        let bad: Vec<_> = names
            .iter()
            .filter(|n| read(n).is_none())
            .cloned()
            .collect();
        ensure!(
            bad.is_empty(),
            "no switch is called {}: there's {}",
            bad.join(", "),
            self::names().join(", ")
        );
        Ok(Self::of(&names.iter().filter_map(read).collect::<Vec<_>>()))
    }
}

impl fmt::Display for Switches {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = self.word();
        let on: Vec<_> = (Switch::value_variants().iter())
            .filter(|switch| word & switch.bit() != 0)
            .map(|switch| switch.name())
            .collect();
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
            state: timed("state", || self.state())?,
            dead: timed("dead", || self.dead())?,
            rescue: timed("rescue", || self.rescue())?,
        })
    }
}

impl<M: Memory> Dev<M> {
    /// Link is in play: no menu, title, load, event or arrival. The screen
    /// reads play before the title too, with no file loaded yet: no map
    /// then (#1090).
    pub fn in_play(&self) -> Result<bool> {
        Ok(self.read(SCREEN)? == live::hash(SCREEN_PLAY)?
            && !self.map()?.is_empty()
            && !self.busy()?)
    }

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
    use crate::dev::tests::playing;

    fn stated(child: bool, loading: bool, event: bool, rescue: Option<Rescue>) -> String {
        let state = State {
            map: "FakeHill_Child".into(),
            child,
            loading,
            event,
            switches: Switches::default(),
        };
        let dead = false;
        Stated {
            state,
            dead,
            rescue,
        }
        .to_string()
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
    fn a_menu_or_no_map_is_out_of_play() {
        let in_play = |map, screen: &str| {
            let screen = live::hash(screen).unwrap().to_le_bytes();
            playing(map, &[("Enum", SCREEN.id(), &screen)])
                .in_play()
                .unwrap()
        };
        assert!(in_play("FakeHill_Child", SCREEN_PLAY));
        assert!(!in_play("FakeHill_Child", "FakeMenu"));
        assert!(!in_play("", SCREEN_PLAY), "before the title");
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

    #[test]
    fn switches_are_named_as_they_show() {
        let named = |names: &[&str]| {
            Switches::named(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>())
        };
        let some = named(&["resources", "health"]).unwrap();
        assert_eq!(some.to_string(), "on: health, resources");
        assert_eq!(named(&[]).unwrap(), Switches::default());
        let bad = named(&["helth", "magic", "ammo"]).unwrap_err().to_string();
        assert!(bad.starts_with("no switch is called helth, ammo"), "{bad}");
    }
}

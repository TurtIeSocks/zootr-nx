//! `play`: an event started by name, as a trigger starts it, checked
//! against the game's own list before anything is sent.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::OnceLock;
use std::time::Instant;

use anyhow::{Result, bail};
use ounce_formats::Romfs;
use serde::Serialize;

use super::{Dev, PLAY_WAIT, Request, TICK};
use crate::live::Memory;
use crate::{nearest, rsdb};

/// What playing an event did.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Started {
    pub event: String,
    /// An event was playing within [`PLAY_WAIT`] of the request.
    pub started: bool,
}

impl fmt::Display for Started {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let event = &self.event;
        match self.started {
            true => write!(f, "played {event}"),
            false => write!(
                f,
                "sent {event}, but no event started: the game may hold it back (a door not \
                 opened, a quest step not reached)"
            ),
        }
    }
}

/// Every event the game starts by name, its own lookup's, from the first
/// dump asked.
pub fn events(romfs: &Romfs) -> Result<&'static BTreeSet<String>> {
    static EVENTS: OnceLock<BTreeSet<String>> = OnceLock::new();
    crate::find::once(&EVENTS, || Ok(rsdb::events(romfs)?.into_keys().collect()))
}

/// Refuses `event` unless `known` has it, offering the names nearest it.
fn known(event: &str, known: &BTreeSet<String>) -> Result<()> {
    if known.contains(event) {
        return Ok(());
    }
    let near = nearest::offer(event, known.iter().map(String::as_str));
    bail!("{event} isn't an event the game starts by name{near}")
}

impl<M: Memory> Dev<M> {
    /// Play `event` with Link as its starter, and say whether it started.
    /// One the game has no name for is refused before it's sent.
    pub fn play(&self, romfs: &Romfs, event: &str) -> Result<Started> {
        known(event, events(romfs)?)?;
        Ok(Started {
            event: event.into(),
            started: self.start(event)?,
        })
    }

    /// [`Dev::play`] unchecked. The hook takes any request, but the game
    /// may not start the event (Bongo Bongo's appear, 2026-11-30): that
    /// read as "sent" alone.
    pub fn start(&self, event: &str) -> Result<bool> {
        self.ask(&Request::Play(event.to_owned()))?;
        let start = Instant::now();
        while start.elapsed() < PLAY_WAIT {
            if self.event()? {
                return Ok(true);
            }
            std::thread::sleep(TICK);
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::scene;

    #[test]
    fn an_event_the_game_has_no_name_for_is_refused_with_the_nearest() {
        let names: BTreeSet<String> = ["FakeEvent_0010", "FakeEvent_0020"]
            .map(String::from)
            .into();
        assert!(known("FakeEvent_0010", &names).is_ok());
        let err = known("FakeEvent_001", &names).unwrap_err().to_string();
        assert_eq!(
            err,
            "FakeEvent_001 isn't an event the game starts by name. Nearest: FakeEvent_0010, \
             FakeEvent_0020"
        );
    }

    #[test]
    fn a_play_says_whether_the_event_started() {
        let said = |started| {
            let event = "FakeEvent_0010".into();
            Started { event, started }.to_string()
        };
        assert_eq!(said(true), "played FakeEvent_0010");
        assert!(said(false).starts_with("sent FakeEvent_0010, but no event started"));
    }

    #[test]
    fn the_games_events_hold_the_arrival_a_teleport_plays() {
        let Some(romfs) = dev_dump() else { return };
        let events = events(&romfs).unwrap();
        assert!(events.contains(scene::SY_BANC_CHANGE_ARRIVE.get()));
    }
}

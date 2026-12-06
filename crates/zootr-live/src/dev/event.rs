//! `play`: an event started by name, as a trigger starts it. The dump
//! can't know every name a seed's game has (a seed adds its own), so
//! [`Dev::play`] refuses nothing: an event that didn't start is offered
//! the dump's events like it. The installed seed's own table
//! ([`installed`]) holds them all.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use ounce_formats::{BymlDoc, Romfs};
use serde::Serialize;

use super::{Dev, PLAY_WAIT, Request, TICK};
use crate::live::Memory;
use crate::per_dump::PerDump;
use crate::{nearest, rsdb};

/// How long a [`Dev::play`] takes at most: the wait for its event.
pub const BUDGET: Duration = PLAY_WAIT;

/// What playing an event did.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Started {
    pub event: String,
    /// An event was playing within [`PLAY_WAIT`] of the request.
    pub started: bool,
    /// When it didn't start and the dump has no event of its name, the
    /// dump's events nearest it: a hint, as a seed adds events the dump
    /// lacks.
    pub like: Vec<String>,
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
        }?;
        match self.like.as_slice() {
            [] => Ok(()),
            like => write!(f, "\nthe dump's events like it: {}", like.join(", ")),
        }
    }
}

/// Every event the plain dump starts by name, its own lookup's, once per
/// dump. A seed's game may have more.
pub fn events(romfs: &Romfs) -> Result<Arc<BTreeSet<String>>> {
    static EVENTS: PerDump<Arc<BTreeSet<String>>> = PerDump::new();
    EVENTS.get(romfs, || {
        Ok(Arc::new(rsdb::events(romfs)?.into_keys().collect()))
    })
}

/// Every event the installed seed's game starts by name: the seed's event
/// table, which it writes whole with the events it adds, else the dump's
/// when the target holds none, as a game with no seed's reads it.
pub fn installed(romfs: &Romfs) -> Result<Arc<BTreeSet<String>>> {
    let rel = rsdb::path(rsdb::EVENTS);
    let seed = crate::config::Config::load()
        .and_then(|c| Ok(c.target()?.mod_dir.join("romfs").join(&rel)))
        .and_then(|file| Ok(std::fs::read(file)?));
    match seed {
        Ok(raw) => {
            let doc = BymlDoc::parse(&romfs.dicts().decompress(&rel, &raw)?)?;
            Ok(Arc::new(rsdb::runs(&doc).into_keys().collect()))
        }
        Err(_) => events(romfs),
    }
}

/// An event no row of the game's event table names.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Unknown {
    pub event: String,
    /// The table's events nearest it.
    pub like: Vec<String>,
}

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} is no event the game starts by name", self.event)?;
        match self.like.as_slice() {
            [] => Ok(()),
            like => write!(f, ". Like it: {}", like.join(", ")),
        }
    }
}

impl std::error::Error for Unknown {}

/// `event`, when `events` (the game's table, [`installed`]) has it;
/// refused with those like it otherwise.
pub fn known(event: &str, events: &BTreeSet<String>) -> Result<(), Unknown> {
    match events.contains(event) {
        true => Ok(()),
        false => Err(Unknown {
            event: event.into(),
            like: like(event, events),
        }),
    }
}

/// The names in `events` nearest `event`, none when it is one of them.
fn like(event: &str, events: &BTreeSet<String>) -> Vec<String> {
    if events.contains(event) {
        return Vec::new();
    }
    let near = nearest::nearest(event, events.iter().map(String::as_str));
    near.into_iter().map(String::from).collect()
}

impl<M: Memory> Dev<M> {
    /// Play `event` with Link as its starter, and say whether it started.
    /// One that didn't is offered the dump's events like it.
    pub fn play(&self, romfs: &Romfs, event: &str) -> Result<Started> {
        self.played(event, || events(romfs))
    }

    /// [`Dev::play`], reading the dump's events from `events` only when
    /// the event didn't start. Failing to read them only loses the hint.
    fn played(
        &self,
        event: &str,
        events: impl FnOnce() -> Result<Arc<BTreeSet<String>>>,
    ) -> Result<Started> {
        let started = self.start(event)?;
        let like = match started {
            true => Vec::new(),
            false => events().map(|e| like(event, &e)).unwrap_or_default(),
        };
        Ok(Started {
            event: event.into(),
            started,
            like,
        })
    }

    /// [`Dev::play`] without the hint. The hook takes any request, but the
    /// game may not start the event (Bongo Bongo's appear, 2026-11-30):
    /// that read as "sent" alone.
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
    use std::mem::offset_of;

    use zootr_hook::{MAILBOX, Mailbox, NAME};

    use super::*;
    use crate::dev::tests::hooked_with;
    use crate::game::dev_dump;
    use crate::known::scene;
    use crate::patch;

    fn names() -> BTreeSet<String> {
        ["FakeEvent_0010", "FakeEvent_0020"]
            .map(String::from)
            .into()
    }

    #[test]
    fn an_event_the_dumps_list_lacks_is_still_sent() {
        // The events slot points at a manager with no event list yet,
        // which reads as an event playing.
        let dev = hooked_with(|main| {
            let slot = main + u64::from(patch::OFFSETS.got.events);
            vec![
                (slot, 0x20_0000u64.to_le_bytes().into()),
                (0x20_0000, vec![0; 8]),
            ]
        });
        let started = (dev.played("Zzz_FakeEvent", || Ok(Arc::new(names())))).unwrap();
        assert!(started.started);
        assert!(started.like.is_empty());
        let mail = dev.main + u64::from(MAILBOX) + offset_of!(Mailbox, map) as u64;
        let sent = dev.game.read(mail, NAME).unwrap();
        assert!(sent.starts_with(b"Zzz_FakeEvent\0"));
    }

    #[test]
    fn an_event_that_didnt_start_is_offered_the_dumps_events_like_it() {
        assert_eq!(
            like("FakeEvent_001", &names()),
            ["FakeEvent_0010", "FakeEvent_0020"]
        );
        assert!(
            like("FakeEvent_0010", &names()).is_empty(),
            "the dump has it"
        );
        assert!(like("Zzz_FakeOther", &names()).is_empty(), "nothing near");
    }

    #[test]
    fn an_event_the_table_lacks_is_refused_with_those_like_it() {
        assert!(known("FakeEvent_0010", &names()).is_ok());
        let unknown = known("FakeEvent_001", &names()).unwrap_err();
        assert_eq!(unknown.like, ["FakeEvent_0010", "FakeEvent_0020"]);
        assert_eq!(
            unknown.to_string(),
            "FakeEvent_001 is no event the game starts by name. Like it: FakeEvent_0010, \
             FakeEvent_0020"
        );
    }

    #[test]
    fn a_play_says_whether_the_event_started() {
        let said = |started, like: &[&str]| {
            let event = "FakeEvent_001".into();
            let like = like.iter().map(|s| s.to_string()).collect();
            Started {
                event,
                started,
                like,
            }
            .to_string()
        };
        assert_eq!(said(true, &[]), "played FakeEvent_001");
        let held = said(false, &[]);
        assert_eq!(
            held,
            "sent FakeEvent_001, but no event started: the game may hold it back (a door not \
             opened, a quest step not reached)"
        );
        assert_eq!(
            said(false, &["FakeEvent_0010"]),
            format!("{held}\nthe dump's events like it: FakeEvent_0010")
        );
    }

    #[test]
    fn the_games_events_hold_the_arrival_a_teleport_plays() {
        let Some(romfs) = dev_dump() else { return };
        let events = events(&romfs).unwrap();
        assert!(events.contains(scene::SY_BANC_CHANGE_ARRIVE.get()));
    }
}

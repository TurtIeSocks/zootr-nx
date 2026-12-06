//! `zootr dev time`: the game's time of day, read and set.

use std::fmt;

use anyhow::{Result, ensure};
use serde::Serialize;
use zootr_hook::clock::{SECONDS, WORLD_CLOCK};

use super::{Dev, Request};
use crate::live::Memory;
use crate::patch;

/// A day's seconds. The clock wraps midnight, so a live one is under it.
const DAY: u32 = 86_400;

/// An hour the game's clock was set to, with the hook's word for it.
#[derive(Debug, Serialize)]
pub struct Timed {
    pub hour: u32,
    pub done: &'static str,
}

impl fmt::Display for Timed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.done)
    }
}

/// What the game's clock reads.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "GameClock")]
pub struct Clock {
    pub hour: u32,
    pub minute: u32,
}

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

impl<M: Memory> Dev<M> {
    /// Set the game's clock to `hour`, 0 to 23.
    pub fn set_time(&self, hour: u32) -> Result<Timed> {
        let done = self.ask(&Request::Time(hour))?;
        Ok(Timed { hour, done })
    }

    /// What the game's clock reads, walking the chain the hook's
    /// [`Ask::Time`](zootr_hook::Ask::Time) walks to set it: the WorldMgr,
    /// its clock object, and the seconds in it. Each address comes from the
    /// read before it.
    pub fn clock(&self) -> Result<Clock> {
        let entry = step(&self.game, self.main + u64::from(patch::OFFSETS.got.world))?;
        let world = step(&self.game, entry)?;
        let clock = step(&self.game, world + WORLD_CLOCK as u64)?;
        let secs = self.game.u32(clock + SECONDS as u64)?;
        ensure!(secs < DAY, "{clock} isn't the world clock: {secs} seconds");
        Ok(secs.into())
    }
}

/// `*at`, refusing a null one: one step down the chain to the clock.
fn step<M: Memory>(game: &M, at: u64) -> Result<u64> {
    let next = game.u64(at)?;
    ensure!(next != 0, "the world's clock isn't up yet");
    Ok(next)
}

impl From<u32> for Clock {
    fn from(secs: u32) -> Self {
        Self {
            hour: secs / 3600,
            minute: secs % 3600 / 60,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::dev::tests::hooked;
    use crate::live::tests::Fake;

    use super::*;

    /// A fake game with the chain [`Dev::clock`] walks: the pointer in
    /// `main + got.world`, the WorldMgr it points at, the clock object at its
    /// `WORLD_CLOCK`, and `secs` at `SECONDS` in that object.
    fn clocked(secs: u32) -> Dev<Fake> {
        let main = 0x10_0000;
        let (entry, world, object): (u64, u64, u64) = (0x20_0000, 0x30_0000, 0x40_0000);
        let mut clock = vec![0; 0x60];
        clock[SECONDS..SECONDS + 4].copy_from_slice(&secs.to_le_bytes());
        let fake = Fake::new(vec![
            (
                main + u64::from(patch::OFFSETS.got.world),
                entry.to_le_bytes().to_vec(),
            ),
            (entry, world.to_le_bytes().to_vec()),
            (world + WORLD_CLOCK as u64, object.to_le_bytes().to_vec()),
            (object, clock),
        ]);
        Dev {
            game: fake,
            global: main + u64::from(patch::OFFSETS.got.gamedata),
            main,
            asking: Default::default(),
        }
    }

    #[test]
    fn setting_the_clock_says_the_hooks_word() {
        let dev = hooked();
        assert_eq!(dev.set_time(6).unwrap().to_string(), "set");
        let err = dev.set_time(24).unwrap_err();
        assert_eq!(err.to_string(), "an hour is 0 to 23");
    }

    #[test]
    fn the_clock_reads_the_seconds_in_its_object() {
        assert_eq!(clocked(52_320).clock().unwrap().to_string(), "14:32");
        assert_eq!(
            clocked(52_320).clock().unwrap(),
            Clock {
                hour: 14,
                minute: 32
            }
        );
    }

    #[test]
    fn a_clock_nobody_set_reads_midnight() {
        assert_eq!(clocked(0).clock().unwrap().to_string(), "00:00");
    }

    #[test]
    fn seconds_past_a_day_are_not_the_clock() {
        let err = clocked(86_400).clock().unwrap_err();
        assert!(
            err.to_string()
                .ends_with("isn't the world clock: 86400 seconds")
        );
    }

    #[test]
    fn a_chain_that_leads_nowhere_says_so() {
        let main = 0x10_0000;
        let fake = Fake::new(vec![(
            main + u64::from(patch::OFFSETS.got.world),
            0u64.to_le_bytes().to_vec(),
        )]);
        let dev = Dev {
            game: fake,
            global: main + u64::from(patch::OFFSETS.got.gamedata),
            main,
            asking: Default::default(),
        };
        assert_eq!(
            dev.clock().unwrap_err().to_string(),
            "the world's clock isn't up yet"
        );
    }
}

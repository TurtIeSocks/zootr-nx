//! The black screen rescue as `dev state` shows it: the hook's stage, and
//! the record every seed keeps in GameData (`zootr_hook::rescue`).

use std::fmt;
use std::mem::offset_of;

use anyhow::Result;
use serde::Serialize;
use zootr_hook::Shared;
use zootr_hook::rescue::{Stage, Watch};

use super::Dev;
use crate::live::{Memory, Unheld};
use zootr_game::saved::{self, Saved, String64};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Rescue {
    /// The hook's [`zootr_hook::rescue::Stage`], 0 when none runs.
    pub stage: u32,
    pub count: i32,
    /// The last good arrival, and the last rescue's stuck one, as
    /// `MAP/SPOT`.
    pub last: String,
    pub failed: String,
}

impl<M: Memory> Dev<M> {
    /// `None` on a seed from before the rescue.
    pub fn rescue(&self) -> Result<Option<Rescue>> {
        let place = |map: Saved<String64>, spot: Saved<String64>| -> Result<String> {
            Ok(format!("{}/{}", self.read(map)?, self.read(spot)?))
        };
        let count = match self.read(saved::RESCUES) {
            Err(e) if e.is::<Unheld>() => return Ok(None),
            count => count?,
        };
        Ok(Some(Rescue {
            stage: self.game.u32(
                self.main
                    .shared(offset_of!(Shared, rescue) + offset_of!(Watch, stage)),
            )?,
            count,
            last: place(saved::LAST_MAP, saved::LAST_SPOT)?,
            failed: place(saved::FAILED_MAP, saved::FAILED_SPOT)?,
        }))
    }
}

impl fmt::Display for Rescue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let running = match self.stage {
            s if s == Stage::None as u32 => "",
            s if s == Stage::Last as u32 || s == Stage::Start as u32 => ", sending Link back",
            s if s == Stage::Sent as u32 => ", waiting for Link to arrive",
            _ => ", telling Link",
        };
        write!(
            f,
            "rescues: {}{running}, last good arrival {}",
            self.count, self.last
        )?;
        if self.count > 0 {
            write!(f, ", last stuck at {}", self.failed)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::tests::hooked_game;
    use crate::live::tests::ints;

    #[test]
    fn a_seed_without_the_record_has_no_rescue() {
        let dev = hooked_game(ints([5, 7]), 0x1000);
        assert_eq!(dev.rescue().unwrap(), None);
    }

    #[test]
    fn a_rescue_reads_as_one_line() {
        let r = Rescue {
            stage: 0,
            count: 1,
            last: "FakeVillage_Child/FakeGate".into(),
            failed: "FakeCastle/FakeEntrance".into(),
        };
        assert_eq!(
            r.to_string(),
            "rescues: 1, last good arrival FakeVillage_Child/FakeGate, \
             last stuck at FakeCastle/FakeEntrance"
        );
    }
}

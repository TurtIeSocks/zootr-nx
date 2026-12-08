//! The black screen rescue as `dev state` shows it: the hook's stage, and
//! the record every seed keeps in GameData (`zootr_hook::rescue`).

use std::fmt;
use std::mem::offset_of;

use anyhow::Result;
use serde::Serialize;
use zootr_hook::Shared;
use zootr_hook::rescue::{COUNT, FAILED, LAST, Watch};

use super::Dev;
use crate::live::Memory;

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

impl Dev {
    /// `None` on a seed from before the rescue.
    pub fn rescue(&self) -> Result<Option<Rescue>> {
        let count = self.value_of(COUNT)?;
        let place = |[map, spot]: [u32; 2]| -> Result<String> {
            let [map, spot] = [map, spot].map(|h| self.value_of(h).map(|b| text(&b)));
            Ok(format!("{}/{}", map?, spot?))
        };
        Ok(Some(Rescue {
            stage: self.game.u32(
                self.main
                    .shared(offset_of!(Shared, rescue) + offset_of!(Watch, stage)),
            )?,
            count: i32::from_le_bytes(count[..4].try_into()?),
            last: place([LAST[0], LAST[1]])?,
            failed: place(FAILED)?,
        }))
    }
}

/// A String64's text, up to its NUL.
fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into()
}

impl fmt::Display for Rescue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let running = match self.stage {
            0 => "",
            1 | 2 => ", sending Link back",
            3 => ", waiting for Link to arrive",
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
        assert_eq!(text(b"Kokiri\0xx"), "Kokiri");
    }
}

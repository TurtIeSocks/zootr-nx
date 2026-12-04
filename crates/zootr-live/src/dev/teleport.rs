//! `zootr dev teleport`: take Link to a place, and when asked beside an
//! actor of its map.

use std::fmt;
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::stand::{self, Spot, Warped};
use super::{Dev, Place, known, places};
use crate::live::Memory;
use crate::world::Era;

/// A teleport, and the warp beside an actor after it.
#[derive(Serialize)]
pub struct Teleported {
    /// The hook's word for the teleport.
    pub went: &'static str,
    pub beside: Option<Warped>,
}

impl fmt::Display for Teleported {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.went)?;
        match &self.beside {
            Some(warped) => write!(f, ", then {warped}"),
            None => Ok(()),
        }
    }
}

impl<M: Memory> Dev<M> {
    /// Teleport to `place` (`MAP/SPOT`) as `age` when given, and when
    /// `near` names an actor of its map, warp to its `spot` once Link has
    /// landed, as `dev warp` does. Refuses a place no exit arrives at, an
    /// actor the map doesn't place, and `top` or `below` of one with no
    /// body, before anything is sent.
    pub fn teleport(
        &self,
        romfs: &Romfs,
        game: &Path,
        place: &str,
        near: Option<&str>,
        spot: Spot,
        age: Option<Era>,
    ) -> Result<Teleported> {
        let place = Place::parse(place)?;
        known(&place, &places(romfs)?)?;
        let aim = near
            .map(|actor| stand::aim(romfs, &place.map, actor, spot))
            .transpose()?;
        let went = self.go_as(&place, age.map(|a| a == Era::Child))?;
        let beside = match aim {
            Some(aim) => {
                self.land(&place.map)?;
                Some(aim.land(self, romfs, game)?)
            }
            None => None,
        };
        Ok(Teleported { went, beside })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_teleport_says_the_warp_after_it_when_there_was_one() {
        let alone = Teleported {
            went: "sent",
            beside: None,
        };
        assert_eq!(alone.to_string(), "sent");
        let beside = Teleported {
            went: "sent",
            beside: Some(Warped {
                done: "warped",
                target: "FakeStatue".into(),
                placed: Some(stand::Placed {
                    spot: Spot::Top,
                    live: true,
                    auto: None,
                }),
                yaw: None,
                thrown: None,
            }),
        };
        assert_eq!(
            beside.to_string(),
            "sent, then warped on top of FakeStatue (where it stands live)"
        );
    }
}

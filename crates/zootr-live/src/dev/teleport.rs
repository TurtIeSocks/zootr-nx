//! `zootr dev teleport`: take Link to a place, and when asked beside an
//! actor of its map.

use std::fmt;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::{Dev, Place, known, places};
use crate::live::Memory;
use crate::warp::{self, Side};
use crate::world::Era;

/// A teleport, and the warp beside an actor after it.
#[derive(Serialize)]
pub struct Teleported {
    /// The hook's word for the teleport.
    pub went: &'static str,
    pub beside: Option<Beside>,
}

/// The warp to an actor's side once the teleport landed.
#[derive(Serialize)]
pub struct Beside {
    /// The hook's word for the warp.
    pub warped: &'static str,
    pub actor: String,
}

impl fmt::Display for Teleported {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.went)?;
        match &self.beside {
            Some(Beside { warped, actor }) => write!(f, ", then {warped} beside {actor}"),
            None => Ok(()),
        }
    }
}

impl<M: Memory> Dev<M> {
    /// Teleport to `place` (`MAP/SPOT`) as `age` when given, and when
    /// `near` names an actor of its map, warp to its `side` once Link has
    /// landed. Refuses a place no exit arrives at, and an actor the map
    /// doesn't place, before anything is sent.
    pub fn teleport(
        &self,
        romfs: &Romfs,
        place: &str,
        near: Option<&str>,
        side: Side,
        age: Option<Era>,
    ) -> Result<Teleported> {
        let place = Place::parse(place)?;
        known(&place, &places(romfs)?)?;
        let at = near
            .map(|actor| warp::spot(romfs, &place.map, actor, side))
            .transpose()?;
        let went = self.go_as(&place, age.map(|a| a == Era::Child))?;
        let beside = match near.zip(at) {
            Some((actor, at)) => {
                self.land(&place.map)?;
                let warped = self.warp(at)?;
                Some(Beside {
                    warped,
                    actor: actor.into(),
                })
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
            beside: Some(Beside {
                warped: "warped",
                actor: "FakeStatue".into(),
            }),
        };
        assert_eq!(beside.to_string(), "sent, then warped beside FakeStatue");
    }
}

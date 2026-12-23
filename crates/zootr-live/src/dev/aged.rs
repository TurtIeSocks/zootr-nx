//! `zootr dev age`: what switching Link's age did.

use std::collections::BTreeSet;
use std::fmt;

use anyhow::{Context, Result};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::{Dev, Place, Request, State, known, other_age, spots, twin};
use crate::live::Memory;
use zootr_game::world::Era;

/// How Link's age was switched, with the hook's word for it.
#[derive(Serialize)]
pub enum Aged {
    /// The map has no other-age twin: Link swapped where he stands.
    InPlace {
        done: &'static str,
        child: bool,
        /// How far the swap moved him, in m.
        moved: f32,
    },
    /// Link landed at an arrival point of the other age.
    To { done: &'static str, place: Place },
}

impl fmt::Display for Aged {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Aged::InPlace { done, child, moved } => {
                let age = Era::from(*child);
                write!(f, "{done}: {age}, moved {moved:.2} m")
            }
            Aged::To { done, place } => write!(f, "{done}, to {place}"),
        }
    }
}

impl<M: Memory> Dev<M> {
    /// [`Dev::switch_age`] among `romfs`'s places, as `dev age` does.
    pub fn switch_age_in(&self, romfs: &Romfs) -> Result<Aged> {
        self.switch_age(romfs, &super::places(romfs)?)
    }

    /// Switch age. On a map with an other-age twin, land where
    /// [`other_age`] says: the arrival point nearest Link. A spot no exit
    /// arrives at is refused: the game would sit on a black screen. On one
    /// without (a dungeon, an interior), swap where Link stands.
    pub fn switch_age(&self, romfs: &Romfs, places: &BTreeSet<Place>) -> Result<Aged> {
        let State { map, child, .. } = self.state()?;
        let spots = match twin(&map, child) {
            Some(twin) => spots(romfs, &twin)?,
            None => {
                let was = self.link()?;
                let done = self.ask(&Request::AgeHere)?;
                let moved = dist(was, self.link()?);
                let child = self.state()?.child;
                return Ok(Aged::InPlace { done, child, moved });
            }
        };
        let place = other_age(&map, child, places, self.link()?, &spots)
            .with_context(|| format!("no arrival point listed for {map}'s other age"))?;
        known(&place, places)?;
        let done = self.ask(&Request::Age(place.clone(), None))?;
        Ok(Aged::To { done, place })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_age_switch_says_where_it_left_link() {
        let in_place = |child| Aged::InPlace {
            done: "swapped in place",
            child,
            moved: 1.5,
        };
        assert_eq!(
            in_place(true).to_string(),
            "swapped in place: child, moved 1.50 m"
        );
        assert_eq!(
            in_place(false).to_string(),
            "swapped in place: adult, moved 1.50 m"
        );
        let to = Aged::To {
            done: "sent",
            place: Place::parse("FakeHill_Adult/FakeGate").unwrap(),
        };
        assert_eq!(to.to_string(), "sent, to FakeHill_Adult/FakeGate");
    }
}

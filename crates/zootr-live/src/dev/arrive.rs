//! A warp in one call: to a map spot `MAP/SPOT` by teleport, as the place's
//! age, or beside a target of Link's map. Values held through the load,
//! then where Link landed and the verdict on it.

use std::fmt;
use std::str::FromStr;

use anyhow::{Result, bail};
use serde::Serialize;

use super::stand::{self, Spot, Warped};
use super::{Dev, Place, hold};
use crate::live::Memory;
use crate::nav::bounds::{Reader, Verdict, Where};
use crate::target::Target;
use crate::world::Era;

/// Where a warp goes: a map spot, or a target of Link's map.
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    Place(Place),
    Target(Target),
}

impl FromStr for To {
    type Err = anyhow::Error;

    /// A `MAP/SPOT` when it holds a `/`, else a target.
    fn from_str(text: &str) -> Result<Self> {
        Ok(match text.contains('/') {
            true => To::Place(Place::parse(text)?),
            false => To::Target(text.parse()?),
        })
    }
}

impl fmt::Display for To {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            To::Place(place) => write!(f, "{place}"),
            To::Target(target) => write!(f, "{target}"),
        }
    }
}

/// Where Link landed, or why that couldn't be read.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Landing {
    Read(Where),
    Unread(Verdict),
}

impl fmt::Display for Landing {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Landing::Read(at) => write!(f, "{at}"),
            Landing::Unread(verdict) => write!(f, "{verdict}"),
        }
    }
}

/// What a warp did: the teleport's word, the warp beside a thing, the
/// values held, and where Link landed.
#[derive(Serialize)]
pub struct Arrived {
    pub to: String,
    /// The hook's word for the teleport, `None` for a warp in Link's map.
    pub went: Option<&'static str>,
    pub beside: Option<Warped>,
    pub held: Vec<String>,
    #[serde(rename = "where")]
    pub landed: Landing,
}

impl fmt::Display for Arrived {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (self.went, &self.beside) {
            (Some(went), Some(beside)) => write!(f, "{went}, then {beside}")?,
            (Some(went), None) => write!(f, "{went}")?,
            (None, Some(beside)) => write!(f, "{beside}")?,
            (None, None) => write!(f, "to {}", self.to)?,
        }
        if !self.held.is_empty() {
            write!(f, "\nheld through the load: {}", self.held.join(", "))?;
        }
        write!(f, "\n{}", self.landed)
    }
}

/// Why a warp to `to` asked `near` and as `age` is refused, with Link a
/// `child` or not, before anything is sent.
fn refused(to: &To, near: Option<&str>, age: Option<Era>, child: bool) -> Option<String> {
    let To::Target(target) = to else {
        return None;
    };
    if near.is_some() {
        return Some(format!(
            "{target} is a target of Link's map: beside one goes with a MAP/SPOT"
        ));
    }
    let asked = age.filter(|a| *a != Era::from(child))?;
    Some(format!(
        "Link is {} and {target} is in his map: a warp as {asked} takes a MAP/SPOT",
        Era::from(child)
    ))
}

/// Warp Link to `to` as `age` when given: a map spot teleports (the age
/// switching first when the place is the other age's), then beside `near`
/// of its map at `side`; a target of Link's map warps beside it at `side`.
/// `hold`'s entries ([`hold::preset`]) are written before and all through
/// the load. Where he landed is read through `reader`.
pub fn arrive<M: Memory>(
    dev: &Dev<M>,
    reader: &Reader,
    to: &To,
    near: Option<&str>,
    side: Spot,
    age: Option<Era>,
    hold: &[String],
) -> Result<Arrived> {
    let (romfs, game) = (reader.romfs(), reader.game());
    let (went, beside) = match to {
        To::Place(place) => {
            let place = place.to_string();
            let teleported =
                dev.teleport_holding(romfs, game, &place, near, side, age, Some(hold))?;
            (Some(teleported.went), teleported.beside)
        }
        To::Target(target) => {
            if let Some(why) = refused(to, near, age, dev.child()?) {
                bail!(why);
            }
            hold::hold(dev, hold)?;
            (None, Some(stand::warp(dev, romfs, game, target, side)?))
        }
    };
    let landed = match reader.read(dev) {
        Ok(at) => Landing::Read(at),
        Err(e) => Landing::Unread(Verdict::Unknown(format!("where: {e:#}"))),
    };
    Ok(Arrived {
        to: to.to_string(),
        went,
        beside,
        held: hold.to_vec(),
        landed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spot_teleports_and_anything_else_is_a_target() {
        let to: To = "FakeVillage_Child/FakeGate".parse().unwrap();
        assert_eq!(
            to,
            To::Place(Place::parse("FakeVillage_Child/FakeGate").unwrap())
        );
        for target in ["123", "-40,118,20", "Obj_FakeChest"] {
            assert_eq!(
                target.parse::<To>().unwrap(),
                To::Target(target.parse().unwrap())
            );
        }
        assert!("FakeVillage_Child/".parse::<To>().is_err());
    }

    #[test]
    fn a_target_keeps_link_s_age_and_takes_no_near() {
        let target: To = "123".parse().unwrap();
        assert_eq!(refused(&target, None, None, true), None);
        assert_eq!(refused(&target, None, Some(Era::Child), true), None);
        assert_eq!(
            refused(&target, None, Some(Era::Adult), true).unwrap(),
            "Link is child and 123 is in his map: a warp as adult takes a MAP/SPOT"
        );
        assert!(refused(&target, Some("Obj_FakeChest"), None, true).is_some());
        let place: To = "FakeTemple/FakeGate".parse().unwrap();
        assert_eq!(refused(&place, Some("123"), Some(Era::Adult), true), None);
    }

    fn arrived(went: Option<&'static str>, beside: Option<Warped>, held: &[&str]) -> Arrived {
        Arrived {
            to: "FakeTemple/FakeGate".into(),
            went,
            beside,
            held: held.iter().map(|h| h.to_string()).collect(),
            landed: Landing::Unread(Verdict::Unknown("where: no game".into())),
        }
    }

    fn statue() -> Warped {
        Warped {
            done: "warped",
            target: "FakeStatue".into(),
            placed: Some(stand::Placed {
                spot: Spot::Top,
                live: true,
                auto: None,
            }),
            yaw: None,
            thrown: None,
        }
    }

    #[test]
    fn an_arrival_says_each_way_it_went_and_what_it_held() {
        let sent = arrived(Some("sent"), None, &["FakeFlag", "FakeDepth=9"]);
        assert_eq!(
            sent.to_string(),
            "sent\nheld through the load: FakeFlag, FakeDepth=9\nunknown (where: no game)"
        );
        let beside = arrived(None, Some(statue()), &[]);
        assert_eq!(
            beside.to_string(),
            "warped on top of FakeStatue (where it stands live)\nunknown (where: no game)"
        );
        let both = arrived(Some("sent"), Some(statue()), &[]);
        assert!(both.to_string().starts_with("sent, then warped on top"));
        let json = serde_json::to_value(&sent).unwrap();
        assert_eq!(json["went"], "sent");
        assert_eq!(json["held"][1], "FakeDepth=9");
        assert_eq!(json["where"]["verdict"], "unknown");
        assert_eq!(json["where"]["why"], "where: no game");
    }
}

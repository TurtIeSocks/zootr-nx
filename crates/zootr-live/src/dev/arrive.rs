//! A warp in one call: to a map spot `MAP/SPOT` by teleport, as the place's
//! age, or beside a target of Link's map. Values held through the load,
//! then where Link landed and the verdict on it.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use anyhow::Result;
use serde::Serialize;

use super::land::LAND;
use super::stand::{self, Spot, Warped};
use super::{Dev, Place, SWAP_WAIT, hold};
use crate::live::Memory;
use crate::nav::here::{self, unread};
use crate::target::Target;
use zootr_derive::nav::bounds::{Reader, Verdict, Where};
use zootr_game::world::Era;

/// How long a warp may take: an age swap, the teleport's landing, then
/// Link's fall or float before where he landed is read.
pub const BUDGET: Duration = SWAP_WAIT.saturating_add(LAND).saturating_add(here::SETTLE);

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

/// What a warp asks beside where it goes.
#[derive(Clone, Copy, Default)]
pub struct Warp<'a> {
    /// An actor of a map spot's map to warp beside once landed.
    pub near: Option<&'a str>,
    /// Where beside it, or beside a target of Link's map.
    pub side: Spot,
    pub age: Option<Era>,
    /// Entries ([`hold::preset`]) written before and all through the load.
    pub hold: &'a [String],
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
            // A warp in Link's map loads nothing.
            let through = self.went.map_or("", |_| " through the load");
            write!(f, "\nheld{through}: {}", self.held.join(", "))?;
        }
        write!(f, "\n{}", self.landed)
    }
}

/// Why a warp is refused before anything is sent.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    /// A target of Link's map, asked beside a thing: that takes a map spot.
    Near { target: String },
    /// A target of Link's map, asked as the age he isn't.
    #[serde(rename = "other age")]
    OtherAge {
        target: String,
        age: Era,
        asked: Era,
    },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Near { target } => write!(
                f,
                "{target} is a target of Link's map: beside one goes with a MAP/SPOT"
            ),
            Self::OtherAge { target, age, asked } => write!(
                f,
                "Link is {age} and {target} is in his map: a warp as {asked} takes a MAP/SPOT"
            ),
        }
    }
}

impl std::error::Error for Refused {}

/// Why a warp to `to` asked `near` and as `age` is refused, with Link a
/// `child` or not (read only when an age is asked), before anything is
/// sent.
fn refused(to: &To, near: Option<&str>, age: Option<Era>, child: Option<bool>) -> Option<Refused> {
    let To::Target(target) = to else {
        return None;
    };
    let target = target.to_string();
    if near.is_some() {
        return Some(Refused::Near { target });
    }
    let was = Era::from(child?);
    let asked = age.filter(|a| *a != was)?;
    Some(Refused::OtherAge {
        target,
        age: was,
        asked,
    })
}

/// Warp Link to `to`, as `warp`'s age when given: a map spot teleports
/// (the age switching first when the place is the other age's), then beside
/// `near` of its map at `side`; a target of Link's map warps beside it at
/// `side`. Where he landed is read through `reader`.
pub fn arrive<M: Memory>(dev: &Dev<M>, reader: &Reader, to: &To, warp: &Warp) -> Result<Arrived> {
    let Warp {
        near,
        side,
        age,
        hold,
    } = *warp;
    let (romfs, game) = (reader.romfs(), reader.game());
    let (went, beside) = match to {
        To::Place(place) => {
            let place = place.to_string();
            let teleported = dev.teleport_holding(romfs, game, &place, warp, true)?;
            (Some(teleported.went), teleported.beside)
        }
        To::Target(target) => {
            let child = age.map(|_| dev.child()).transpose()?;
            if let Some(refused) = refused(to, near, age, child) {
                return Err(refused.into());
            }
            let resolved = stand::resolve(dev, romfs, game, target, side)?;
            hold::check(dev, hold)?;
            hold::hold(dev, hold)?;
            (None, Some(resolved.land(dev)?))
        }
    };
    let landed = match here::judged(dev, reader) {
        Ok(at) => Landing::Read(at),
        Err(e) => Landing::Unread(unread(&e)),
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
    use std::path::Path;

    use super::super::tests::{Hook, fake_main, hooked_game};
    use super::*;
    use crate::live::tests::{Fake, entry, game as tables, hash, ints};
    use zootr_game::game::Release;

    /// A hooked dev over a fake game of two Ints, and an entry holding the
    /// first at 42.
    fn game() -> (Dev<Hook>, String) {
        let dev = hooked_game(ints([5, 7]), 0x1000);
        (dev, format!("#{:08x}=42", hash(2, 0)))
    }

    fn first(dev: &Dev<Hook>) -> u32 {
        let bytes = crate::live::value(dev.game(), dev.global(), hash(2, 0)).unwrap();
        u32::from_le_bytes(bytes[..4].try_into().unwrap())
    }

    /// What the hook was asked: the mailbox fields written.
    fn asked(dev: &Dev<Hook>) -> usize {
        dev.game().2.borrow().len()
    }

    fn reader() -> Option<Reader> {
        let romfs = zootr_game::game::dev_dump()?;
        Some(Reader::new(romfs, Path::new(zootr_game::game::DEV_DUMP)).unwrap())
    }

    /// A warp that only holds `hold`.
    fn holding(hold: &[String]) -> Warp<'_> {
        Warp {
            hold,
            ..Default::default()
        }
    }

    #[test]
    fn a_point_warps_with_its_values_held() {
        let Some(reader) = reader() else { return };
        let (dev, held) = game();
        let to: To = "0,0,0".parse().unwrap();
        let hold = [held];
        let arrived = arrive(&dev, &reader, &to, &holding(&hold)).unwrap();
        assert_eq!(first(&dev), 42);
        assert_eq!(arrived.went, None);
        let beside = arrived.beside.as_ref().unwrap();
        assert_eq!((beside.done, beside.target.as_str()), ("warped", "0,0,0"));
        assert_eq!(arrived.held, hold);
        // The fake game has no map for the verdict to read.
        assert!(matches!(arrived.landed, Landing::Unread(_)));
    }

    /// A name is resolved before anything is written: here it can't be,
    /// as the fake game has no map to look it up in.
    #[test]
    fn a_target_that_does_not_resolve_writes_nothing() {
        let Some(reader) = reader() else { return };
        let (dev, held) = game();
        let to: To = "Obj_FakeChest".parse().unwrap();
        assert!(arrive(&dev, &reader, &to, &holding(&[held])).is_err());
        assert_eq!((first(&dev), asked(&dev)), (5, 0));
    }

    /// Everything a refusal turns on is decided before a value is written:
    /// here where the placed actor stands live, which the fake game, in a
    /// map that places it, has an actor table too big to say.
    #[test]
    fn a_target_refused_once_it_resolves_writes_nothing() {
        let Some(reader) = reader() else { return };
        let romfs = reader.romfs();
        let places = super::super::places(romfs).unwrap();
        let (map, placed) = (places.into_iter())
            .find_map(|p| {
                let map = zootr_game::known::MapName::of(&p.map);
                let placed = zootr_game::placed::placements_in(romfs, &map).ok()?;
                Some((map, placed.into_iter().find_map(|p| p.hash)?))
            })
            .unwrap();
        let ints = [5u32, 7].map(|v| entry(2, &[(0x1c, &v.to_le_bytes())]));
        let named = entry(16, &[(0x74, map.as_bytes())]);
        let fake = tables(&[(2, ints.into()), (16, vec![named])], &[]);
        let current = zootr_game::saved::MAP.id();
        fake.write(0x28000, &current.to_le_bytes()).unwrap();
        let main = fake_main(Release::V111);
        let bss = &main.build.bss;
        let mut blocks = fake.blocks();
        blocks.push((main.at(bss.actors_table.at()), vec![0; 8]));
        blocks.push((main.at(bss.actors_capacity), u64::MAX.to_le_bytes().into()));
        let dev = hooked_game(Fake::new(blocks), 0x1000);
        assert_eq!(dev.map().unwrap(), map);
        let held = format!("#{:08x}=42", hash(2, 0));
        let to: To = placed.to_string().parse().unwrap();
        let err = arrive(&dev, &reader, &to, &holding(&[held])).err().unwrap();
        assert_eq!(err.to_string(), "actor table size", "{err:#}");
        assert_eq!((first(&dev), asked(&dev)), (5, 0));
    }

    #[test]
    fn a_held_name_the_game_lacks_is_refused_before_anything_is_sent() {
        let Some(reader) = reader() else { return };
        let place = super::super::places(reader.romfs()).unwrap();
        let place = To::Place(place.into_iter().next().unwrap());
        for to in [place, "0,0,0".parse().unwrap()] {
            let (dev, held) = game();
            let hold = [held, "Zzz_FakeFlag".to_string()];
            let err = arrive(&dev, &reader, &to, &holding(&hold)).err().unwrap();
            assert!(
                err.to_string()
                    .contains("Zzz_FakeFlag: the game holds no value"),
                "{err}"
            );
            assert!(!err.to_string().contains("0x"), "{err}");
            assert_eq!((first(&dev), asked(&dev)), (5, 0), "{to}");
        }
    }

    #[test]
    fn a_spot_no_exit_arrives_at_writes_nothing() {
        let Some(reader) = reader() else { return };
        let (dev, held) = game();
        let nowhere = To::Place(Place::parse("FakeNowhere/FakeGate").unwrap());
        let hold = [held];
        let sent = arrive(&dev, &reader, &nowhere, &holding(&hold));
        assert!(sent.is_err());
        assert_eq!((first(&dev), asked(&dev)), (5, 0));
    }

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
        assert_eq!(refused(&target, None, None, None), None);
        assert_eq!(refused(&target, None, Some(Era::Child), Some(true)), None);
        let other = refused(&target, None, Some(Era::Adult), Some(true)).unwrap();
        assert_eq!(
            other.to_string(),
            "Link is child and 123 is in his map: a warp as adult takes a MAP/SPOT"
        );
        let json = serde_json::to_value(&other).unwrap();
        assert_eq!(json["refused"], "other age");
        assert_eq!(
            (&json["age"], &json["asked"]),
            (&"child".into(), &"adult".into())
        );
        assert!(refused(&target, Some("Obj_FakeChest"), None, None).is_some());
        let place: To = "FakeTemple/FakeGate".parse().unwrap();
        assert_eq!(
            refused(&place, Some("123"), Some(Era::Adult), Some(true)),
            None
        );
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
                ice: None,
            }),
            yaw: None,
            thrown: None,
            fell: None,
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

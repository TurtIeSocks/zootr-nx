//! What a slay is asked to beat, and what it says it did.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use anyhow::Result;
use ounce_formats::paths;
use ounce_romfs::Romfs;
use serde::Serialize;

use zootr_game::actors::ENEMY;
use zootr_game::checks::xyz;
use zootr_game::per_dump::PerDump;

/// How many of the names nearest a bad one a refusal offers.
const CLOSEST: usize = 5;

/// Why a `slay` beat nothing, before anything was written.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    /// `name` names no enemy of the game. `closest` are the enemies
    /// nearest it.
    Unnamed { name: String, closest: Vec<String> },
    /// No enemy `quarry` names has a Life within `within` m of Link, in
    /// his room when `room`.
    Unreached {
        quarry: String,
        within: f32,
        room: bool,
    },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Unnamed { name, closest } if closest.is_empty() => {
                write!(f, "{name} names no enemy")
            }
            Self::Unnamed { name, closest } => {
                write!(f, "{name} names no enemy. Closest: {}", closest.join(", "))
            }
            Self::Unreached {
                quarry,
                within,
                room,
            } => {
                let place = if *room { " in Link's room" } else { "" };
                write!(
                    f,
                    "no {quarry} with a Life within {within} m of Link{place}"
                )
            }
        }
    }
}

impl std::error::Error for Refused {}

/// Every enemy the game has, by its actor's name, once per dump.
pub fn enemies(romfs: &Romfs) -> Result<Vec<String>> {
    static ENEMIES: PerDump<Arc<Vec<String>>> = PerDump::new();
    let all = ENEMIES.get(romfs, || {
        let packs = romfs.files("Pack/Actor")?;
        let names = (packs.iter())
            .map(|p| paths::stem(p))
            .filter(|n| n.starts_with(ENEMY))
            .map(str::to_owned);
        Ok(Arc::new(
            names.collect::<BTreeSet<_>>().into_iter().collect(),
        ))
    })?;
    Ok(all.to_vec())
}

/// `name`, when it names one of `enemies`; refused with the nearest
/// otherwise.
pub fn hunted(name: &str, enemies: &[String]) -> Result<(), Refused> {
    if enemies.iter().any(|e| e == name) {
        return Ok(());
    }
    let closest = crate::find::ranked(name, enemies.iter().map(String::as_str));
    Err(Refused::Unnamed {
        name: name.into(),
        closest: closest
            .into_iter()
            .take(CLOSEST)
            .map(str::to_owned)
            .collect(),
    })
}

/// What to beat: the live actor of a placement, or every actor of a name.
#[derive(Debug, PartialEq)]
pub enum Quarry {
    Placement(u64),
    Name(String),
    /// The actor of a name nearest a point: one seen there just now.
    At(String, [f32; 3]),
}

impl Quarry {
    pub fn parse(s: &str) -> Self {
        s.parse()
            .map_or_else(|_| Self::Name(s.into()), Self::Placement)
    }
}

impl fmt::Display for Quarry {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Placement(h) => write!(f, "placement {h}"),
            Self::Name(n) => f.write_str(n),
            Self::At(n, at) => write!(f, "{n} at {}", xyz(*at)),
        }
    }
}

/// An enemy near Link, with the Life it has left.
#[derive(Debug, Serialize)]
pub struct Foe {
    pub name: String,
    pub distance: f32,
    /// Where it is now.
    pub at: [f32; 3],
    pub left: i32,
    pub most: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    /// Its own death ran: it left the actor table, or its defeat event
    /// started.
    Died,
    /// Its Life stayed at 0 and it never died, so it's back at full.
    NeverWoke,
    /// A boss: its death event, named in its pack, was played.
    Felled,
    /// A boss whose death event the game wouldn't start, so it's back at
    /// full.
    Unstarted,
    /// The call's budget ran out first: left alive, its Life put back.
    OutOfTime,
}

impl Fate {
    /// Whether the enemy is down, by its own death or its death event.
    pub fn beaten(self) -> bool {
        matches!(self, Self::Died | Self::Felled)
    }
}

#[derive(Debug, Serialize)]
pub struct Slain {
    pub name: String,
    pub distance: f32,
    /// Where it was last seen: its drop falls from there.
    pub at: [f32; 3],
    pub fate: Fate,
}

/// A list that prints one line an entry.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Lines<T>(pub Vec<T>);

impl<T: fmt::Display> fmt::Display for Lines<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let lines: Vec<String> = self.0.iter().map(T::to_string).collect();
        f.write_str(&lines.join("\n"))
    }
}

impl fmt::Display for Foe {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Foe {
            name,
            distance,
            at,
            left,
            most,
        } = self;
        let at = xyz(*at);
        write!(f, "{name} {distance:.1} m at {at}, life {left}/{most}")
    }
}

impl fmt::Display for Slain {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let fate = match self.fate {
            Fate::Died => "died",
            Fate::NeverWoke => "never woke, life put back",
            Fate::Felled => "its death event played",
            Fate::Unstarted => "its death event didn't start, life put back",
            Fate::OutOfTime => "still alive, out of time, life put back",
        };
        write!(f, "{} {:.1} m: {fate}", self.name, self.distance)
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Placement;

    use super::*;

    #[test]
    fn lines_end_without_a_blank_one() {
        let slain = |fate| Slain {
            name: "Enemy_FakeBat".into(),
            distance: 2.0,
            at: [0.0; 3],
            fate,
        };
        let all = [Fate::Died, Fate::NeverWoke, Fate::Unstarted].map(slain);
        let want = "Enemy_FakeBat 2.0 m: died\nEnemy_FakeBat 2.0 m: never woke, life put back\n\
                    Enemy_FakeBat 2.0 m: its death event didn't start, life put back";
        assert_eq!(Lines(all.into()).to_string(), want);
    }

    #[test]
    fn a_target_is_a_hash_or_a_name() {
        assert_eq!(
            Quarry::parse("9866222048459639395"),
            Quarry::Placement(Placement::GFCell1Carpenter.hash())
        );
        assert_eq!(
            Quarry::parse("Enemy_FakeBat"),
            Quarry::Name("Enemy_FakeBat".into())
        );
    }
}

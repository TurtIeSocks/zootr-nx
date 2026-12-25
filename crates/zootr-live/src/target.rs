//! What a verb acts on, as a player names it: a placement hash, a point
//! `x,y,z`, a name the map places, or the name of a drop lying loose.

use std::fmt;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::Serialize;

use crate::dev::Dev;
use crate::dev::evidence::{self, Which};
use crate::live::Memory;
use crate::live::actors::{Actor, Hidden};
use crate::nav::here;
use zootr_derive::nav::{Level, kinds};
use zootr_game::checks::xyz;
use zootr_game::known::MapName;
use zootr_game::nearest::MOST;
use zootr_game::placed;
use zootr_game::placed::{Placement, Pose};
use zootr_game::warp;

/// A target as written: kept as text, so a report says it back the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    text: String,
    read: Read,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Read {
    Hash(u64),
    Point([f32; 3]),
    Name,
}

impl FromStr for Target {
    type Err = anyhow::Error;

    /// A point `x,y,z` first, then a hash, else a name.
    fn from_str(text: &str) -> Result<Self> {
        let read = match (warp::point(text), text.parse()) {
            (Some(at), _) => Read::Point(at),
            (None, Ok(hash)) => Read::Hash(hash),
            (None, Err(_)) if !text.trim().is_empty() => Read::Name,
            _ => bail!("no target: give a placement hash, a point x,y,z or a name"),
        };
        Ok(Self {
            text: text.into(),
            read,
        })
    }
}

impl From<u64> for Target {
    fn from(hash: u64) -> Self {
        Self {
            text: hash.to_string(),
            read: Read::Hash(hash),
        }
    }
}

impl From<[f32; 3]> for Target {
    fn from(at: [f32; 3]) -> Self {
        let [x, y, z] = at;
        Self {
            text: format!("{x},{y},{z}"),
            read: Read::Point(at),
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// A target once its name is looked up: a placement's hash, a point, or a
/// drop no placement made (what a pot dropped), as it lay when looked up.
#[derive(Clone, Debug)]
pub enum Picked {
    Hash(u64),
    Point([f32; 3]),
    Loose(Actor),
}

impl Picked {
    /// Where it is: the point, where its placement stands in the map Link
    /// is in, or where the drop lies.
    pub fn spot<M: Memory>(&self, dev: &Dev<M>, romfs: &Romfs) -> Result<[f32; 3]> {
        match self {
            Self::Point(at) => Ok(*at),
            Self::Hash(hash) => Ok(here::level(dev, romfs)?.placement(*hash)?.pose.at),
            Self::Loose(drop) => Ok(drop.pos),
        }
    }

    /// Where it stands now: its live actor when loaded, else its [`spot`]
    /// `placed`. Morpha's nucleus moves, and every aim at her placement shot
    /// at the same empty point (2026-12-07); a pushed box was faced where
    /// it used to be, 5.3 m off (2026-12-22).
    ///
    /// [`spot`]: Self::spot
    pub fn now<M: Memory>(&self, dev: &Dev<M>, placed: [f32; 3]) -> Result<[f32; 3]> {
        let actor = (self.which().map(|w| w.live(dev))).transpose()?.flatten();
        Ok(actor.map_or(placed, |a| a.pos))
    }

    /// This as a target again: a drop as the point where it lies.
    pub fn target(&self) -> Target {
        match self {
            Self::Hash(hash) => Target::from(*hash),
            Self::Point(at) => Target::from(*at),
            Self::Loose(drop) => Target::from(drop.pos),
        }
    }

    /// Its placement in `level`, Link's. A drop's stands where it lies,
    /// for a walk to it.
    pub fn placement(&self, level: &Level) -> Result<Placement> {
        match self {
            Self::Point(at) => Err(Target::from(*at).refused_point().into()),
            Self::Hash(hash) => level.placement(*hash).cloned(),
            Self::Loose(drop) => Ok(Placement {
                name: drop.name.clone(),
                hash: None,
                label: None,
                pose: Pose {
                    at: drop.pos,
                    rotate: [0.0; 3],
                    scale: [1.0; 3],
                },
                presence: None,
            }),
        }
    }

    /// The live actor to look for, `None` for a point.
    pub fn which(&self) -> Option<Which> {
        match self {
            Self::Point(_) => None,
            Self::Hash(hash) => Some(Which::Placed(*hash)),
            Self::Loose(drop) => Some(drop.into()),
        }
    }
}

/// The pickup named `name` that no placement made, of the `live` actors,
/// nearest `link`. One the game hides isn't there to take.
fn loose(name: &str, live: Vec<Actor>, link: [f32; 3]) -> Option<Actor> {
    (live.into_iter())
        .filter(|a| a.name == name && a.hash.is_none() && a.hidden == Hidden::Shown)
        .filter(|a| kinds::is_pickup(&a.name))
        .min_by(|a, b| dist(link, a.pos).total_cmp(&dist(link, b.pos)))
}

/// How far from `link` the nearest placement a name `found` stands.
fn nearest(found: &Result<Placement, Refused>, link: [f32; 3]) -> f32 {
    match found {
        Ok(p) => dist(link, p.pose.at),
        Err(Refused::Several { matches, .. }) => matches[0].distance.unwrap_or(f32::INFINITY),
        Err(_) => f32::INFINITY,
    }
}

/// Why a target names no one placement.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    /// A point, where the verb needs a placement.
    Point { target: String },
    /// Nothing `map` places has this hash or name. `nearest` are the
    /// names (and labels) the map places closest to it: one with the
    /// name in it, or a few edits off.
    Unplaced {
        target: String,
        map: String,
        nearest: Vec<String>,
    },
    /// A drop no placement made, where the verb needs a placement.
    Loose { target: String },
    /// A name `map` places more than once, nearest Link first.
    Several {
        target: String,
        map: String,
        matches: Vec<Match>,
    },
}

/// One placement a name matched.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Match {
    pub hash: Option<u64>,
    /// The name it carries apart from its actor's.
    pub label: Option<String>,
    pub at: [f32; 3],
    /// From Link, in m, when he is in that map.
    pub distance: Option<f32>,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Point { target } => write!(
                f,
                "{target} is a point: this takes a placement, by its hash or its name"
            ),
            Self::Loose { target } => write!(
                f,
                "{target} is a loose drop: this takes a placement, by its hash or its name"
            ),
            Self::Unplaced {
                target,
                map,
                nearest,
            } => {
                write!(f, "{target} isn't placed in {map}. ")?;
                if target.parse::<u64>().is_ok() {
                    return f.write_str("`zootr probe actors` lists placed actors");
                }
                if !nearest.is_empty() {
                    write!(f, "Closest it places: {}. ", nearest.join(", "))?;
                }
                write!(
                    f,
                    "`zootr dev find thing {target}` finds a name by part of it, `zootr probe \
                     actors` lists placed actors"
                )
            }
            Self::Several {
                target,
                map,
                matches,
            } => {
                let n = matches.len();
                write!(f, "{target} names {n} placements in {map}: give one's hash")?;
                matches.iter().try_for_each(|m| write!(f, "\n  {m}"))
            }
        }
    }
}

impl fmt::Display for Match {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.hash {
            Some(hash) => write!(f, "{hash}")?,
            None => f.write_str("no hash")?,
        }
        if let Some(label) = &self.label {
            write!(f, " {label}")?;
        }
        write!(f, " at {}", xyz(self.at))?;
        match self.distance {
            Some(d) => write!(f, ", {d:.1} m away"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for Refused {}

impl Target {
    /// The point, when it's one.
    pub fn point(&self) -> Option<[f32; 3]> {
        match self.read {
            Read::Point(at) => Some(at),
            _ => None,
        }
    }

    /// The hash, when it's written as one.
    pub fn written_hash(&self) -> Option<u64> {
        match self.read {
            Read::Hash(hash) => Some(hash),
            _ => None,
        }
    }

    /// The one placement of `placed` (`map`'s) this names, by hash, or by
    /// actor name or label. `link` ranks a name's several placements.
    pub fn placement(
        &self,
        map: &MapName,
        placed: Vec<Placement>,
        link: Option<[f32; 3]>,
    ) -> Result<Placement, Refused> {
        let target = self.text.clone();
        let map = map.to_string();
        let named = |p: &Placement| p.name == self.text || p.label.as_ref() == Some(&self.text);
        let mut found: Vec<Placement> = match self.read {
            Read::Point(_) => return Err(self.refused_point()),
            Read::Hash(hash) => (placed.into_iter().filter(|p| p.hash == Some(hash))).collect(),
            Read::Name => {
                let (found, rest): (Vec<_>, Vec<_>) = placed.into_iter().partition(named);
                if found.is_empty() {
                    let names = rest.iter().flat_map(|p| [Some(&p.name), p.label.as_ref()]);
                    let names: Vec<&str> = names.flatten().map(String::as_str).collect();
                    let nearest = crate::find::ranked(&target, names).into_iter();
                    let nearest = nearest.take(MOST).map(str::to_owned).collect();
                    return Err(Refused::Unplaced {
                        target,
                        map,
                        nearest,
                    });
                }
                found
            }
        };
        match found.len() {
            0 => Err(Refused::Unplaced {
                target,
                map,
                nearest: vec![],
            }),
            1 => Ok(found.remove(0)),
            _ => {
                let away = |p: &Placement| link.map(|l| dist(l, p.pose.at));
                found.sort_by(|a, b| {
                    let (a, b) = (away(a).unwrap_or(0.0), away(b).unwrap_or(0.0));
                    a.total_cmp(&b)
                });
                let matches = (found.iter())
                    .map(|p| Match {
                        hash: p.hash,
                        label: p.label.clone(),
                        at: p.pose.at,
                        distance: away(p),
                    })
                    .collect();
                Err(Refused::Several {
                    target,
                    map,
                    matches,
                })
            }
        }
    }

    /// Where Link stands, when it's a name and he is needed to rank its
    /// placements.
    pub(crate) fn link<M: Memory>(&self, dev: &Dev<M>) -> Result<Option<[f32; 3]>> {
        match self.read {
            Read::Name => dev.link().map(Some),
            _ => Ok(None),
        }
    }

    /// This in the map Link is in: a name looked up to its placement's
    /// hash, or to a drop lying loose under that name when it's the nearest
    /// to Link. A hash is taken as it is, for the verb to check.
    pub fn picked<M: Memory>(&self, dev: &Dev<M>, romfs: &Romfs) -> Result<Picked> {
        Ok(match self.read {
            Read::Hash(hash) => Picked::Hash(hash),
            Read::Point(at) => Picked::Point(at),
            Read::Name => {
                let map = dev.map()?;
                let link = dev.link()?;
                let found = self.placement(
                    &map,
                    placed::Map::open(romfs, &map)?.placements(),
                    Some(link),
                );
                if kinds::is_pickup(&self.text)
                    && let Some(drop) = loose(&self.text, evidence::scene(dev)?, link)
                    && dist(link, drop.pos) < nearest(&found, link)
                {
                    return Ok(Picked::Loose(drop));
                }
                let hash = (found?.hash).with_context(|| format!("{self} has no hash in {map}"))?;
                Picked::Hash(hash)
            }
        })
    }

    /// [`Target::picked`], refusing a point or a loose drop: for a verb
    /// that acts on a placement.
    pub fn hash<M: Memory>(&self, dev: &Dev<M>, romfs: &Romfs) -> Result<u64> {
        match self.picked(dev, romfs)? {
            Picked::Hash(hash) => Ok(hash),
            Picked::Point(_) => Err(self.refused_point().into()),
            Picked::Loose(_) => {
                let target = self.text.clone();
                Err(Refused::Loose { target }.into())
            }
        }
    }

    /// The live actor to look for, refusing a point: for a verb that takes
    /// a pickup, placed or loose.
    pub fn which<M: Memory>(&self, dev: &Dev<M>, romfs: &Romfs) -> Result<Which> {
        let which = self.picked(dev, romfs)?.which();
        which.ok_or_else(|| self.refused_point().into())
    }

    /// Where it is ([`Picked::spot`]).
    pub fn spot<M: Memory>(&self, dev: &Dev<M>, romfs: &Romfs) -> Result<[f32; 3]> {
        self.picked(dev, romfs)?.spot(dev, romfs)
    }

    pub fn refused_point(&self) -> Refused {
        Refused::Point {
            target: self.text.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_derive::nav::fixture::placed;

    const MAP: &str = "FakeHill_Child";
    const POT: &str = "Obj_FakePot";
    const SIGN: &str = "Obj_FakeSign";

    fn map() -> Vec<Placement> {
        let mut sign = placed(SIGN, Some(7), [0.0, 0.0, 9.0]);
        sign.label = Some("FakeHill_000".into());
        vec![
            placed(POT, Some(1), [10.0, 0.0, 0.0]),
            placed(POT, Some(2), [2.0, 0.0, 0.0]),
            placed(POT, Some(3), [5.0, 0.0, 0.0]),
            sign,
        ]
    }

    fn target(text: &str) -> Target {
        text.parse().unwrap()
    }

    #[test]
    fn a_target_reads_as_a_point_a_hash_or_a_name() {
        assert_eq!(target("1, -2.5,3").point(), Some([1.0, -2.5, 3.0]));
        assert_eq!(target("42").written_hash(), Some(42));
        assert_eq!(target("42").point(), None);
        let name = target(POT);
        assert_eq!((name.point(), name.written_hash()), (None, None));
        assert_eq!(target("1,2").point(), None, "two numbers are a name");
        assert!("".parse::<Target>().is_err());
        assert!("  ".parse::<Target>().is_err());
        assert_eq!(
            target(" 1,2,3").to_string(),
            " 1,2,3",
            "said back as written"
        );
        assert_eq!(Target::from(9), target("9"));
        assert_eq!(Target::from([1.5, -2.0, 0.1]), target("1.5,-2,0.1"));
        let long = target("123456789012345678901234567890");
        assert_eq!(long.written_hash(), None, "too long for a hash: a name");
        assert_eq!(target("nan,1,2").point(), None, "not a number: a name");
    }

    #[test]
    fn a_hash_or_a_name_placed_once_is_its_placement() {
        let sign = target(SIGN)
            .placement(&MapName::of(MAP), map(), None)
            .unwrap();
        assert_eq!(sign.hash, Some(7));
        let label = target("FakeHill_000")
            .placement(&MapName::of(MAP), map(), None)
            .unwrap();
        assert_eq!(label.hash, Some(7), "a label names it too");
        let pot = target("3")
            .placement(&MapName::of(MAP), map(), None)
            .unwrap();
        assert_eq!((pot.name.as_str(), pot.hash), (POT, Some(3)));
    }

    #[test]
    fn a_name_placed_twice_is_refused_with_each_nearest_first() {
        let err = target(POT)
            .placement(&MapName::of(MAP), map(), Some([0.0; 3]))
            .unwrap_err();
        let Refused::Several { matches, .. } = &err else {
            panic!("{err}");
        };
        let hashes: Vec<_> = matches.iter().map(|m| m.hash).collect();
        assert_eq!(hashes, [Some(2), Some(3), Some(1)]);
        assert_eq!(matches[0].distance, Some(2.0));
        assert_eq!(matches[0].at, [2.0, 0.0, 0.0]);
        let said = err.to_string();
        assert!(
            said.contains(&format!("{POT} names 3 placements in {MAP}")),
            "{said}"
        );
        let (two, one) = (said.find("\n  2 ").unwrap(), said.find("\n  1 ").unwrap());
        assert!(two < one, "nearest first: {said}");
        // Away from the map, they stay in its order, with no distance.
        let Err(Refused::Several { matches, .. }) =
            target(POT).placement(&MapName::of(MAP), map(), None)
        else {
            panic!("not refused");
        };
        assert_eq!(matches[0].hash, Some(1));
        assert_eq!(matches[0].distance, None);
    }

    #[test]
    fn a_name_the_map_doesnt_place_is_offered_the_nearest() {
        let err = target("Obj_FakePo")
            .placement(&MapName::of(MAP), map(), None)
            .unwrap_err();
        let Refused::Unplaced { nearest, .. } = &err else {
            panic!("{err}");
        };
        assert_eq!(nearest, &[POT]);
        assert_eq!(
            err.to_string(),
            format!(
                "Obj_FakePo isn't placed in {MAP}. Closest it places: {POT}. `zootr dev find \
                 thing Obj_FakePo` finds a name by part of it, `zootr probe actors` lists placed \
                 actors"
            )
        );
        // A name the map places only with more after it is still close.
        let err = target("Obj_Fake")
            .placement(&MapName::of(MAP), map(), None)
            .unwrap_err();
        let Refused::Unplaced { nearest, .. } = &err else {
            panic!("{err}");
        };
        assert_eq!(nearest, &[POT, SIGN]);
        // A name matches case and all, and is offered the one it missed.
        let err = target("obj_fakepot")
            .placement(&MapName::of(MAP), map(), None)
            .unwrap_err();
        let Refused::Unplaced { nearest, .. } = &err else {
            panic!("{err}");
        };
        assert_eq!(nearest, &[POT]);
        let hash = target("99")
            .placement(&MapName::of(MAP), map(), None)
            .unwrap_err();
        assert_eq!(
            hash.to_string(),
            format!("99 isn't placed in {MAP}. `zootr probe actors` lists placed actors"),
            "a hash's refusal reads as before"
        );
    }

    #[test]
    fn a_name_nothing_places_is_the_nearest_drop_lying_loose() {
        const DROP: &str = "Obj_Rando_007";
        let actor = |name: &str, at, hash, x| Actor {
            at,
            name: name.into(),
            pos: [x, 0.0, 0.0],
            hash,
            model: None,
            hidden: Hidden::Shown,
        };
        let live = || {
            vec![
                actor(DROP, 1, None, 9.0),
                actor(DROP, 2, None, 3.0),
                actor(DROP, 3, Some(5), 1.0),
                actor(SIGN, 4, None, 1.0),
                Actor {
                    hidden: Hidden::Game,
                    ..actor(DROP, 6, None, 2.0)
                },
            ]
        };
        let found = loose(DROP, live(), [0.0; 3]).unwrap();
        assert_eq!(found.at, 2, "shown, unplaced and nearest");
        let which = Picked::Loose(found).which().unwrap();
        assert_eq!(which.hash(), None);
        assert!(loose(SIGN, live(), [0.0; 3]).is_none(), "no pickup");
        assert!(loose("Obj_Rando_008", live(), [0.0; 3]).is_none());
    }

    #[test]
    fn the_nearest_a_name_is_placed_at_is_told_apart_from_nowhere() {
        let near = |text: &str| {
            let found = target(text).placement(&MapName::of(MAP), map(), Some([0.0; 3]));
            nearest(&found, [0.0; 3])
        };
        assert_eq!(near(SIGN), 9.0, "placed once");
        assert_eq!(near(POT), 2.0, "the nearest of three");
        assert_eq!(near("Obj_FakeRock"), f32::INFINITY, "any drop is nearer");
    }

    #[test]
    fn a_point_is_refused_where_a_placement_is_needed() {
        let err = target("1,2,3")
            .placement(&MapName::of(MAP), map(), None)
            .unwrap_err();
        assert_eq!(
            err,
            Refused::Point {
                target: "1,2,3".into()
            }
        );
        assert!(err.to_string().contains("a placement"), "{err}");
    }
}

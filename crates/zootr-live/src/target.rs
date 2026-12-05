//! What a verb acts on, as a player names it: a placement hash, a point
//! `x,y,z`, or a name the map places.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use ounce_formats::Romfs;
use serde::Serialize;

use crate::dev::{Dev, distance};
use crate::live::Memory;
use crate::nav::Level;
use crate::nearest::MOST;
use crate::warp::{self, Placement};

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

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// A target once its name is looked up: a placement's hash, or a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picked {
    Hash(u64),
    Point([f32; 3]),
}

impl Picked {
    /// Where it is: the point, or where its placement stands in the map
    /// Link is in.
    pub fn spot<M: Memory>(self, dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<[f32; 3]> {
        match self {
            Self::Point(at) => Ok(at),
            Self::Hash(hash) => Ok(Level::read(dev, romfs, game)?.placement(hash)?.pose.at),
        }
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
        let [x, y, z] = self.at;
        write!(f, " at {x:.1},{y:.1},{z:.1}")?;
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
        map: &str,
        placed: Vec<Placement>,
        link: Option<[f32; 3]>,
    ) -> Result<Placement, Refused> {
        let target = self.text.clone();
        let map = map.to_owned();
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
                let away = |p: &Placement| link.map(|l| distance(l, p.pose.at));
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
    /// hash. A hash is taken as it is, for the verb to check.
    pub fn picked<M: Memory>(&self, dev: &Dev<M>, romfs: &Romfs) -> Result<Picked> {
        Ok(match self.read {
            Read::Hash(hash) => Picked::Hash(hash),
            Read::Point(at) => Picked::Point(at),
            Read::Name => {
                let map = dev.state()?.map;
                let placed = warp::placements_in(romfs, &map)?;
                let found = self.placement(&map, placed, self.link(dev)?)?;
                let hash = (found.hash).with_context(|| format!("{self} has no hash in {map}"))?;
                Picked::Hash(hash)
            }
        })
    }

    /// [`Target::picked`], refusing a point: for a verb that acts on a
    /// placement.
    pub fn hash<M: Memory>(&self, dev: &Dev<M>, romfs: &Romfs) -> Result<u64> {
        match self.picked(dev, romfs)? {
            Picked::Hash(hash) => Ok(hash),
            Picked::Point(_) => Err(self.refused_point().into()),
        }
    }

    /// Where it is: the point, or where its placement stands in the map
    /// Link is in.
    pub fn spot<M: Memory>(&self, dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<[f32; 3]> {
        self.picked(dev, romfs)?.spot(dev, romfs, game)
    }

    fn refused_point(&self) -> Refused {
        Refused::Point {
            target: self.text.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::placed;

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
        let long = target("123456789012345678901234567890");
        assert_eq!(long.written_hash(), None, "too long for a hash: a name");
        assert_eq!(target("nan,1,2").point(), None, "not a number: a name");
    }

    #[test]
    fn a_hash_or_a_name_placed_once_is_its_placement() {
        let sign = target(SIGN).placement(MAP, map(), None).unwrap();
        assert_eq!(sign.hash, Some(7));
        let label = target("FakeHill_000").placement(MAP, map(), None).unwrap();
        assert_eq!(label.hash, Some(7), "a label names it too");
        let pot = target("3").placement(MAP, map(), None).unwrap();
        assert_eq!((pot.name.as_str(), pot.hash), (POT, Some(3)));
    }

    #[test]
    fn a_name_placed_twice_is_refused_with_each_nearest_first() {
        let err = target(POT)
            .placement(MAP, map(), Some([0.0; 3]))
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
        let Err(Refused::Several { matches, .. }) = target(POT).placement(MAP, map(), None) else {
            panic!("not refused");
        };
        assert_eq!(matches[0].hash, Some(1));
        assert_eq!(matches[0].distance, None);
    }

    #[test]
    fn a_name_the_map_doesnt_place_is_offered_the_nearest() {
        let err = target("Obj_FakePo")
            .placement(MAP, map(), None)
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
        let err = target("Obj_Fake").placement(MAP, map(), None).unwrap_err();
        let Refused::Unplaced { nearest, .. } = &err else {
            panic!("{err}");
        };
        assert_eq!(nearest, &[POT, SIGN]);
        // A name matches case and all, and is offered the one it missed.
        let err = target("obj_fakepot")
            .placement(MAP, map(), None)
            .unwrap_err();
        let Refused::Unplaced { nearest, .. } = &err else {
            panic!("{err}");
        };
        assert_eq!(nearest, &[POT]);
        let hash = target("99").placement(MAP, map(), None).unwrap_err();
        assert_eq!(
            hash.to_string(),
            format!("99 isn't placed in {MAP}. `zootr probe actors` lists placed actors"),
            "a hash's refusal reads as before"
        );
    }

    #[test]
    fn a_point_is_refused_where_a_placement_is_needed() {
        let err = target("1,2,3").placement(MAP, map(), None).unwrap_err();
        assert_eq!(
            err,
            Refused::Point {
                target: "1,2,3".into()
            }
        );
        assert!(err.to_string().contains("a placement"), "{err}");
    }
}

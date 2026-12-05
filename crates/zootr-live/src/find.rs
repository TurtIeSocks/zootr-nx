//! `find`: the exact names the other verbs take, from part of one.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

use anyhow::{Result, anyhow, ensure};
use clap::ValueEnum;
use ounce_formats::Romfs;
use serde::{Deserialize, Serialize};

use crate::dev::{Dev, distance};
use crate::live::Memory;
use crate::warp::{self, Placement};
use crate::{gamedata, nearest, progressive, recorder, starting};

/// How many names a find lists.
pub const MOST: usize = 20;

/// Which names a find looks through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// What `give` and a start take.
    Item,
    /// The map spots `teleport` takes, `MAP/SPOT`.
    Place,
    /// What a target names: the placements of Link's map, with their
    /// hashes, else every placed actor's name.
    Thing,
    /// The GameData names `set` and `read` take.
    Flag,
}

impl FromStr for Kind {
    type Err = anyhow::Error;

    fn from_str(word: &str) -> Result<Self> {
        <Self as ValueEnum>::from_str(word, false).map_err(|e| anyhow!(e))
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = self.to_possible_value().expect("no kind is skipped");
        f.write_str(word.get_name())
    }
}

/// One name a find gave.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hit {
    /// As the other verbs take it.
    pub name: String,
    pub kind: Kind,
    /// A placement's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<u64>,
    /// A placement's, from Link, in m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance: Option<f32>,
}

/// What a find gave, best first, and how many more it left out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub text: String,
    pub kind: Kind,
    pub hits: Vec<Hit>,
    pub left: usize,
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self {
            text,
            kind,
            hits,
            left,
        } = self;
        if hits.is_empty() {
            return write!(f, "no {kind} is named like {text}");
        }
        let lines: Vec<String> = hits.iter().map(Hit::to_string).collect();
        f.write_str(&lines.join("\n"))?;
        match left {
            0 => Ok(()),
            n => write!(f, "\nand {n} more"),
        }
    }
}

impl fmt::Display for Hit {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.name)?;
        if let Some(hash) = self.hash {
            write!(f, " {hash}")?;
        }
        match self.distance {
            Some(d) => write!(f, ", {d:.1} m"),
            None => Ok(()),
        }
    }
}

/// Link's map, for a find of things: its placements and where he stands.
pub struct Here {
    pub placed: Vec<Placement>,
    pub link: [f32; 3],
}

impl Here {
    /// The map Link is in.
    pub fn read<M: Memory>(dev: &Dev<M>, romfs: &Romfs) -> Result<Self> {
        Ok(Self {
            placed: warp::placements_in(romfs, &dev.state()?.map)?,
            link: dev.link()?,
        })
    }
}

/// The names of `kind` that `text` names, best first: the exact name,
/// then those holding it (case ignored, shortest first), then near misses.
/// Things are Link's map's with `here`, else every map's names.
pub fn find(romfs: &Romfs, text: &str, kind: Kind, here: Option<&Here>) -> Result<Found> {
    ensure!(!text.trim().is_empty(), "find needs some text");
    let hits = match (kind, here) {
        (Kind::Thing, Some(here)) => things(text, here),
        (Kind::Item, _) => named(text, kind, &gathered(romfs)?.0),
        (Kind::Flag, _) => named(text, kind, &gathered(romfs)?.1),
        (Kind::Place, _) => named(text, kind, places(romfs)?),
        (Kind::Thing, None) => named(text, kind, actors(romfs)?),
    };
    Ok(bounded(text, kind, hits))
}

/// The names of `known` matching `text`, best first, each once.
pub fn ranked<'a>(text: &str, known: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let lower = text.to_lowercase();
    let known: BTreeSet<&str> = known.into_iter().collect();
    let holds = |k: &str| k.to_lowercase().contains(&lower);
    let mut holding: Vec<&str> = (known.iter().copied())
        .filter(|&k| k != text && holds(k))
        .collect();
    holding.sort_by_key(|k| k.len());
    let near = nearest::near(text, known.iter().copied());
    let exact = known.get(text).copied();
    (exact.into_iter())
        .chain(holding)
        .chain(near.into_iter().filter(|&k| !holds(k)))
        .collect()
}

fn named(text: &str, kind: Kind, known: &[String]) -> Vec<Hit> {
    (ranked(text, known.iter().map(String::as_str)).into_iter())
        .map(|name| Hit {
            name: name.into(),
            kind,
            hash: None,
            distance: None,
        })
        .collect()
}

/// The placements of `here` whose actor's name matches `text`: the names
/// best first, and a name's placements nearest Link first.
fn things(text: &str, here: &Here) -> Vec<Hit> {
    let hashed: Vec<&Placement> = here.placed.iter().filter(|p| p.hash.is_some()).collect();
    let names = ranked(text, hashed.iter().map(|p| p.name.as_str()));
    let away = |p: &Placement| distance(here.link, p.pose.at);
    names
        .into_iter()
        .flat_map(|name| {
            let mut of: Vec<&Placement> =
                hashed.iter().copied().filter(|p| p.name == name).collect();
            of.sort_by(|a, b| away(a).total_cmp(&away(b)));
            of.into_iter().map(|p| Hit {
                name: name.into(),
                kind: Kind::Thing,
                hash: p.hash,
                distance: Some(away(p)),
            })
        })
        .collect()
}

fn bounded(text: &str, kind: Kind, mut hits: Vec<Hit>) -> Found {
    let left = hits.len().saturating_sub(MOST);
    hits.truncate(MOST);
    Found {
        text: text.into(),
        kind,
        hits,
        left,
    }
}

/// `lock`'s value, gathered by `gather` the first time.
pub(crate) fn once<T>(
    lock: &'static OnceLock<T>,
    gather: impl FnOnce() -> Result<T>,
) -> Result<&'static T> {
    if let Some(had) = lock.get() {
        return Ok(had);
    }
    let _ = lock.set(gather()?);
    Ok(lock.get().expect("just set"))
}

/// The item names and every GameData name, from the first dump asked.
fn gathered(romfs: &Romfs) -> Result<&'static (Vec<String>, Vec<String>)> {
    static GATHERED: OnceLock<(Vec<String>, Vec<String>)> = OnceLock::new();
    once(&GATHERED, || {
        let gd = recorder::gamedata(romfs)?;
        let given =
            (gd.names()).filter_map(|n| n.strip_prefix(gamedata::IS_GET)?.strip_prefix('.'));
        let started = starting::words();
        let items = (given.map(str::to_owned))
            .chain(started.split(", ").map(str::to_owned))
            .chain(progressive::ids())
            .collect::<BTreeSet<_>>();
        Ok((
            items.into_iter().collect(),
            gd.names().map(str::to_owned).collect(),
        ))
    })
}

fn places(romfs: &Romfs) -> Result<&'static Vec<String>> {
    static PLACES: OnceLock<Vec<String>> = OnceLock::new();
    once(&PLACES, || {
        Ok(crate::dev::places(romfs)?
            .iter()
            .map(ToString::to_string)
            .collect())
    })
}

/// Every placed actor's name, in any map.
fn actors(romfs: &Romfs) -> Result<&'static Vec<String>> {
    static ACTORS: OnceLock<Vec<String>> = OnceLock::new();
    once(&ACTORS, || {
        let all = warp::placed_by_map(romfs, |_| true)?;
        let names = (all.into_values().flatten())
            .map(|p| p.name)
            .filter(|n| !n.is_empty());
        Ok(names.collect::<BTreeSet<_>>().into_iter().collect())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::{flag, item};
    use crate::nav::fixture::placed;

    const POT: &str = "Obj_FakePot";

    fn names(text: &str, known: &[&'static str]) -> Vec<&'static str> {
        ranked(text, known.iter().copied())
    }

    #[test]
    fn the_exact_name_comes_first_then_those_holding_it_then_near_misses() {
        let known = [
            "FakeHookshotTip",
            "FakeHookshot",
            "fakehookshot",
            "FakeHookshop",
            "Sword",
        ];
        assert_eq!(
            names("FakeHookshot", &known),
            [
                "FakeHookshot",
                "fakehookshot",
                "FakeHookshotTip",
                "FakeHookshop"
            ]
        );
        assert_eq!(
            names("hookshot", &known)[..2],
            ["FakeHookshot", "fakehookshot"]
        );
        assert_eq!(names("Swrod", &known), ["Sword"], "a near miss");
        assert!(names("Shield", &known).is_empty());
        assert_eq!(names("Sword", &["Sword", "Sword"]), ["Sword"], "each once");
    }

    #[test]
    fn a_find_keeps_the_first_few_and_counts_the_rest() {
        let known: Vec<String> = (0..25).map(|i| format!("FakeRupee{i:02}")).collect();
        let found = bounded("Rupee", Kind::Item, named("Rupee", Kind::Item, &known));
        assert_eq!((found.hits.len(), found.left), (MOST, 5));
        assert_eq!(found.hits[0].name, "FakeRupee00");
        let said = found.to_string();
        assert!(said.ends_with("and 5 more"), "{said}");
        let none = bounded("Nope", Kind::Flag, vec![]);
        assert_eq!(none.to_string(), "no flag is named like Nope");
    }

    #[test]
    fn things_are_the_maps_placements_nearest_link_first() {
        let here = Here {
            placed: vec![
                placed(POT, Some(1), [9.0, 0.0, 0.0]),
                placed("Obj_FakeSign", Some(5), [1.0, 0.0, 0.0]),
                placed(POT, Some(2), [3.0, 0.0, 0.0]),
                placed(POT, None, [1.0, 0.0, 0.0]),
            ],
            link: [0.0; 3],
        };
        let hits = things("fakepot", &here);
        let hashes: Vec<_> = hits.iter().map(|h| h.hash).collect();
        assert_eq!(
            hashes,
            [Some(2), Some(1)],
            "a placement with no hash can't be a target"
        );
        assert_eq!(hits[0].distance, Some(3.0));
        assert_eq!(hits[0].kind, Kind::Thing);
        let said = bounded("fakepot", Kind::Thing, hits).to_string();
        assert_eq!(said, format!("{POT} 2, 3.0 m\n{POT} 1, 9.0 m"));
    }

    #[test]
    fn a_kind_reads_as_its_word() {
        for kind in [Kind::Item, Kind::Place, Kind::Thing, Kind::Flag] {
            assert_eq!(kind.to_string().parse::<Kind>().unwrap(), kind);
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!("\"{kind}\""));
        }
        assert!("items".parse::<Kind>().is_err());
    }

    #[test]
    fn the_dump_finds_items_places_and_flags_by_part_of_a_name() {
        let Some(romfs) = dev_dump() else { return };
        let found = |text: &str, kind| find(&romfs, text, kind, None).unwrap();
        let hook = found(item::HOOKSHOT.get(), Kind::Item);
        assert_eq!(hook.hits[0].name, item::HOOKSHOT.get(), "{hook}");
        assert!(
            found("hookshot", Kind::Item)
                .hits
                .iter()
                .any(|h| h.name == "hookshot")
        );
        let flags = found(flag::IS_GET_ITEM_HOOKSHOT.get(), Kind::Flag);
        assert_eq!(flags.hits[0].name, flag::IS_GET_ITEM_HOOKSHOT.get());
        let place = found(flag::KOKIRI_FOREST.get(), Kind::Place);
        assert!(place.hits.iter().all(|h| h.name.contains('/')), "{place}");
        assert!(!place.hits.is_empty());
    }
}

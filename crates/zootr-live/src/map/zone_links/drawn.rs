//! The maintainer's drawn parts for a map, which the clean slate's parts
//! are scored against.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Romfs;
use serde::Deserialize;

use crate::known::actor;
use crate::warp::placements_in;
use zootr::tools::words;

/// The maintainer's drawn parts for a map (`spots.drawn.toml`,
/// `links.drawn.toml`, `checks.drawn.toml`): what the parts are scored
/// against.
#[derive(Debug, Default)]
pub struct Drawn {
    /// Each part's spot, by key. Part `a` has none in the file: it's where
    /// Link comes in ([`Drawn::read`] puts the map's entrance there).
    pub spots: BTreeMap<String, [f32; 3]>,
    pub links: Vec<DrawnLink>,
    pub checks: Vec<DrawnCheck>,
}

#[derive(Debug, Deserialize)]
pub struct DrawnLink {
    #[serde(default = "first")]
    pub from: String,
    pub to: String,
    pub needs: String,
    pub via: String,
    #[serde(default)]
    pub guess: bool,
}

#[derive(Debug, Deserialize)]
pub struct DrawnCheck {
    pub hash: u64,
    /// Part `a` when not named, as logic's rooms read a check.
    #[serde(default = "first")]
    pub part: String,
    pub needs: String,
}

fn first() -> String {
    "a".to_owned()
}

impl Drawn {
    /// The drawn files in `dir`, part `a` where Link lands at an arrival
    /// they name no part for.
    pub fn read(romfs: &Romfs, map: &str, dir: &Path) -> Result<Self> {
        #[derive(Deserialize)]
        struct Spots {
            #[serde(default)]
            part: Vec<Spot>,
            #[serde(default)]
            arrival: Vec<Arrival>,
        }
        #[derive(Deserialize)]
        struct Arrival {
            name: String,
            part: Option<String>,
        }
        #[derive(Deserialize)]
        struct Spot {
            key: String,
            at: String,
        }
        #[derive(Deserialize)]
        struct Links {
            #[serde(default)]
            link: Vec<DrawnLink>,
        }
        #[derive(Deserialize)]
        struct Checks {
            #[serde(default)]
            check: Vec<DrawnCheck>,
        }
        let read = |name: &str| {
            let path = dir.join(name);
            std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
        };
        let spots: Spots = toml::from_str(&read("spots.drawn.toml")?)?;
        let links: Links = toml::from_str(&read("links.drawn.toml")?)?;
        let checks: Checks = toml::from_str(&read("checks.drawn.toml")?)?;
        let mut out = Drawn {
            links: links.link,
            checks: checks.check,
            ..Drawn::default()
        };
        for s in spots.part {
            let p: Vec<f32> =
                s.at.split(',')
                    .map(|n| n.trim().parse())
                    .collect::<Result<_, _>>()?;
            out.spots.insert(s.key, [p[0], p[1], p[2]]);
        }
        let placed = placements_in(romfs, map)?;
        let starts: Vec<(String, [f32; 3])> = (placed.into_iter())
            .filter(|p| p.name == actor::START_POS.get())
            .filter_map(|p| Some((words(p.label.as_deref()?), p.pose.at)))
            .collect();
        let main = (spots.arrival.iter())
            .filter(|a| a.part.is_none())
            .find_map(|a| landing(&starts, &a.name));
        if let Some(at) = main {
            out.spots.entry(first()).or_insert(at);
        }
        Ok(out)
    }
}

/// Where the arrival `name` lands Link: the start marker of `starts`
/// (each its label in words) whose label ends `name`, when one alone
/// does. Every way into the trail has an `EntrancePos` marker beside its
/// own, so that label names none of them.
fn landing(starts: &[(String, [f32; 3])], name: &str) -> Option<[f32; 3]> {
    let named: Vec<[f32; 3]> = (starts.iter())
        .filter(|(label, _)| name.ends_with(&format!(" {label}")))
        .map(|&(_, at)| at)
        .collect();
    match named[..] {
        [at] => Some(at),
        _ => None,
    }
}

/// Where each placement in `map` stands, by hash.
pub fn placed_at(romfs: &Romfs, map: &str) -> Result<BTreeMap<u64, [f32; 3]>> {
    Ok((placements_in(romfs, map)?.into_iter())
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect())
}

//! `find`: the exact names the other verbs take, from part of one.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use anyhow::{Result, anyhow, ensure};
use clap::ValueEnum;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use crate::dev::Dev;
use crate::dev::evidence;
use crate::live::Memory;
use crate::recorder;
use zootr_derive::nav::kinds;
use zootr_game::gamedata::{GameData, got_item};
use zootr_game::nearest;
use zootr_game::per_dump::PerDump;
use zootr_game::placed;
use zootr_game::placed::Placement;
use zootr_ids::{progressive, starting};

/// How many names a find lists.
pub const MOST: usize = 20;

/// Which names a find looks through.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
#[schemars(description = "Which names to look through.")]
pub enum Kind {
    /// What `give` and a start take.
    #[schemars(description = "Item names, as a start gives them.")]
    Item,
    /// The map spots `teleport` takes, `MAP/SPOT`.
    #[schemars(description = "Map spots MAP/SPOT, as warp takes them.")]
    Place,
    /// What a target names: the placements of Link's map, with their
    /// hashes, else every placed actor's name.
    #[schemars(
        description = "The placements of Link's map with their hashes and distances, as go, use and warp take them. A placement's hash finds that one placement."
    )]
    Thing,
    /// The GameData names `set` and `read` take.
    #[schemars(description = "GameData names, as read and warp's hold take them.")]
    Flag,
    /// The events `dev play` starts by name: the installed seed's.
    #[schemars(description = "Event names, as play takes them.")]
    Event,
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
    /// A placement's check is marked: a pickup taken, though its actor
    /// may stay.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub taken: bool,
    /// A flag keeps the placement out of the map for now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub absent: bool,
}

/// What a find gave, best first, and how many more it left out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub text: String,
    pub kind: Kind,
    /// For things, where it looked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub searched: Option<Searched>,
    pub hits: Vec<Hit>,
    pub left: usize,
}

impl Found {
    /// The placements' hashes, as listed.
    pub fn hashes(&self) -> Vec<u64> {
        self.hits.iter().filter_map(|h| h.hash).collect()
    }

    /// Mark each hit whose hash is `taken`.
    pub fn mark(&mut self, taken: &BTreeSet<u64>) {
        for hit in &mut self.hits {
            hit.taken = hit.hash.is_some_and(|h| taken.contains(&h));
        }
    }
}

/// Where a find of things looked.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "in", rename_all = "snake_case")]
pub enum Searched {
    /// The placements of Link's map.
    Map { map: String },
    /// Every map's actor names, as no game answered.
    EveryMap,
}

impl fmt::Display for Searched {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Map { map } => write!(f, "in {map}, Link's map"),
            Self::EveryMap => {
                f.write_str("in every map's names, as no game answered (no hashes or distances)")
            }
        }
    }
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self {
            text,
            kind,
            searched,
            hits,
            left,
        } = self;
        if let Some(searched) = searched {
            writeln!(f, "{searched}:")?;
        }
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
        if let Some(d) = self.distance {
            write!(f, ", {d:.1} m")?;
        }
        if self.taken {
            write!(f, ", taken")?;
        }
        match self.absent {
            true => write!(f, ", not there now: a flag keeps it out"),
            false => Ok(()),
        }
    }
}

/// Link's map, for a find of things: its placements, each where it stands
/// now, and where he stands.
#[derive(Default)]
pub struct LinksMap {
    pub placed: Vec<Placement>,
    /// Those a flag keeps out of the map ([`evidence::now`]).
    pub absent: BTreeSet<u64>,
    pub link: [f32; 3],
    pub map: String,
}

impl LinksMap {
    /// The map Link is in.
    pub fn read<M: Memory>(dev: &Dev<M>, romfs: &Romfs) -> Result<Self> {
        let map = dev.state()?.map;
        let (placed, absent) =
            evidence::now(dev, romfs, &map, placed::placements_in(romfs, &map)?)?;
        Ok(Self {
            placed,
            absent,
            link: dev.link()?,
            map,
        })
    }
}

/// The names of `kind` that `text` names, best first: the exact name,
/// then those holding it (case ignored, shortest first), then near misses.
/// Things are Link's map's with `here`, else every map's names.
pub fn find(romfs: &Romfs, text: &str, kind: Kind, here: Option<&LinksMap>) -> Result<Found> {
    asked(text)?;
    let hits = match (kind, here) {
        (Kind::Thing, Some(here)) => things(text, here),
        (Kind::Item, _) => named(text, kind, &gathered(romfs)?.0),
        (Kind::Flag, _) => named(text, kind, &gathered(romfs)?.1),
        (Kind::Place, _) => named(text, kind, places(romfs)?.iter()),
        (Kind::Thing, None) => named(text, kind, actors(romfs)?.iter()),
        (Kind::Event, _) => return events(text, &*crate::dev::event::installed(romfs)?),
    };
    Ok(bounded(text, kind, hits, searched(kind, here)))
}

/// Refuses a find of `text` before anything is read: it needs some.
pub fn asked(text: &str) -> Result<()> {
    ensure!(!text.trim().is_empty(), "find needs some text");
    Ok(())
}

/// Where a find of `kind` looked, for things.
fn searched(kind: Kind, here: Option<&LinksMap>) -> Option<Searched> {
    match (kind, here) {
        (Kind::Thing, Some(here)) => Some(Searched::Map {
            map: here.map.clone(),
        }),
        (Kind::Thing, None) => Some(Searched::EveryMap),
        _ => None,
    }
}

/// The names of `known` matching `text`, best first, each once: the
/// name itself whatever its case (as written first), then the names
/// holding it, shortest first, then near misses.
pub fn ranked<'a>(text: &str, known: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let lower = text.to_lowercase();
    let known: BTreeSet<&str> = known.into_iter().collect();
    let holds = |k: &str| k.to_lowercase().contains(&lower);
    let mut holding: Vec<&str> = (known.iter().copied())
        .filter(|&k| !exactly(k, text) && holds(k))
        .collect();
    holding.sort_by_key(|k| k.len());
    let near = nearest::near(text, known.iter().copied());
    let mut exact: Vec<&str> = (known.iter().copied())
        .filter(|&k| exactly(k, text))
        .collect();
    exact.sort_by_key(|&k| k != text);
    (exact.into_iter())
        .chain(holding)
        .chain(near.into_iter().filter(|&k| !holds(k)))
        .collect()
}

/// Whether `name` is `text`, whatever the case of either.
fn exactly(name: &str, text: &str) -> bool {
    name.to_lowercase() == text.to_lowercase()
}

fn named<'a>(text: &str, kind: Kind, known: impl IntoIterator<Item = &'a String>) -> Vec<Hit> {
    (ranked(text, known.into_iter().map(String::as_str)).into_iter())
        .map(|name| Hit {
            name: name.into(),
            kind,
            hash: None,
            distance: None,
            taken: false,
            absent: false,
        })
        .collect()
}

/// What a player calls a thing `climb` rides, whatever its actor is named.
const CLIMBS: [&str; 4] = ["ladder", "vine", "ivy", "climb"];

/// How a placement named `name` matches `text`, best first: its name,
/// part of it, or a word for what it is. `None` for a near miss at most.
fn how(name: &str, text: &str) -> Option<u8> {
    let lower = text.trim().to_lowercase();
    let climb = || kinds::climbs(name) && CLIMBS.contains(&lower.as_str());
    match name {
        _ if exactly(name, text) => Some(0),
        _ if name.to_lowercase().contains(&lower) => Some(1),
        _ if kinds::word(name) == Some(&lower) || climb() => Some(2),
        _ => None,
    }
}

/// The placements of `here` whose actor's name matches `text`, by how it
/// matches ([`how`], then near misses), and within each nearest Link
/// first. A hash finds its own placement.
fn things(text: &str, here: &LinksMap) -> Vec<Hit> {
    let hashed: Vec<&Placement> = here.placed.iter().filter(|p| p.hash.is_some()).collect();
    let away = |p: &Placement| dist(here.link, p.pose.at);
    let hit = |p: &Placement| Hit {
        name: p.name.clone(),
        kind: Kind::Thing,
        hash: p.hash,
        distance: Some(away(p)),
        taken: false,
        absent: p.hash.is_some_and(|h| here.absent.contains(&h)),
    };
    if let Ok(hash) = text.trim().parse::<u64>() {
        let own = hashed.iter().find(|p| p.hash == Some(hash));
        return own.into_iter().map(|p| hit(p)).collect();
    }
    let names = ranked(text, hashed.iter().map(|p| p.name.as_str()));
    let near = |name: &str| names.contains(&name).then_some(3);
    let mut matched: Vec<(u8, f32, &Placement)> = (hashed.into_iter())
        .filter_map(|p| Some((how(&p.name, text).or_else(|| near(&p.name))?, away(p), p)))
        .collect();
    matched.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    matched.into_iter().map(|(_, _, p)| hit(p)).collect()
}

fn bounded(text: &str, kind: Kind, mut hits: Vec<Hit>, searched: Option<Searched>) -> Found {
    let left = hits.len().saturating_sub(MOST);
    hits.truncate(MOST);
    Found {
        text: text.into(),
        kind,
        searched,
        hits,
        left,
    }
}

/// The item names and every GameData name, once per dump.
fn gathered(romfs: &Romfs) -> Result<Arc<(Vec<String>, Vec<String>)>> {
    static GATHERED: PerDump<Arc<(Vec<String>, Vec<String>)>> = PerDump::new();
    GATHERED.get(romfs, || {
        let gd = recorder::gamedata(romfs)?;
        Ok(Arc::new((
            listed(&gd),
            gd.names().map(str::to_owned).collect(),
        )))
    })
}

/// The item names of `gd` a find of items looks through, sorted: the
/// names `give` takes, the `--start` words and the progressive ids.
pub fn listed(gd: &GameData) -> Vec<String> {
    let given = (gd.names()).filter_map(got_item);
    let items = (given.map(str::to_owned))
        .chain(starting::word_list())
        .chain(progressive::ids())
        .collect::<BTreeSet<_>>();
    items.into_iter().collect()
}

/// The item names a find of items looks through, once per dump: the
/// names `give` takes, the `--start` words and the progressive ids.
pub fn items(romfs: &Romfs) -> Result<Vec<String>> {
    Ok(gathered(romfs)?.0.clone())
}

/// Every `MAP/SPOT`, once per dump.
fn places(romfs: &Romfs) -> Result<Arc<Vec<String>>> {
    static PLACES: PerDump<Arc<Vec<String>>> = PerDump::new();
    PLACES.get(romfs, || {
        let places = crate::dev::places(romfs)?;
        Ok(Arc::new(places.iter().map(ToString::to_string).collect()))
    })
}

/// A find of kind event among `known`, the events `play` takes.
pub fn events(text: &str, known: &BTreeSet<String>) -> Result<Found> {
    asked(text)?;
    let hits = named(text, Kind::Event, known);
    Ok(bounded(text, Kind::Event, hits, None))
}

/// Every placed actor's name, in any map, once per dump.
fn actors(romfs: &Romfs) -> Result<Arc<Vec<String>>> {
    static ACTORS: PerDump<Arc<Vec<String>>> = PerDump::new();
    ACTORS.get(romfs, || {
        let all = placed::placed_by_map(romfs, |_| true)?;
        let names = (all.into_values().flatten())
            .map(|p| p.name)
            .filter(|n| !n.is_empty());
        Ok(Arc::new(
            names.collect::<BTreeSet<_>>().into_iter().collect(),
        ))
    })
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use zootr_derive::nav::fixture::placed;
    use zootr_game::game::dev_dump;
    use zootr_game::known::{flag, item, map};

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
        assert_eq!(
            names("fakehookshot", &known)[..2],
            ["fakehookshot", "FakeHookshot"],
            "the exact name whatever its case, as written first"
        );
        assert_eq!(names("fakehookshottip", &known)[0], "FakeHookshotTip");
        assert_eq!(names("Swrod", &known), ["Sword"], "a near miss");
        assert!(names("Shield", &known).is_empty());
        assert_eq!(names("Sword", &["Sword", "Sword"]), ["Sword"], "each once");
    }

    #[test]
    fn a_find_keeps_the_first_few_and_counts_the_rest() {
        let known: Vec<String> = (0..25).map(|i| format!("FakeRupee{i:02}")).collect();
        let found = bounded(
            "Rupee",
            Kind::Item,
            named("Rupee", Kind::Item, &known),
            None,
        );
        assert_eq!((found.hits.len(), found.left), (MOST, 5));
        assert_eq!(found.hits[0].name, "FakeRupee00");
        let said = found.to_string();
        assert!(said.ends_with("and 5 more"), "{said}");
        let none = bounded("Nope", Kind::Flag, vec![], None);
        assert_eq!(none.to_string(), "no flag is named like Nope");
    }

    #[test]
    fn a_climb_is_found_by_a_players_word_and_one_a_flag_keeps_out_says_so() {
        const WALL: &str = "FldObj_FakeWall_ClimbPlayer";
        const IVY: &str = "Land_FakeIvyClimbable_A_01";
        let here = LinksMap {
            placed: vec![
                placed(IVY, Some(1), [2.0, 0.0, 0.0]),
                placed(WALL, Some(2), [1.0, 0.0, 0.0]),
                placed(POT, Some(3), [1.0, 0.0, 0.0]),
            ],
            absent: BTreeSet::from([1]),
            ..LinksMap::default()
        };
        for word in ["Ladder", "vine"] {
            let hashes: Vec<_> = things(word, &here).iter().map(|h| h.hash).collect();
            assert_eq!(hashes, [Some(2), Some(1)], "{word}");
        }
        let hits = things("1", &here);
        assert!(hits[0].absent && !things("2", &here)[0].absent);
        assert!(hits[0].to_string().contains("not there now"));
    }

    #[test]
    fn things_are_the_maps_placements_nearest_link_first() {
        let here = LinksMap {
            placed: vec![
                placed(POT, Some(1), [9.0, 0.0, 0.0]),
                placed("Obj_FakeSign", Some(5), [1.0, 0.0, 0.0]),
                placed(POT, Some(2), [3.0, 0.0, 0.0]),
                placed(POT, None, [1.0, 0.0, 0.0]),
            ],
            link: [0.0; 3],
            map: "FakeHill_Child".into(),
            ..LinksMap::default()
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
        let found = bounded(
            "fakepot",
            Kind::Thing,
            hits,
            searched(Kind::Thing, Some(&here)),
        );
        assert_eq!(
            found.to_string(),
            format!("in FakeHill_Child, Link's map:\n{POT} 2, 3.0 m\n{POT} 1, 9.0 m")
        );
        let json = serde_json::to_value(&found).unwrap();
        assert_eq!(json["searched"]["map"], "FakeHill_Child");
        let none = bounded("Nope", Kind::Thing, vec![], searched(Kind::Thing, None));
        assert_eq!(
            none.to_string(),
            "in every map's names, as no game answered (no hashes or distances):\nno thing \
             is named like Nope"
        );
        assert_eq!(
            searched(Kind::Item, Some(&here)),
            None,
            "only things are anywhere"
        );
    }

    /// A silver rupee already taken still listed (2026-12-07): a thing
    /// whose check is marked says so.
    #[test]
    fn a_thing_whose_check_is_taken_says_so() {
        let here = LinksMap {
            placed: vec![
                placed(POT, Some(1), [9.0, 0.0, 0.0]),
                placed(POT, Some(2), [3.0, 0.0, 0.0]),
            ],
            link: [0.0; 3],
            map: "FakeHill_Child".into(),
            ..LinksMap::default()
        };
        let mut found = bounded("fakepot", Kind::Thing, things("fakepot", &here), None);
        assert_eq!(found.hashes(), [2, 1]);
        found.mark(&[1].into());
        assert_eq!(
            found.to_string(),
            format!("{POT} 2, 3.0 m\n{POT} 1, 9.0 m, taken")
        );
        let json = serde_json::to_value(&found).unwrap();
        assert_eq!(json["hits"][1]["taken"], true);
        assert!(json["hits"][0].get("taken").is_none());
    }

    #[test]
    fn a_hash_finds_its_own_placement() {
        let here = LinksMap {
            placed: vec![
                placed(
                    POT,
                    Some(Check::KakGSAboveImpasHouse.hash()),
                    [3.0, 4.0, 0.0],
                ),
                placed("Obj_FakeChest", Some(7), [1.0, 0.0, 0.0]),
            ],
            link: [0.0; 3],
            map: "FakeHill_Child".into(),
            ..LinksMap::default()
        };
        let hits = things("3310819903461047792", &here);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].name, POT);
        assert_eq!(hits[0].hash, Some(Check::KakGSAboveImpasHouse.hash()));
        assert_eq!(hits[0].distance, Some(5.0));
        assert!(things("8", &here).is_empty(), "a hash the map lacks");
    }

    #[test]
    fn the_dump_finds_a_placement_of_either_of_its_maps_files_by_hash() {
        let Some(romfs) = dev_dump() else { return };
        let map = zootr_game::known::map::KAKARIKO_VILLAGE_ADULT.get();
        let here = LinksMap {
            placed: placed::placements_in(&romfs, map).unwrap(),
            link: [0.0; 3],
            map: map.into(),
            ..LinksMap::default()
        };
        // A Gold Skulltula of its static file, and a chest of its dynamic.
        for hash in [Check::KakGSAboveImpasHouse, Check::KakWindmillAdultChest].map(|p| p.hash()) {
            let hits = things(&hash.to_string(), &here);
            assert_eq!(hits.len(), 1, "{hash}: {hits:?}");
            assert_eq!(hits[0].hash, Some(hash));
        }
    }

    #[test]
    fn things_matched_alike_are_nearest_first_whatever_their_names() {
        let here = LinksMap {
            placed: vec![
                placed("Obj_FakeChestBig", Some(1), [9.0, 0.0, 0.0]),
                placed("Obj_FakeChest", Some(2), [6.0, 0.0, 0.0]),
                placed("Obj_FakeChestSmall", Some(3), [2.0, 0.0, 0.0]),
                placed("Obj_FakeChest", Some(4), [4.0, 0.0, 0.0]),
            ],
            link: [0.0; 3],
            map: "FakeHill_Child".into(),
            ..LinksMap::default()
        };
        let hashes: Vec<_> = (things("Obj_FakeChest", &here).iter())
            .map(|h| h.hash.unwrap())
            .collect();
        assert_eq!(
            hashes,
            [4, 2, 3, 1],
            "the exact name, then the rest by distance"
        );
        let first: Vec<_> = (things("obj_fakechest", &here).iter())
            .map(|h| h.hash.unwrap())
            .collect();
        assert_eq!(first[..2], [4, 2], "exact whatever the case");
    }

    #[test]
    fn events_are_found_among_the_list_given() {
        let known: BTreeSet<String> = ["FakeFlow", "FakeFlowTwo", "FakeOther"]
            .map(Into::into)
            .into();
        let found = events("fakeflow", &known).unwrap();
        let names: Vec<&str> = found.hits.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names[..2], ["FakeFlow", "FakeFlowTwo"], "{found}");
        assert!(found.hits.iter().all(|h| h.kind == Kind::Event));
        assert!(events(" ", &known).is_err());
    }

    #[test]
    fn a_kind_reads_as_its_word() {
        for kind in [
            Kind::Item,
            Kind::Place,
            Kind::Thing,
            Kind::Flag,
            Kind::Event,
        ] {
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
        let place = found(map::KOKIRI_FOREST.get(), Kind::Place);
        assert!(place.hits.iter().all(|h| h.name.contains('/')), "{place}");
        assert!(!place.hits.is_empty());
    }

    #[test]
    fn the_events_found_are_those_play_takes() {
        let Some(romfs) = dev_dump() else { return };
        let all = crate::dev::event::installed(&romfs).unwrap();
        let event = all.iter().next().expect("the game has events");
        let found = find(&romfs, event, Kind::Event, None).unwrap();
        assert_eq!(&found.hits[0].name, event, "{found}");
        assert!(found.hits.iter().all(|h| all.contains(&h.name)), "{found}");
        assert!(found.hits.len() <= MOST);
    }
}

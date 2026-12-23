//! World-graph facts read from Banc files: scene exits, and the GameData
//! flags that make an actor exist or vanish.
//!
//! A node is a Banc param name such as a field's child map. Overworld maps
//! have one per era; dungeons have a single era-less one.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use anyhow::Result;
use ounce_formats::{Byml, BymlDoc, EventKind, Fields, paths};
use ounce_romfs::{Romfs, files_with_suffix};

use crate::checks::{self, actors, bancs, str_field};
use crate::flows;
use crate::known::{ActorName, Name, actor, field, flow};
use crate::per_dump::PerDump;
use crate::placed;

const EXIT_ACTOR: &ActorName = actor::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR;

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    clap::ValueEnum,
)]
#[serde(rename_all = "lowercase")]
pub enum Era {
    #[default]
    Child,
    Adult,
}

impl Era {
    pub const BOTH: [Era; 2] = [Era::Child, Era::Adult];

    /// The era a logic file's `era` word names, `child` or `adult`. The
    /// parser reads it as a plain word; this is where it becomes an age.
    pub fn of(word: &str) -> Option<Era> {
        match word {
            "child" => Some(Era::Child),
            "adult" => Some(Era::Adult),
            _ => None,
        }
    }

    fn next_banc_key(self) -> &'static str {
        match self {
            Era::Child => field::NEXT_BANC_PARAM_NAME_CHILD,
            Era::Adult => field::NEXT_BANC_PARAM_NAME_ADULT,
        }
    }
}

/// Each word clap takes for `T` is serde's for it too, both ways, so a
/// caller that reads JSON takes the command line's words.
#[cfg(any(test, feature = "fixture"))]
pub fn same_words<T>()
where
    T: clap::ValueEnum + serde::Serialize + serde::de::DeserializeOwned + PartialEq + fmt::Debug,
{
    for value in T::value_variants() {
        let word = value.to_possible_value().expect("not skipped");
        let word = serde_json::Value::from(word.get_name());
        assert_eq!(serde_json::to_value(value).unwrap(), word);
        assert_eq!(&serde_json::from_value::<T>(word).unwrap(), value);
    }
}

impl From<bool> for Era {
    /// The age of a `child` flag.
    fn from(child: bool) -> Self {
        if child { Era::Child } else { Era::Adult }
    }
}

impl fmt::Display for Era {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Era::Child => "child",
            Era::Adult => "adult",
        })
    }
}

/// An overworld map's child-era `_Static` file is that map's child node, child
/// only. A dungeon file serves both eras.
pub fn node_of(file: &str) -> (String, Vec<Era>) {
    let stem = paths::file_name(file);
    let node = ["_Static", "_Dynamic"]
        .iter()
        .find_map(|s| stem.split_once(s).map(|(n, _)| n))
        .unwrap_or(stem);
    let eras = if node.contains(placed::CHILD) {
        vec![Era::Child]
    } else if node.contains(placed::ADULT) {
        vec![Era::Adult]
    } else {
        Era::BOTH.to_vec()
    };
    (node.to_owned(), eras)
}

/// A flag gate on an actor: it exists only while `flag` is set, or only
/// while it is unset when `negated`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Presence {
    pub flag: String,
    pub negated: bool,
}

impl fmt::Display for Presence {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let bang = if self.negated { "!" } else { "" };
        write!(f, "{bang}{}", self.flag)
    }
}

/// `presence` as shown in a listing: its flag, or `-` for none.
pub fn shown(presence: Option<&Presence>) -> String {
    presence.map_or("-".into(), ToString::to_string)
}

pub fn presence_of(actor: &Byml) -> Option<Presence> {
    let p = actor.look("Presence")?;
    Some(Presence {
        flag: str_field(p, field::FLAG_NAME)?.to_owned(),
        negated: p.look(field::IS_NEGATION)?.as_bool().unwrap_or(false),
    })
}

/// What an area's alternative map (adult Kakariko and Zora's Domain each
/// have one) puts after its plain map's name.
const ALTERNATIVE: &str = "_Alternative";

/// The map `map` stands in for, if it's an alternative one, else itself. The
/// two share their ground, their picture and their spots.
pub fn plain_map(map: &str) -> &str {
    map.strip_suffix(ALTERNATIVE).unwrap_or(map)
}

/// The name of `map`'s alternative map.
pub fn alternative_map(map: &str) -> String {
    format!("{map}{ALTERNATIVE}")
}

/// The `to_start` of an exit that names no start position: it lands at the
/// map's default one. Part of the exit's spot key, so every exit to the
/// same default start shares it.
pub const NO_START_POS: &str = "-";

/// A scene transition: walking into it in `from` as `era` lands at
/// `to_start` in `to`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Exit {
    pub from: String,
    pub era: Era,
    pub to: String,
    /// Its start position's name, else [`NO_START_POS`].
    pub to_start: String,
    /// The gate's own placement name, when it has one.
    pub name: Option<String>,
    /// The flag the gate needs to exist at all, if any.
    pub presence: Option<Presence>,
}

/// Every distinct exit. The same gate is often placed several times (wide
/// entrances are several trigger boxes), so duplicates collapse. Kept per
/// dump.
pub fn exits(romfs: &Romfs) -> Result<BTreeSet<Exit>> {
    static KEPT: PerDump<BTreeSet<Exit>> = PerDump::new();
    KEPT.get(romfs, || find_exits(romfs))
}

/// Every `MAP/SPOT` a spawn can name: where scene exits arrive, and where
/// flows send Link (warp pads, blue warps).
pub fn destinations(romfs: &Romfs) -> Result<BTreeSet<String>> {
    let mut out: BTreeSet<String> = exits(romfs)?
        .into_iter()
        .map(|e| format!("{}/{}", e.to, e.to_start))
        .collect();
    for name in flows::names(romfs)? {
        let Some(flow) = flows::load(romfs, &name)? else {
            continue;
        };
        // Map changes, and the warp songs' calls into theirs.
        for event in &flow.events {
            let (EventKind::Action { params, .. } | EventKind::SubFlow { params, .. }) =
                &event.kind
            else {
                continue;
            };
            let Some(spot) = flows::literal(params, field::NEXT_START_POS) else {
                continue;
            };
            let maps = [field::NEXT_BANC, flow::CHILD_BANC, flow::ADULT_BANC];
            for map in maps.into_iter().filter_map(|k| flows::literal(params, k)) {
                out.insert(format!("{map}/{spot}"));
            }
        }
    }
    out.retain(|d| !d.ends_with('/'));
    Ok(out)
}

fn find_exits(romfs: &Romfs) -> Result<BTreeSet<Exit>> {
    Ok(placed_exits(romfs)?.into_iter().map(|(e, _)| e).collect())
}

/// Every exit placement with where it stands, x, y (up), z in m: a wide
/// entrance once per trigger box. Kept per dump.
pub fn placed_exits(romfs: &Romfs) -> Result<Vec<(Exit, [f32; 3])>> {
    static KEPT: PerDump<Vec<(Exit, [f32; 3])>> = PerDump::new();
    KEPT.get(romfs, || find_placed_exits(romfs))
}

/// The `_after` doors of the tunnel between Goron City and the Lost Woods
/// (`woods_tunnel`), by name.
const UNMADE: [&Name; 2] = [
    field::GORON_CITY_LOST_WOOD_SIDE_AFTER,
    field::LOST_WOOD_GORON_CITY_SIDE_AFTER,
];

/// Whether the door named `name` is one the seed never makes, which the
/// world's exits and the entrance table leave out.
pub fn unmade(name: &str) -> bool {
    UNMADE.iter().any(|n| name == **n)
}

fn find_placed_exits(romfs: &Romfs) -> Result<Vec<(Exit, [f32; 3])>> {
    let mut out = Vec::new();
    for (file, doc) in bancs(romfs)? {
        let doc = doc?;
        let (from, eras) = node_of(&file);
        for actor in actors(&doc.root)? {
            if str_field(actor, checks::GYAML) != Some(EXIT_ACTOR) {
                continue;
            }
            if str_field(actor, "Name").is_some_and(unmade) {
                continue;
            }
            let Some(dynamic) = actor.as_map()?.get(crate::checks::DYNAMIC) else {
                continue;
            };
            let presence = presence_of(actor);
            let at = placed::pose_of(actor).at;
            for &era in &eras {
                let Some(to) = str_field(dynamic, era.next_banc_key()) else {
                    continue;
                };
                out.push((
                    Exit {
                        from: from.clone(),
                        era,
                        to: to.to_owned(),
                        to_start: str_field(dynamic, field::NEXT_START_POS_NAME)
                            .unwrap_or(NO_START_POS)
                            .to_owned(),
                        name: str_field(actor, "Name").map(str::to_owned),
                        presence: presence.clone(),
                    },
                    at,
                ));
            }
        }
    }
    Ok(out)
}

/// Maps the game swaps for an `_Alternative` copy while a flag is set,
/// e.g. Zora's Domain as an adult, which has its own flag.
/// Named on the neighbours' GameBancParam `OptimizeChangeBancUnits`.
pub fn alternatives(romfs: &Romfs) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for path in files_with_suffix(
        &romfs
            .root()
            .join(format!("Banc/{}", field::GAME_BANC_PARAM)),
        ".bgyml",
    )? {
        let doc = BymlDoc::parse(&romfs.read(&romfs.rel(&path)?)?)?;
        let Some(units) = doc.root.as_map()?.get(&**field::OPTIMIZE_CHANGE_BANC_UNITS) else {
            continue;
        };
        for unit in units.as_array()? {
            if let (Some(banc), Some(flag)) = (
                str_field(unit, field::BANC_PARAM_NAME),
                str_field(unit, field::ALTERNATIVE_GAME_DATA).filter(|f| !f.is_empty()),
            ) {
                out.insert(banc.to_owned(), flag.to_owned());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::map;

    #[test]
    fn an_age_reads_as_the_command_line_writes_it() {
        same_words::<Era>();
    }

    #[test]
    fn nodes_and_eras_come_from_the_file_name() {
        needs_names!();
        let (n, e) = node_of(&format!(
            "Banc/{}/{}_Static.bcett.byml.zs",
            map::KOKIRI_FOREST,
            map::KOKIRI_FOREST_CHILD
        ));
        assert_eq!(n, map::KOKIRI_FOREST_CHILD);
        assert_eq!(e, [Era::Child]);
        let (n, e) = node_of(&format!(
            "Banc/{}/{}_Static.bcett.byml.zs",
            map::ZORA_DOMAIN,
            map::ZORA_DOMAIN_ADULT_ALTERNATIVE
        ));
        assert_eq!(n, map::ZORA_DOMAIN_ADULT_ALTERNATIVE);
        assert_eq!(e, [Era::Adult]);
        let (n, e) = node_of(&format!(
            "Banc/{}/{}_Dynamic.bcett.byml.zs",
            map::FIRE_TEMPLE,
            map::FIRE_TEMPLE
        ));
        assert_eq!(n, map::FIRE_TEMPLE);
        assert_eq!(e.len(), 2);
    }
}

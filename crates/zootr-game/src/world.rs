//! World-graph facts read from Banc files: scene exits, and the GameData
//! flags that make an actor exist or vanish.
//!
//! A node is a Banc param name such as a field's child map. Overworld maps
//! have one per era; dungeons have a single era-less one.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use anyhow::Result;
use ounce_formats::{BymlDoc, EventKind};
use ounce_romfs::{Romfs, files_with_suffix};
use zootr_raw::exits::trigger_of;
use zootr_raw::maps::ALTERNATIVE;
pub use zootr_raw::maps::plain_map;
pub use zootr_raw::presence::*;

use crate::checks::{actors, bancs, str_field};
use crate::flows;
use crate::known::{MapName, Name, field};
use crate::per_dump::PerDump;
use crate::placed;
use crate::worded::Worded;

crate::worded! {
    /// Which age Link is, and the maps as he finds them then.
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
    )]
    #[serde(rename_all = "lowercase")]
    pub enum Era {
        #[default]
        Child = "child";
        Adult = "adult";
    }
}

impl Era {
    /// Both ages, child first.
    pub const BOTH: [Era; 2] = [Era::Child, Era::Adult];

    /// The era a logic file's `era` word names, `child` or `adult`. The
    /// parser reads it as a plain word; this is where it becomes an age.
    pub fn of(word: &str) -> Option<Era> {
        Self::from_word(word)
    }
}

/// Each word the command line takes for `T` is serde's for it too, both ways, so a
/// caller that reads JSON takes the command line's words.
#[cfg(any(test, feature = "fixture"))]
pub fn same_words<T>()
where
    T: Worded + serde::Serialize + serde::de::DeserializeOwned + PartialEq + fmt::Debug,
{
    written_words::<T>();
    for value in T::ALL {
        let word = serde_json::Value::from(value.word());
        assert_eq!(&serde_json::from_value::<T>(word).unwrap(), value);
    }
}

/// Each word the command line takes for `T` is what serde writes for it.
#[cfg(any(test, feature = "fixture"))]
pub fn written_words<T: Worded + serde::Serialize>() {
    for value in T::ALL {
        let word = serde_json::Value::from(value.word());
        assert_eq!(serde_json::to_value(value).unwrap(), word);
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
        f.write_str(self.word())
    }
}

/// An overworld map's child-era `_Static` file is that map's child node, child
/// only. A dungeon file serves both eras.
pub fn node_of(file: &str) -> (MapName, Vec<Era>) {
    (MapName::of(placed::map_of(file)), eras_of(file))
}

/// The eras a map serves, by its name or its file.
pub fn eras_of(file: &str) -> Vec<Era> {
    let node = placed::map_of(file);
    if node.contains(placed::CHILD) {
        vec![Era::Child]
    } else if node.contains(placed::ADULT) {
        vec![Era::Adult]
    } else {
        Era::BOTH.to_vec()
    }
}

/// Whether what's shown by `presence` is there on a new file, for a child or
/// an adult: no flag is set but the one that says Link is a child.
pub fn on_new_file(presence: Option<&Presence>, child: bool) -> bool {
    let set = |flag: &str| child && flag == crate::known::flag::SEQUENCE_IS_CHILDHOOD.get();
    presence.is_none_or(|p| set(&p.flag) != p.negated)
}

/// `presence` as shown in a listing: its flag, or `-` for none.
pub fn shown(presence: Option<&Presence>) -> String {
    presence.map_or("-".into(), ToString::to_string)
}

/// The name of `map`'s alternative map.
pub fn alternative_map(map: &MapName) -> MapName {
    MapName::of(&format!("{map}{ALTERNATIVE}"))
}

/// The `to_start` of an exit that names no start position: it lands at the
/// map's default one. Part of the exit's spot key, so every exit to the
/// same default start shares it.
pub const NO_START_POS: &str = "-";

/// A scene transition: walking into it in `from` as `era` lands at
/// `to_start` in `to`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Exit {
    pub from: MapName,
    pub era: Era,
    pub to: MapName,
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
/// flows send Link (warp pads, blue warps). Kept per dump.
pub fn destinations(romfs: &Romfs) -> Result<BTreeSet<String>> {
    static KEPT: PerDump<BTreeSet<String>> = PerDump::new();
    KEPT.get(romfs, || find_destinations(romfs))
}

fn find_destinations(romfs: &Romfs) -> Result<BTreeSet<String>> {
    let mut out: BTreeSet<String> = exits(romfs)?
        .into_iter()
        .filter(|e| e.to_start != NO_START_POS)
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
            let maps = [field::NEXT_BANC, field::CHILD_BANC, field::ADULT_BANC];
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
            let Some(trigger) = trigger_of(actor) else {
                continue;
            };
            if trigger.name.as_deref().is_some_and(unmade) {
                continue;
            }
            for &era in &eras {
                let to = match era {
                    Era::Child => &trigger.child,
                    Era::Adult => &trigger.adult,
                };
                let Some(to) = to else {
                    continue;
                };
                out.push((
                    Exit {
                        from,
                        era,
                        to: MapName::of(to),
                        to_start: (trigger.start.clone())
                            .unwrap_or_else(|| NO_START_POS.to_owned()),
                        name: trigger.name.clone(),
                        presence: trigger.presence.clone(),
                    },
                    trigger.pose.at,
                ));
            }
        }
    }
    Ok(out)
}

/// Maps the game swaps for an `_Alternative` copy while a flag is set, by map,
/// e.g. Zora's Domain as an adult, which has its own flag.
/// Named on the neighbours' GameBancParam `OptimizeChangeBancUnits`.
pub fn alternatives(romfs: &Romfs) -> Result<BTreeMap<MapName, String>> {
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
                out.insert(MapName::of(banc), flag.to_owned());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{area, map};

    #[test]
    fn a_new_file_has_no_flag_set_but_childhood() {
        let by = |flag: &str, negated| {
            let flag = flag.to_owned();
            Some(Presence { flag, negated })
        };
        let there = |p: Option<Presence>, child| on_new_file(p.as_ref(), child);
        let childhood = crate::known::flag::SEQUENCE_IS_CHILDHOOD.get();
        assert!(there(None, true));
        assert!(!there(by("FakeMelted", false), true) && there(by("FakeMelted", true), false));
        assert!(there(by(childhood, false), true) && !there(by(childhood, false), false));
        assert!(there(by(childhood, true), false) && !there(by(childhood, true), true));
    }

    #[test]
    fn an_age_reads_as_the_command_line_writes_it() {
        same_words::<Era>();
    }

    #[test]
    fn nodes_and_eras_come_from_the_file_name() {
        needs_names!();
        let (n, e) = node_of(&placed::static_file(
            area::KOKIRI_FOREST,
            map::KOKIRI_FOREST_CHILD,
        ));
        assert_eq!(n, map::KOKIRI_FOREST_CHILD);
        assert_eq!(e, [Era::Child]);
        let (n, e) = node_of(&placed::static_file(
            area::ZORA_DOMAIN,
            map::ZORA_DOMAIN_ADULT_ALTERNATIVE,
        ));
        assert_eq!(n, map::ZORA_DOMAIN_ADULT_ALTERNATIVE);
        assert_eq!(e, [Era::Adult]);
        // A map's own name says the same as its files'.
        let (n, e) = node_of(map::KOKIRI_FOREST_ADULT);
        assert_eq!(n, map::KOKIRI_FOREST_ADULT);
        assert_eq!(e, [Era::Adult]);
        let (n, e) = node_of(&placed::dynamic_file(area::FIRE_TEMPLE, map::FIRE_TEMPLE));
        assert_eq!(n, map::FIRE_TEMPLE);
        assert_eq!(e.len(), 2);
    }
}

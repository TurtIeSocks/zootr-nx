//! What each Presence flag means: its GameData kind, the expression behind
//! it when it's a BoolExp, and which flows set it when it's a plain Bool.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use ounce_formats::{Byml, EventKind, Flowchart, murmur3};
use ounce_romfs::{PACKS, Romfs, files_with_suffix};

use crate::checks::{actors, bancs};
use crate::events::Flows;
use crate::flows;
use crate::gamedata::{GameData, got_flag};
use crate::known::{AreaName, FlagName, field, flag};
use crate::world::presence_of;

/// The table of the scenes' played flags.
pub const PLAYED: &FlagName = flag::HAVE_PLAYED_EVENT;

/// `name`'s played flag.
pub fn played_flag(name: &str) -> String {
    format!("{PLAYED}.{name}")
}

/// The name a played flag is for, the inverse of [`played_flag`].
pub fn played_name(flag: &str) -> Option<&str> {
    flag.strip_prefix(PLAYED.get())?.strip_prefix('.')
}

const SETTER: &str = "EventTriggerSetGameData";
/// Every actor with a pack, by name, sorted.
pub fn pack_actors(romfs: &Romfs) -> Result<Vec<String>> {
    let mut names: Vec<String> = files_with_suffix(&romfs.root().join(PACKS.0), PACKS.1)?
        .iter()
        .filter_map(|p| p.file_name()?.to_str()?.strip_suffix(PACKS.1))
        .map(str::to_owned)
        .collect();
    names.sort();
    Ok(names)
}

/// How the maps use one flag.
#[derive(Default)]
pub struct Usage {
    /// Actors that exist while the flag is set.
    pub when_set: usize,
    /// Actors that exist while it's unset.
    pub when_unset: usize,
    pub areas: BTreeSet<AreaName>,
}

/// The GameData names `chart`'s actions set.
pub fn set_in(chart: &Flowchart) -> impl Iterator<Item = &str> {
    chart.events.iter().filter_map(|e| {
        let EventKind::Action {
            actor,
            action,
            params,
            ..
        } = &e.kind
        else {
            return None;
        };
        if !chart.actor_of(*actor).actions[*action as usize].starts_with(SETTER) {
            return None;
        }
        flows::param(params, field::GAME_DATA_NAME)
    })
}

/// What the maps and flows say of the game's flags.
pub struct Survey {
    pub gamedata: GameData,
    pub presence: BTreeMap<String, Usage>,
    /// Flows that set each flag.
    pub setters: BTreeMap<String, BTreeSet<String>>,
}

fn learn_all(gd: &mut GameData, v: &Byml) {
    match v {
        Byml::String(s) => gd.learn(s),
        Byml::Array(a) => a.iter().for_each(|v| learn_all(gd, v)),
        Byml::Map(m) => m.values().for_each(|v| learn_all(gd, v)),
        _ => {}
    }
}

fn learn(gd: &mut GameData, s: &str) {
    gd.learn(s);
    // Quest step enums are named after their challenge.
    gd.learn(&format!("{}{s}", crate::game::SAVED));
    // The game sets an event's played flag, named after the event.
    gd.learn(&played_flag(s));
}

/// Learns the names `flows` hold: their rows and charts, and every string
/// in one.
pub fn learn_flows(gd: &mut GameData, flows: &Flows) {
    let strings = flows.charts.values().flat_map(flows::strings);
    let names = flows.rows().keys().chain(flows.charts.keys());
    for name in names.map(String::as_str).chain(strings) {
        learn(gd, name);
    }
}

impl Survey {
    /// Reads every map and `flows`.
    pub fn load(romfs: &Romfs, flows: &Flows) -> Result<Self> {
        let mut gamedata = GameData::load(romfs)?;
        let mut presence = BTreeMap::<String, Usage>::new();
        for (file, doc) in bancs(romfs)? {
            let doc = doc?;
            let area = AreaName::of(crate::checks::area_of(&file));
            for actor in actors(&doc.root)? {
                learn_all(&mut gamedata, actor);
                if let Some(p) = presence_of(actor) {
                    let u = presence.entry(p.flag).or_default();
                    *if p.negated {
                        &mut u.when_unset
                    } else {
                        &mut u.when_set
                    } += 1;
                    u.areas.insert(area);
                }
            }
        }
        // Flags the engine sets itself, named after an actor or a flow.
        for actor in pack_actors(romfs)? {
            gamedata.learn(&got_flag(actor));
        }
        // Link's heart containers, which the engine alone reads and writes.
        gamedata.learn("PlayerStatus.MaxLife");
        let mut setters = BTreeMap::<String, BTreeSet<String>>::new();
        learn_flows(&mut gamedata, flows);
        for (name, chart) in &flows.charts {
            for flag in set_in(chart) {
                setters
                    .entry(flag.to_owned())
                    .or_default()
                    .insert(name.clone());
            }
        }
        Ok(Self {
            gamedata,
            presence,
            setters,
        })
    }

    /// One line on what `flag` is: its expression, its setters, or that
    /// nothing in the data sets it.
    pub fn describe(&self, flag: &str) -> Result<String> {
        let table = (self.gamedata.kind_of(flag))
            .map_or_else(|| format!("not in {}", field::GAME_DATA), str::to_owned);
        if let Some(expr) = self.gamedata.expr(flag)? {
            return Ok(format!("{table}: {expr}"));
        }
        let set = match self.setters.get(flag) {
            Some(s) => format!(
                "{table}, set by {}",
                s.iter().cloned().collect::<Vec<_>>().join(", ")
            ),
            None => format!("{table}, set outside flows"),
        };
        let read = self.gamedata.read_by_exps().contains(&murmur3(flag));
        Ok(if read {
            format!("{set}, read by a {}", field::BOOL_EXP)
        } else {
            set
        })
    }
}

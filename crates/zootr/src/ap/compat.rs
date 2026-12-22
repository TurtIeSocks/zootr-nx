//! The AP contract: what an Archipelago game in progress needs from the
//! app to carry on across an update. Each item id is the same item at the
//! same level of its line, each exposed setting reads its values the same
//! way, the client reads and writes the same save Ints, and each check's
//! location id is ticked by the same flag. [`AP_COMPAT`] is its version.
//!
//! `testdata/compat.json` keeps the contract as [`AP_COMPAT`] last saw it.
//! A change to the contract fails its tests until `zootr ap compat --write`
//! saves it again, which refuses unless the version is past the last
//! release's (`testdata/released.json`): one bump a release, however many
//! changes go into it.
//! Only the settings part reads without the dump: items and the goal go by
//! game names, and the checks build a seed. A PR checks the settings, and
//! the rest is checked after the merge.
//!
//! Which checks a seed's settings shuffle isn't in it: `ApSeed::resolve`
//! refuses a seed whose placements don't match, one seed at a time.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use ounce_formats::Romfs;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::ids::Ids;
use super::{AP_COMPAT, ApSeed, DEATHS, GOAL_DONE, OPTIONS, RECEIVED, goal, names};
use crate::gamedata::{GameData, hash};
use crate::generate::{self, Extras};
use crate::progress::Run;
use crate::settings::{Kind, schema};
use crate::tracker::Tracker;

/// The seed the checks part is taken from: slot 1 of a two-slot znx
/// multiworld from AP's `Generate.py`.
const FIXTURE: &[u8] = include_bytes!("testdata/two_slots.apznx");

/// Where the contract is kept, in the source tree.
fn snapshot() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/ap/testdata/compat.json")
}

/// What a game in progress holds this app to.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Contract {
    /// The [`AP_COMPAT`] it was saved under.
    compat: u32,
    /// Each item id's item.
    items: BTreeMap<u64, Item>,
    /// Each exposed setting's values, by id.
    settings: BTreeMap<String, Value>,
    /// The save Ints the client reads and writes, by what they're for.
    save: BTreeMap<String, String>,
    /// Each location id of the fixture's checks, and the flag that ticks it.
    checks: BTreeMap<u64, String>,
}

/// What Link gets for an item id.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Item {
    name: String,
    /// The upgrade line it's a level of, if it climbs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    line: Option<String>,
    /// Its level on that line, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    level: Option<usize>,
}

impl Contract {
    /// The contract this build keeps.
    fn now(romfs: &Romfs) -> Result<Self> {
        Ok(Self {
            compat: AP_COMPAT,
            items: items()?,
            settings: settings(),
            save: save()?,
            checks: checks(romfs)?,
        })
    }

    /// `now` to save over `self`, or `None` when nothing changed. Refuses a
    /// changed contract under the version the last release shipped,
    /// `released`, and a version going back.
    fn refresh(&self, now: Self, released: u32) -> Result<Option<Self>> {
        if *self == now {
            return Ok(None);
        }
        ensure!(
            now.compat >= self.compat,
            "AP_COMPAT went back below {}, the contract's",
            self.compat
        );
        ensure!(
            now.compat > released,
            "the AP contract changed: bump AP_COMPAT in ap/mod.rs past {released}, the last release's, first"
        );
        Ok(Some(now))
    }
}

/// Every item the world names, by id: its name, and its line and level.
fn items() -> Result<BTreeMap<u64, Item>> {
    let ids = Ids::load()?;
    let levels = names::levels()?;
    let at = |actor: &str| {
        levels.iter().find_map(|(line, steps)| {
            let level = steps.iter().position(|(a, _)| *a == actor)?;
            Some((line.to_string(), level + 1))
        })
    };
    (ids.actors(names::named().map(names::same)).into_iter())
        .map(|(id, actor)| {
            let (line, level) = at(actor).unzip();
            let name = names::item(actor, false)?.to_owned();
            Ok((id, Item { name, line, level }))
        })
        .collect()
}

/// Each exposed setting's values: a toggle, a choice's ids, a number's
/// range, or a start inventory.
fn settings() -> BTreeMap<String, Value> {
    let defs = schema();
    let values = |kind: &Kind| match kind {
        Kind::Toggle { .. } => json!("toggle"),
        Kind::Choice { options, .. } => json!(options.iter().map(|c| &c.id).collect::<Vec<_>>()),
        Kind::Number { min, max, step, .. } => json!({ "min": min, "max": max, "step": step }),
        Kind::Inventory { .. } => json!("inventory"),
        Kind::Goal { .. } => json!("goal"),
    };
    (OPTIONS.iter())
        .filter_map(|id| defs.iter().find(|d| d.id == *id))
        .map(|d| (d.id.to_string(), values(&d.kind)))
        .collect()
}

/// The save Ints the client uses, by hash, and the step that's the goal.
fn save() -> Result<BTreeMap<String, String>> {
    let named = |name: &str| hash(name).map(|h| format!("#{h:08x}"));
    Ok(BTreeMap::from([
        ("received".into(), named(RECEIVED)?),
        ("deaths".into(), format!("#{DEATHS:08x}")),
        ("goal".into(), named(&goal())?),
        ("goal-done".into(), GOAL_DONE.name().into()),
    ]))
}

/// Each location id the fixture's seed places, and the flag the tracker
/// reads for its check.
fn checks(romfs: &Romfs) -> Result<BTreeMap<u64, String>> {
    let seed = ApSeed {
        compat: Some(AP_COMPAT),
        ..ApSeed::from_zip(FIXTURE)?
    };
    let (settings, extras) = (seed.full_settings(), Extras::ap(seed.clone()));
    let run = Run::silent();
    let report =
        generate::throwaway(|d| generate::generate(romfs, d, seed.seed, &settings, &extras, &run))?;
    let tracker = Tracker::new(&GameData::named(romfs)?, &report.spots)?;
    let ids = Ids::load()?;
    Ok((report.spots.iter())
        .filter(|s| seed.placements.contains_key(&s.hash))
        .filter_map(|s| Some((ids.location_id(s.hash)?, tracker.flag(s.hash)?.to_string())))
        .collect())
}

/// The AP contract the last release shipped, as `testdata/released.json`
/// keeps it (RELEASING.md refreshes it with each release).
fn released() -> Result<u32> {
    #[derive(Deserialize)]
    struct Released {
        compat: u32,
    }
    let path = snapshot().with_file_name("released.json");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    Ok(serde_json::from_str::<Released>(&text)?.compat)
}

/// Save the contract this build keeps over `testdata/compat.json`. Refuses
/// a changed one until [`AP_COMPAT`] is past the last release's. Whether
/// it changed.
pub fn write(romfs: &Romfs) -> Result<bool> {
    let path = snapshot();
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let kept: Contract = serde_json::from_str(&text)?;
    let Some(now) = kept.refresh(Contract::now(romfs)?, released()?)? else {
        return Ok(false);
    };
    std::fs::write(&path, serde_json::to_string_pretty(&now)? + "\n")
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    const CHANGED: &str =
        "the AP contract changed: bump AP_COMPAT in ap/mod.rs, then `zootr ap compat --write`";

    fn kept() -> Contract {
        serde_json::from_str(include_str!("testdata/compat.json")).unwrap()
    }

    #[test]
    fn the_settings_contract_matches_its_snapshot() {
        let kept = kept();
        assert_eq!(kept.compat, AP_COMPAT, "{CHANGED}");
        assert_eq!(kept.settings, settings(), "{CHANGED}");
    }

    /// Items, the save and the checks go by the game's names.
    #[test]
    fn the_rest_of_the_contract_matches_its_snapshot() {
        let Some(romfs) = dev_dump() else { return };
        let (kept, now) = (kept(), Contract::now(&romfs).unwrap());
        assert!(!kept.checks.is_empty());
        assert_eq!(kept.items, now.items, "{CHANGED}");
        assert_eq!(kept.save, now.save, "{CHANGED}");
        assert_eq!(kept.checks, now.checks, "{CHANGED}");
    }

    #[test]
    fn a_changed_contract_is_saved_only_under_a_new_version() {
        let at = |compat| Contract {
            compat,
            ..Default::default()
        };
        let changed = |compat| Contract {
            compat,
            save: BTreeMap::from([("FakeInt".into(), "#00000001".into())]),
            ..Default::default()
        };
        // Released at 3: a change needs 4.
        assert!(at(3).refresh(at(3), 3).unwrap().is_none());
        let refused = at(3).refresh(changed(3), 3).unwrap_err().to_string();
        assert!(refused.contains("past 3"), "{refused}");
        assert_eq!(at(3).refresh(changed(4), 3).unwrap(), Some(changed(4)));
        // A bump alone saves too.
        assert!(at(3).refresh(at(4), 3).unwrap().is_some());
    }

    /// One bump a release: 4 is unreleased, so another change saves under
    /// it, never under a version going back.
    #[test]
    fn an_unreleased_contract_changes_without_another_bump() {
        let changed = |compat| Contract {
            compat,
            save: BTreeMap::from([("FakeInt".into(), "#00000001".into())]),
            ..Default::default()
        };
        let kept = Contract {
            compat: 4,
            ..Default::default()
        };
        assert_eq!(kept.refresh(changed(4), 3).unwrap(), Some(changed(4)));
        let back = kept.refresh(changed(3), 2).unwrap_err().to_string();
        assert!(back.contains("back below 4"), "{back}");
    }

    #[test]
    fn the_last_release_s_contract_is_read() {
        assert!(released().unwrap() >= 1);
        assert!(released().unwrap() <= AP_COMPAT);
    }

    #[test]
    fn every_item_the_world_names_is_in_the_contract() {
        if dev_dump().is_none() {
            return;
        }
        let items = items().unwrap();
        assert!(
            items
                .values()
                .any(|i| i.line.is_some() && i.level == Some(2))
        );
        let ids = Ids::load().unwrap();
        let named = ids.actors(names::named().map(names::same));
        assert_eq!(items.len(), named.len());
    }
}

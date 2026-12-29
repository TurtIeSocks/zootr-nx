//! Answers the `znx` world's own logic has to match: for each exposed
//! option, mixes of them all and seeded handfuls of the pool, which checks
//! Rust logic reaches and whether it beats the seed.
//!
//! Written small (`exported.golden` reads it back): one case a line, its
//! settings as they differ from each option's default, and each row's
//! items as ids, a repeated one as `[id, count]`.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use serde_json::{Value, json};

use super::ids::Ids;
use super::seed::layouts::Refused;
use super::seed::{Dump, Rolled, Seed};
use super::{OPTIONS, SETS};
use zootr_edits::shops::Slot;
use zootr_game::rng::Rng;
use zootr_ids::settings::{FILLERS, Setting, SettingDef, Settings, def};
use zootr_logic::keys::KeyModes;

/// How many shares a case splits the pool in. Its first row holds none, and
/// each after it one more, up to all: the goal only shows once enough is in
/// hand.
const SHARES: usize = 4;

/// Every AP option's value in `settings`, by `default` if unset: a set's
/// as the children it holds on.
fn values(
    settings: &Settings,
    default: fn(&SettingDef) -> Value,
) -> serde_json::Map<String, Value> {
    let value = |id: Setting| {
        let set = settings.get(id).cloned();
        set.unwrap_or_else(|| default(def(id)))
    };
    let mut out = serde_json::Map::new();
    for &id in OPTIONS {
        out.insert(id.to_string(), value(id));
    }
    for set in SETS {
        let mut on = Vec::new();
        for d in set.members() {
            if value(d.id) == Value::Bool(true) {
                on.push(json!(d.id));
            }
        }
        out.insert(set.id.into(), Value::Array(on));
    }
    out
}

/// Each AP option in `settings` off its default in the world, which reads
/// one left out as that.
pub fn changed(settings: &Settings) -> serde_json::Map<String, Value> {
    let defaults = values(&Settings::new(), super::default_of);
    let mut out = values(settings, |d| d.kind.default_value());
    out.retain(|id, v| defaults.get(id) != Some(v));
    out
}

/// `items`, names from the export's items, as their ids: a repeated one as
/// `[id, count]`.
fn counted(items: &[&str], item_ids: &HashMap<&str, u64>) -> Result<Vec<Value>> {
    let mut counts = BTreeMap::new();
    for name in items {
        let id = item_ids
            .get(name)
            .with_context(|| format!("no id for item {name}"))?;
        *counts.entry(*id).or_insert(0u32) += 1;
    }
    let one = |(id, n): (u64, u32)| if n == 1 { json!(id) } else { json!([id, n]) };
    Ok(counts.into_iter().map(one).collect())
}

/// The roll a case of `settings` starts from: its options' own, so a case
/// added before it doesn't roll it again.
pub fn roll(settings: &Settings) -> u64 {
    ounce_formats::fnv1a64(Value::Object(changed(settings)).to_string().as_bytes())
}

/// The golden case of `settings` the world refuses, as `refused` says:
/// its options, and the dungeon its error names.
pub fn refused(settings: &Settings, refused: &Refused) -> Result<Value> {
    let dungeon = zootr_ids::areas::area(&refused.dungeon.area())?;
    Ok(json!({ "settings": changed(settings), "refused": dungeon }))
}

/// What every case is written from, beside its own seed.
pub struct Sheet<'a> {
    pub dump: &'a Dump<'a>,
    pub ids: &'a Ids,
    /// Each item's id by its name.
    pub item_ids: HashMap<&'a str, u64>,
    pub slots: &'a [Slot],
}

impl Sheet<'_> {
    /// A golden case: `seed`, built with `settings` set, and its rows. The
    /// last row holds the whole pool, which the world's own has to match.
    pub fn case(&self, settings: &Settings, seed: &Seed, rolled: &Rolled) -> Result<Value> {
        let mut rows = Vec::new();
        for share in 0..=SHARES {
            let mut pool = seed.dealt.pool.clone();
            Rng::new(roll(settings).wrapping_add(share as u64)).shuffle(&mut pool);
            pool.truncate(pool.len() * share / SHARES);
            let mut have = seed.start.clone();
            pool.iter().for_each(|i| have.add(i));
            let play = seed.play(&have);
            let goal = seed.world.beaten(&play.have);
            let reached = play.reached;
            let mut reachable = Vec::new();
            for hash in reached.into_iter().filter(|h| seed.dealt.free.contains(h)) {
                let id = self.ids.location_id(hash);
                reachable.push(id.with_context(|| format!("check {hash} has no id"))?);
            }
            reachable.sort();
            let new_game = &seed.dealt.new_game;
            let modes = KeyModes::of(new_game);
            let progressive = new_game.on.has(Setting::ProgressiveItems);
            let items = pool
                .iter()
                .map(|a| super::names::dealt(a, progressive, &modes, new_game.packs.sizes))
                .collect::<Result<Vec<_>>>()?;
            rows.push(json!({
                "items": counted(&items, &self.item_ids)?,
                "reachable": reachable,
                "goal": goal,
            }));
        }
        // The world rolls its own prices and parts: a case takes the seed's.
        let prices = super::priced::asked(self.slots, &seed.dealt.checks, &seed.dealt.new_game);
        let parts: serde_json::Map<String, Value> = (super::deal::parts())
            .map(|(id, among)| {
                let value = settings.get(id).cloned();
                (id.to_string(), value.unwrap_or(among[0].into()))
            })
            .collect();
        let mut case = json!({ "settings": changed(settings), "prices": prices, "parts": parts, "rows": rows });
        // The world picks a layout for each dungeon it lays small keys in:
        // a case takes the seed's, by its place in the dungeon's pool.
        if !seed.laid.is_empty() {
            let laid = (seed.laid.iter())
                .map(|(d, n)| Ok((zootr_ids::areas::area(&d.area())?, *n)))
                .collect::<Result<BTreeMap<_, _>>>()?;
            case["laid"] = json!(laid);
        }
        // The world rolls its own doors, starts and warps too: a case that moves any
        // takes the seed's, each door as `EXIT=TARGET`.
        if !rolled.doors.is_empty() {
            case["doors"] = rolled.doors.clone().into();
        }
        if let Some(spawns) = &rolled.spawns {
            case["spawns"] = serde_json::to_value(spawns)?;
        }
        if let Some(warps) = &rolled.warps {
            case["warps"] = serde_json::to_value(warps)?;
        }
        // How many slots each filler source filled, whatever its pick: the
        // rows the world turns into it.
        let mut sources = BTreeMap::new();
        for filler in seed.dealt.filled.by.iter().flatten() {
            *sources.entry(FILLERS[*filler as usize]).or_insert(0u32) += 1;
        }
        if !sources.is_empty() {
            case["sources"] = json!(sources);
        }
        // How many of the pool turn to traps. Which ones is each side's own
        // roll.
        let traps = seed.traps(self.dump.romfs())?;
        if traps > 0 {
            case["traps"] = traps.into();
        }
        Ok(case)
    }
}

/// How many seeds a case with shuffled doors, starts or warps tries. With the
/// dungeons' doors shuffled, the Door of Time closed and small keys kept
/// inside, about one seed in 175 reaches every key, so 400 tries come up
/// empty one export in ten.
pub const TRIES: usize = 2000;

/// The fewest checks Link must reach with only what he starts with, as the
/// world's `FREE`.
const FREE: usize = 5;

/// Whether `case`'s seed is one the world keeps its starts and warps for: the whole
/// pool beats it, and the start alone reaches [`FREE`] checks.
pub fn playable(case: &Value) -> bool {
    let rows = case["rows"].as_array();
    let (first, last) = match rows.map(Vec::as_slice) {
        Some([first, .., last]) => (first, last),
        _ => return false,
    };
    let room = first["reachable"].as_array().map_or(0, Vec::len);
    last["goal"] == Value::Bool(true) && room >= FREE
}

/// How far `case`'s seed goes, for one [`playable`] turns down.
pub fn reached(case: &Value) -> String {
    let rows = case["rows"].as_array().map_or(&[][..], Vec::as_slice);
    let count = |row: Option<&Value>| {
        let checks = row.and_then(|r| r["reachable"].as_array());
        checks.map_or(0, Vec::len)
    };
    let won = rows.last().is_some_and(|r| r["goal"] == Value::Bool(true));
    format!(
        "the start reaches {} checks, all items {}, and they {} the goal",
        count(rows.first()),
        count(rows.last()),
        if won { "meet" } else { "miss" }
    )
}

/// `cases` as golden.json: a JSON array, one case a line.
pub fn write(cases: &[Value]) -> Result<String> {
    let lines = cases.iter().map(serde_json::to_string);
    let lines = lines.collect::<serde_json::Result<Vec<_>>>()?;
    Ok(format!("[\n{}\n]\n", lines.join(",\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_world_asks_for_as_many_free_checks() {
        let world = crate::data_dir().join("../__init__.py");
        let text = std::fs::read_to_string(world).unwrap();
        // By line: Windows checks the world out with CRLF.
        let free = format!("FREE = {FREE}");
        assert!(text.lines().any(|line| line == free));
    }
}

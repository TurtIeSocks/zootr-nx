//! Small keys kept in their own dungeon, as world.json has them: the key
//! copies a row pins inside ([`pins`]), and the layouts a world lays a
//! dungeon's small keys by where the counting rules leave them too few
//! spots ([`table`]).

use std::collections::BTreeMap;

use anyhow::Result;
use serde_json::{Value, json};
use zootr_ids::areas::area;
use zootr_ids::keys::{self, DUNGEONS};
use zootr_ids::settings::{At, BossKeys, DungeonKeys, Logic, Setting};
use zootr_logic::logic::{RoomPlaces, past_boss_door};

use super::Ctx;
use super::namer::Namer;
use crate::names::ring_name;
use crate::rule::{Rules, all, any};
use crate::seed::layouts::{Pools, needs};

/// A setting's word as a rule.
fn at(at: impl Into<At>) -> Value {
    json!({ "setting": at.into() })
}

/// When the options keep small keys inside their own dungeon
/// (`NewGame::keys_inside`). Chests are checks in every world
/// (`deal::pinned`), so no rule here asks it.
fn smalls() -> Value {
    let copies = [DungeonKeys::Singles, DungeonKeys::Rings, DungeonKeys::Mixed];
    let copies = any(copies.map(|keys| at(keys.at())).to_vec());
    all(vec![at(Setting::KeysOwnDungeon), copies])
}

/// When the options keep `dungeon`'s boss key inside it, where it has
/// one (`KeyModes::pinned`): with its small keys where it goes as they
/// do, or is set on a ring its dungeon doesn't deal, and by its own row
/// where it's shuffled.
fn boss(dungeon: zootr_ids::dungeon::Dungeon) -> Value {
    let shuffled = at(BossKeys::Shuffled.at());
    let own = all(vec![at(Setting::BossKeysOwnDungeon), shuffled]);
    match keys::boss_chest_with_smalls(&dungeon.area()) {
        true => smalls(),
        false => any(vec![all(vec![at(BossKeys::Rings.at()), smalls()]), own]),
    }
}

/// Each key copy a row keeps inside its own dungeon, by each name it
/// goes by: its dungeon, the options that pin it there (`when`), and for
/// a small key's how it comes (`form`), which names its dungeon's pool
/// of layouts.
pub(super) fn pins(names: &Namer) -> Result<Value> {
    let mut out = BTreeMap::new();
    for d in DUNGEONS {
        let (dungeon, small) = (area(&d.area())?, keys::ring(d));
        let single = json!({ "dungeon": dungeon, "when": smalls(), "form": "singles" });
        out.insert(names.item(&small)?, single);
        if let Some(ring) = ring_name(&small) {
            out.insert(
                ring,
                json!({ "dungeon": dungeon, "when": smalls(), "form": "rings" }),
            );
        }
        if d.boss_key() {
            let key = names.item(&keys::boss_copy(d))?;
            out.insert(key, json!({ "dungeon": dungeon, "when": boss(d) }));
        }
    }
    Ok(json!(out))
}

/// The layouts a world lays small keys by: the options it lays any with
/// (`when`, with a small key's own pin), the places past a boss door
/// (`past`), where no check is a spot for a key to wait at, and for each
/// dungeon a seed lays, the setting words its pools hold under (`needs`),
/// the places before its boss door and each pool, by how its keys come.
/// A layout has the checks its keys lie at, the rule of each place that
/// asks anything under it, and the boss door's at each age. Those take
/// the place of the counting rules' key needs there.
pub(super) fn table(
    cx: &Ctx,
    rules: &mut Rules,
    pools: &Pools,
    rooms: &RoomPlaces,
) -> Result<Value> {
    let named = |place| {
        let at = cx.w.places.iter().position(|p| p == place);
        Some(cx.names.place(at.filter(|i| cx.reach.places.contains(i))?))
    };
    let mut dungeons: BTreeMap<&str, serde_json::Map<String, Value>> = BTreeMap::new();
    for (form, pool) in pools.each() {
        for layout in pool {
            let checks = (layout.checks.iter())
                .map(|&hash| cx.names.location(hash))
                .collect::<Result<Vec<_>>>()?;
            let mut parts = BTreeMap::new();
            for (place, need) in &layout.parts {
                let rule = need.as_ref().map(|need| rules.rule(need, place.1));
                if let (Some(name), Some(rule)) = (named(place), rule)
                    && rule != Value::Bool(true)
                {
                    parts.insert(name, rule);
                }
            }
            let door: BTreeMap<String, Value> = (layout.door.iter())
                .map(|(era, need)| (era.to_string(), rules.rule(need, *era)))
                .collect();
            let dungeon = dungeons.entry(area(&layout.dungeon.area())?).or_default();
            let places: Vec<String> = layout.parts.iter().filter_map(|(p, _)| named(p)).collect();
            dungeon.entry("places").or_insert_with(|| json!(places));
            let needs: Vec<At> = needs(layout.dungeon).collect();
            dungeon.entry("needs").or_insert_with(|| json!(needs));
            let pool = dungeon.entry(form).or_insert_with(|| json!([]));
            let layout = json!({ "checks": checks, "parts": parts, "door": door });
            pool.as_array_mut().expect("a pool is a list").push(layout);
        }
    }
    let past = cx.w.places.iter().filter(|p| past_boss_door(rooms, &p.0));
    let past: Vec<String> = past.filter_map(named).collect();
    Ok(json!({ "when": at(Logic::Glitchless.at()), "past": past, "dungeons": dungeons }))
}

#[cfg(test)]
mod tests {
    use zootr_ids::keys::KeyModes;
    use zootr_ids::settings::{Settings, Words};

    use super::*;

    /// Whether `rule` holds by the setting words `on`, as a world reads
    /// them: a pick that waits on another option plays as what it waits by.
    fn held(rule: &Value, on: &Words) -> bool {
        let each = |key: &str| rule[key].as_array().into_iter().flatten();
        match rule["setting"].as_str() {
            Some(word) => on.contains(word),
            None if rule.get("all").is_some() => each("all").all(|r| held(r, on)),
            None => each("any").any(|r| held(r, on)),
        }
    }

    /// A copy's `when` holds under the options the app keeps it inside
    /// its dungeon by (`KeyModes::pinned`), and no others: however the
    /// small keys and the boss keys come, with each row on and off.
    #[test]
    fn a_pin_holds_where_the_app_keeps_its_copy_inside() {
        use {BossKeys as B, DungeonKeys as K};
        let smalls_come = [K::Vanilla, K::Start, K::Rings, K::Singles, K::Mixed];
        let bosses_come = [B::Vanilla, B::Start, B::Shuffled, B::Rings];
        let rows = [(false, false), (true, false), (false, true), (true, true)];
        let mut kept = [0, 0];
        for (keys, bosses) in smalls_come
            .iter()
            .flat_map(|k| bosses_come.map(|b| (*k, b)))
        {
            for (small_row, boss_row) in rows {
                let settings = Settings::from([
                    (Setting::Chests, true.into()),
                    (Setting::Keys, keys.into()),
                    (Setting::BossKeys, bosses.into()),
                    (Setting::KeysOwnDungeon, small_row.into()),
                    (Setting::BossKeysOwnDungeon, boss_row.into()),
                ]);
                let new_game = zootr_edits::start_edits::new_game(&settings).unwrap();
                let (modes, on) = (KeyModes::of(&new_game), &new_game.on);
                let with = format!("{keys:?} {bosses:?} {small_row} {boss_row}");
                for d in DUNGEONS {
                    let small = modes.pinned(&keys::ring(d)).is_some();
                    assert_eq!(held(&smalls(), on), small, "{d} small, {with}");
                    kept[0] += usize::from(small);
                    if d.boss_key() {
                        let boss_key = modes.pinned(&keys::boss_copy(d)).is_some();
                        assert_eq!(held(&boss(d), on), boss_key, "{d} boss, {with}");
                        kept[1] += usize::from(boss_key);
                    }
                }
            }
        }
        // Both ways round: some of each are kept inside, and some aren't.
        assert!(
            kept.iter().all(|&n| n > 0 && n < 80 * DUNGEONS.len()),
            "{kept:?}"
        );
    }
}

//! What each standing guard sees: a placed actor that sends Link away when
//! it finds him (its placement names a `PlayerDiscoveredEventName`) and
//! looks out through a line of sight of its own (`SecurityGuardParam`'s
//! `UseCustomLOS`). Hyrule Castle's garden guards are these. A guard on
//! rails walks a round, which Link times, so only those that stand count.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{ActorPack, Byml, Romfs};

use crate::checks::{GYAML, actors, bancs, hash_of, str_field};
use crate::known::field;
use crate::per_dump::PerDump;

/// A guard's line of sight in daylight, as `CustomLOSAreaParam` gives its
/// `Find`: Link is found inside it at once (`IsFindPlayerImmediate`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// How far either side of straight ahead, in degrees.
    pub angle: f32,
    /// How far out, measured flat, in m.
    pub reach: f32,
    /// How far over the guard's feet his eye is, in m.
    pub eye: f32,
    /// How far below his eye Link's feet must be to be found, in m: from
    /// `low` down to `deep`.
    pub low: f32,
    pub deep: f32,
}

/// How near a guard finds Link whichever way he looks, in m. No param
/// names it (the AI's `IsVeryClosePlayer`): play caught a child 2.7 m
/// behind a garden guard and not 3.1 m (2026-12-14).
pub const NEAR: f32 = 3.0;

impl Sight {
    /// Whether a guard standing at `at`, looking along `facing` (flat, unit
    /// length), finds Link standing at `link`, walls aside.
    pub fn finds(&self, at: [f32; 3], facing: [f32; 2], link: [f32; 3]) -> bool {
        let (dx, dz) = (link[0] - at[0], link[2] - at[2]);
        let flat = dx.hypot(dz);
        let below = at[1] + self.eye - link[1];
        let ahead = (dx * facing[0] + dz * facing[1]) / flat.max(f32::EPSILON);
        (self.low..=self.deep).contains(&below)
            && (flat < NEAR || flat <= self.reach && ahead >= self.angle.to_radians().cos())
    }
}

/// Each standing guard's sight, by placement hash.
pub fn sights(romfs: &Romfs) -> Result<HashMap<u64, Sight>> {
    static KEPT: PerDump<HashMap<u64, Sight>> = PerDump::new();
    KEPT.get(romfs, || read_sights(romfs))
}

fn read_sights(romfs: &Romfs) -> Result<HashMap<u64, Sight>> {
    let mut by_actor: HashMap<String, Option<Sight>> = HashMap::new();
    let mut out = HashMap::new();
    for (_, doc) in bancs(romfs)? {
        let doc = doc?;
        for a in actors(&doc.root)? {
            let (Some(hash), Some(actor)) = (hash_of(a), str_field(a, GYAML)) else {
                continue;
            };
            if !finds_link(a) || walks_a_round(a) {
                continue;
            }
            let sight = match by_actor.get(actor) {
                Some(s) => *s,
                None => {
                    let s = sight_of(romfs, actor)?;
                    by_actor.insert(actor.to_owned(), s);
                    s
                }
            };
            if let Some(s) = sight {
                out.insert(hash, s);
            }
        }
    }
    Ok(out)
}

/// Whether placement `a` sends Link away when it finds him.
fn finds_link(a: &Byml) -> bool {
    let dynamic = a.as_map().ok().and_then(|m| m.get(field::DYNAMIC.get()));
    dynamic.is_some_and(|d| str_field(d, field::PLAYER_DISCOVERED_EVENT_NAME.get()).is_some())
}

/// Whether placement `a` walks rails.
fn walks_a_round(a: &Byml) -> bool {
    let rails = a.as_map().ok().and_then(|m| m.get(field::RAILS.get()));
    rails
        .and_then(|r| r.as_array().ok())
        .is_some_and(|r| !r.is_empty())
}

/// Actor `actor`'s own line of sight, through its `GameParameterTable`.
fn sight_of(romfs: &Romfs, actor: &str) -> Result<Option<Sight>> {
    let pack = ActorPack::load(romfs, actor)?;
    let refer = |map: &ounce_formats::BymlMap, key: &str| -> Option<String> {
        let c = map.get(field::COMPONENTS.get())?.as_map().ok()?;
        Some(c.get(key)?.as_string().ok()?.to_string())
    };
    let Some(param) = pack.actor_param()? else {
        return Ok(None);
    };
    let Some(table) = refer(&param, field::GAME_PARAMETER_TABLE_REF.get()) else {
        return Ok(None);
    };
    let Some(table) = pack.resolve(&table)? else {
        return Ok(None);
    };
    let Some(guard) = refer(&table, field::SECURITY_GUARD_PARAM.get()) else {
        return Ok(None);
    };
    Ok(pack.resolve(&guard)?.as_ref().and_then(line_of_sight))
}

/// `SecurityGuardParam`'s custom line of sight, in daylight.
fn line_of_sight(param: &ounce_formats::BymlMap) -> Option<Sight> {
    let mode = param.get(field::ALERT_MODE.get())?;
    let on = |m: &Byml, k: &str| m.as_map().ok()?.get(k).cloned();
    if !on(mode, field::USE_CUSTOM_LOS.get())?.as_bool().ok()? {
        return None;
    }
    let num = |m: &Byml, k: &str| -> Option<f32> {
        let v = on(m, k)?;
        v.as_float()
            .ok()
            .or_else(|| v.as_int::<i32>().ok().map(|i| i as f32))
    };
    let area = on(mode, field::CUSTOM_LOS_AREA_PARAM.get())?;
    let find = on(&on(&area, field::LIGHT.get())?, field::FIND.get())?;
    let eye = on(mode, field::CUSTOM_LOS_BONE_OFFSET.get()).and_then(|o| num(&o, field::Y.get()));
    // The game's minimum and maximum are Link's height less the eye's:
    // he's found between `-deep` and `-low` under it.
    Some(Sight {
        angle: num(&find, field::ANGLE_IN_FRONT.get())?,
        reach: num(&find, field::HORIZONTAL_DISTANCE.get())?,
        eye: eye.unwrap_or(0.0),
        low: -num(&find, field::VERTICAL_MAX_DISTANCE.get()).unwrap_or(0.0),
        deep: -num(&find, field::VERTICAL_MIN_DISTANCE.get())?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANE: Sight = Sight {
        angle: 65.0,
        reach: 12.0,
        eye: 1.5,
        low: 1.0,
        deep: 4.0,
    };

    #[test]
    fn a_guard_finds_link_ahead_or_near_and_not_abeam_or_behind() {
        let (at, facing) = ([0.0, 0.0, 0.0], [0.0, 1.0]);
        assert!(LANE.finds(at, facing, [0.0, 0.0, 5.0]));
        assert!(LANE.finds(at, facing, [2.0, 0.0, 1.5]));
        assert!(!LANE.finds(at, facing, [3.5, 0.0, 0.5]));
        assert!(LANE.finds(at, facing, [2.0, 0.0, 0.5]));
        assert!(LANE.finds(at, facing, [0.0, 0.0, -2.7]));
        assert!(!LANE.finds(at, facing, [0.0, 0.0, -3.1]));
        assert!(!LANE.finds(at, facing, [0.0, 0.0, 12.5]));
    }

    #[test]
    fn a_guard_misses_link_on_a_ledge_over_him_or_far_under() {
        let (at, facing) = ([0.0, 0.0, 0.0], [0.0, 1.0]);
        assert!(LANE.finds(at, facing, [0.0, 0.5, 4.0]));
        assert!(!LANE.finds(at, facing, [0.0, 1.0, 4.0]));
        assert!(LANE.finds(at, facing, [0.0, -2.5, 4.0]));
        assert!(!LANE.finds(at, facing, [0.0, -3.0, 4.0]));
    }
}

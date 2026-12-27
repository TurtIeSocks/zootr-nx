//! The enemies no map places, who come out near Link: the Guays' flock, the
//! Leevers and the Stalchildren. None of them comes without their soul.

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::waits;
use crate::checks::{self, SCALE, placement, str_field, triple};
use crate::gamedata::Op;
use crate::known::ours::name;
use crate::known::{self, ActorName, AreaName, ItemName, MapName, actor, area, field, map};
use crate::placed::static_file;
use crate::settings::NewGame;
use crate::shows;

/// Where a flock of Guays comes from. Without these the flock's manager
/// makes none (live, 2026-12-27).
const ANCHORS: [&ActorName; 2] = [
    actor::GUAY_SPAWN_POS_ANCHOR,
    actor::GUAY_BOSS_SPAWN_POS_ANCHOR,
];

/// A map where enemies come out of the ground anywhere, and the zone that
/// keeps them in it.
struct Ground {
    soul: &'static ItemName,
    map: (&'static AreaName, &'static MapName),
    /// The zone's middle and size.
    at: [f32; 3],
    size: [f32; 3],
}

const fn ground(
    soul: &'static ItemName,
    map: (&'static AreaName, &'static MapName),
    at: [f32; 3],
    size: [f32; 3],
) -> Ground {
    Ground {
        soul,
        map,
        at,
        size,
    }
}

/// Wide enough for any of the maps, and as high as one.
const WHOLE: [f32; 3] = [4000.0, 1000.0, 4000.0];
/// The Colossus's sand and no higher, where its Guays fly.
const SAND: ([f32; 3], [f32; 3]) = ([0.0, 98.9, 0.0], [4000.0, 7.2, 4000.0]);
const MIDDLE: [f32; 3] = [0.0, 100.0, 0.0];

const GROUNDS: [Ground; 6] = [
    ground(
        name::SOUL_STALCHILD,
        (area::HYRULE_FIELD, map::HYRULE_FIELD_CHILD),
        MIDDLE,
        WHOLE,
    ),
    ground(
        name::SOUL_STALCHILD,
        (area::HYRULE_FIELD, map::HYRULE_FIELD_ADULT),
        MIDDLE,
        WHOLE,
    ),
    ground(
        name::SOUL_LEEVER,
        (area::DESERT_COLOSSUS, map::DESERT_COLOSSUS_CHILD),
        SAND.0,
        SAND.1,
    ),
    ground(
        name::SOUL_LEEVER,
        (area::DESERT_COLOSSUS, map::DESERT_COLOSSUS_ADULT),
        SAND.0,
        SAND.1,
    ),
    ground(
        name::SOUL_LEEVER,
        (area::HOUNTED_WASTELAND, map::HOUNTED_WASTELAND_CHILD),
        MIDDLE,
        WHOLE,
    ),
    ground(
        name::SOUL_LEEVER,
        (area::HOUNTED_WASTELAND, map::HOUNTED_WASTELAND_ADULT),
        MIDDLE,
        WHOLE,
    ),
];

/// The BoolExp that says `soul` is found.
fn found(soul: &ItemName) -> String {
    format!("Rando_SoulCalls_{soul}")
}

/// The BoolExps their places stand on.
pub fn exps(new_game: &NewGame) -> Vec<(String, Vec<Op>)> {
    let souls = [name::SOUL_GUAY, name::SOUL_LEEVER, name::SOUL_STALCHILD];
    (souls.into_iter().filter(|s| waits(new_game, s)))
        .map(|s| (found(s), shows::owned(s.get())))
        .collect()
}

/// Hold back those of the Banc `rel`, whose root is `root`. Whether it has
/// any.
pub fn place(rel: &str, root: &mut Byml, new_game: &NewGame) -> Result<bool> {
    let mut held = false;
    let Some(placed) = checks::actor_list(root)? else {
        return Ok(false);
    };
    if waits(new_game, name::SOUL_GUAY) {
        for a in placed.iter_mut() {
            let kind = str_field(a, checks::GYAML);
            if kind.is_some_and(|k| ANCHORS.iter().any(|a| a.get() == k)) {
                checks::gate(a, &found(name::SOUL_GUAY), false)?;
                held = true;
            }
        }
    }
    for g in &GROUNDS {
        if waits(new_game, g.soul) && rel == static_file(g.map.0, g.map.1) {
            placed.push(zone(g).with_context(|| format!("{}'s zone", g.map.1))?);
            held = true;
        }
    }
    Ok(held)
}

/// The zone over `g`, there until its soul is found. The Guays pass it.
fn zone(g: &Ground) -> Result<Byml> {
    let says = [
        (field::FORBIDDEN_ALL, false),
        (field::FORBIDDEN_EXCLUSION_GUAY, true),
        (field::FORBIDDEN_GENERATING_ENEMY, true),
        (field::FORBIDDEN_GENERATING_ENEMY_LEEVER_BIG, true),
    ];
    let says = Byml::from_iter(says.map(|(k, v)| (k.get(), Byml::Bool(v))));
    let mut zone = placement(
        actor::FORBID_AUTO_PLACEMENT_AREA_BOX.get(),
        known::hash(&format!("Rando_SoulZone_{}", g.map.1)),
        triple(g.at),
        triple([0.0; 3]),
        vec![(SCALE, triple(g.size)), (checks::DYNAMIC, says)],
    );
    checks::gate_eager(&mut zone, &found(g.soul), true)?;
    Ok(zone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::settings::{Setting, Words};

    /// Every anchor and every map of theirs is held, and with the setting off
    /// nothing is.
    #[test]
    fn what_no_map_places_waits_too() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let on = NewGame {
            on: Words::of([Setting::EnemySoulsSmall]),
            ..Default::default()
        };
        let mut maps = 0;
        for (rel, doc) in checks::bancs(&romfs).unwrap() {
            let mut root = doc.unwrap().root.clone();
            assert!(!place(&rel, &mut root, &NewGame::default()).unwrap());
            maps += usize::from(place(&rel, &mut root, &on).unwrap());
        }
        assert_eq!(maps, GROUNDS.len());
        assert_eq!(exps(&on).len(), 3);
        assert!(exps(&NewGame::default()).is_empty());
    }
}

//! Small-key doors by name: each door's chain locks, one each side of it
//! (or one alone), and the `lock:` word rules name it by.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::murmur3;

use super::DUNGEONS;
use crate::gamedata::GameData;
use crate::known::flag;
use crate::rules::rooms::LOCK;
use crate::settings::DungeonKeys;
use crate::tools::{self, Lock};
use crate::warp::Placement;

/// The Fire Temple's loop door, behind the entry hall's statue, by its
/// placement. The loop holds no key, so with the temple's keys in their
/// chests a first key spent there strands the rest: a new game opens it
/// then, as Ship does, and logic counts the key it saves ([`spent`]).
const FIRE_LOOP: oot_api::Placement = oot_api::Placement::FireTempleLoopDoor;

/// How near two chain locks stand to be one door's, in m: a door's two
/// stand 0 to 0.4 m apart, and the nearest two doors (the Water Temple's,
/// one over the other) 7.9 m.
const PAIR: f32 = 1.5;

/// The rule word for the small-key door `id`.
pub fn word(id: u64) -> String {
    format!("{LOCK}{id}")
}

/// Each small-key door among `placed`, by its id: the lower hash of its
/// chain locks, which are those within [`PAIR`] of another of its own.
/// Each lock's hash, by the door it's on.
pub fn doors(placed: &[Placement]) -> BTreeMap<u64, u64> {
    let mut locks: Vec<(u64, [f32; 3])> = (placed.iter())
        .filter(|p| tools::lock(&p.name) == Some(Lock::Small))
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect();
    locks.sort_by_key(|(h, _)| *h);
    let near = |a: [f32; 3], b: [f32; 3]| {
        let d: f32 = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum();
        d.sqrt() < PAIR
    };
    let mut door: BTreeMap<u64, u64> = BTreeMap::new();
    for (i, &(h, at)) in locks.iter().enumerate() {
        // The lowest lock it stands by is listed first, its door named.
        let id = (locks[..i].iter())
            .find(|(_, other)| near(*other, at))
            .map_or(h, |(other, _)| door[other]);
        door.insert(h, id);
    }
    door
}

/// The Bool the game sets as the chain-locked door `door`, by placement,
/// first opens: the member of [`flag::IS_CHAIN_LOCK_DOOR_OPEN`] keyed by
/// it. The game knows it only by its hash.
pub fn open_flag(gd: &GameData, door: u64) -> Result<u32> {
    let doors = gd.members(murmur3(flag::IS_CHAIN_LOCK_DOOR_OPEN.get().as_bytes()))?;
    let key = murmur3(door.to_string().as_bytes());
    let found = doors.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    found.with_context(|| format!("door {door} has no open flag"))
}

/// The doors a new game under `keys` opens: the Fire Temple's loop door
/// with its keys in their chests and `chests` shuffled. Behind the entry
/// hall's Hammer statue, it takes a key the loop doesn't give back, which
/// strands the rest only when the Megaton Hammer can come from outside.
pub fn opened(gd: &GameData, keys: DungeonKeys, chests: bool) -> Result<Vec<String>> {
    match keys == DungeonKeys::Vanilla && chests {
        true => Ok(vec![format!(
            "#{:08x}=true",
            open_flag(gd, FIRE_LOOP.hash())?
        )]),
        false => Ok(Vec::new()),
    }
}

/// The keys dungeon `n` counts as spent before Link finds one where a new
/// game opens its door ([`opened`]): the Fire Temple's one.
pub fn spent(n: usize) -> u32 {
    u32::from(DUNGEONS[n - 1].name == flag::FIRE_TEMPLE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::actor;
    use crate::warp::Pose;

    fn lock(hash: u64, at: [f32; 3]) -> Placement {
        Placement {
            name: actor::OBJ_DOOR_CHAIN_LOCK_A_01.get().into(),
            hash: Some(hash),
            label: None,
            pose: Pose {
                at,
                rotate: [0.0; 3],
                scale: [1.0; 3],
            },
            presence: None,
        }
    }

    /// A door's two locks share the lower hash; a door one over another
    /// is its own; a lone lock names its door by its own hash; a boss
    /// door's lock is none.
    #[test]
    fn a_door_is_named_by_its_lower_lock() {
        needs_names!();
        let mut boss = lock(1, [0.0; 3]);
        boss.name = actor::OBJ_DOOR_CHAIN_LOCK_A_02.get().into();
        let placed = [
            lock(9, [0.0, 100.0, 0.3]),
            lock(5, [0.0, 100.0, 0.0]),
            lock(7, [0.0, 107.9, 0.0]),
            lock(3, [40.0, 100.0, 0.0]),
            boss,
        ];
        let doors = doors(&placed);
        assert_eq!(doors, BTreeMap::from([(3, 3), (5, 5), (7, 7), (9, 5)]));
        assert_eq!(word(5), "lock:5");
    }

    /// With keys in their chests and chests shuffled a new game opens the
    /// Fire Temple's loop door by the flag the game sets as it opens, and
    /// in no other case.
    #[test]
    fn vanilla_keys_open_the_fire_loop_door() {
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let flag = open_flag(&gd, FIRE_LOOP.hash()).unwrap();
        let edit = format!("#{flag:08x}=true");
        assert_eq!(opened(&gd, DungeonKeys::Vanilla, true).unwrap(), [edit]);
        assert!(opened(&gd, DungeonKeys::Vanilla, false).unwrap().is_empty());
        for keys in [
            DungeonKeys::Start,
            DungeonKeys::Rings,
            DungeonKeys::Singles,
            DungeonKeys::Mixed,
        ] {
            assert!(opened(&gd, keys, true).unwrap().is_empty(), "{keys:?}");
        }
    }

    use std::collections::BTreeSet;

    use crate::keys::DUNGEONS;
    use crate::rules::{Book, Expr};

    /// The small-key doors no rule names yet, by dungeon: derive finds no
    /// link across each and no check behind it.
    const UNNAMED: &[(&str, u64)] = &[
        // Water's derive is level-blind until the Water levels PR.
        (
            "WaterTemple",
            oot_api::Placement::WaterTempleLowerChainLock.hash(),
        ),
        (
            "WaterTemple",
            oot_api::Placement::WaterTempleUpperChainLock.hash(),
        ),
    ];

    /// The `lock:` ids `expr` names.
    fn ids(expr: &Expr, out: &mut BTreeSet<u64>) {
        match expr {
            Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().for_each(|e| ids(e, out)),
            Expr::Word(w) => out.extend(w.strip_prefix(LOCK).and_then(|id| id.parse::<u64>().ok())),
        }
    }

    /// Each dungeon with keys names its small-key doors: the `lock:` ids
    /// its rooms' rules name (yours over derived, as logic loads them) are
    /// the doors its maps place, as many as its keys, 39 in all.
    #[test]
    fn each_dungeon_names_every_small_key_door() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let mut all = 0;
        // Every dungeon's, at once: one fix often names doors in several.
        let mut wrong = vec![];
        for d in &DUNGEONS {
            let area = d.name.get();
            let placed = crate::warp::placements_in(&romfs, area).unwrap();
            let doors: BTreeSet<u64> = doors(&placed).into_values().collect();
            assert_eq!(
                doors.len(),
                d.keys as usize,
                "{area}: its doors and its keys"
            );
            let mut named = BTreeSet::new();
            for r in book.rooms.iter().filter(|r| r.node == area) {
                let f = &r.file;
                let exprs = (f.link.iter().map(|e| &e.expr))
                    .chain(f.check.iter().map(|e| &e.expr))
                    .chain(f.flag.iter().map(|e| &e.expr))
                    .chain(f.rupee.iter().map(|e| &e.expr))
                    .chain(f.level.iter().map(|e| &e.expr));
                exprs.for_each(|e| ids(e, &mut named));
            }
            let unnamed: Vec<u64> = (UNNAMED.iter())
                .filter(|(a, _)| *a == area)
                .map(|(_, id)| *id)
                .collect();
            let stray: Vec<_> = named.difference(&doors).collect();
            let missing: Vec<_> = (doors.difference(&named))
                .filter(|id| !unnamed.contains(id))
                .collect();
            let stale: Vec<_> = unnamed.iter().filter(|id| named.contains(id)).collect();
            for (what, ids) in [
                ("no such door", stray),
                ("no rule names door", missing),
                ("named now, off the list", stale),
            ] {
                if !ids.is_empty() {
                    wrong.push(format!("{area}: {what} {ids:?}"));
                }
            }
            all += doors.len();
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert_eq!(all, 39);
    }
}

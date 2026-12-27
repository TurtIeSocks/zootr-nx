//! Small-key doors by name: each door's chain locks, one each side of it
//! (or one alone), and the `lock:` word rules name it by.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_formats::vec3::dist;

use crate::dungeon::Dungeon;
use crate::gamedata::GameData;
use crate::keys::KeyModes;
use crate::known::flag;
use crate::placed::Placement;
use crate::rules::rooms::LOCK;
use crate::settings::DungeonKeys;
use crate::tools::{self, Lock};

/// The Fire Temple's loop door, behind the entry hall's statue, by its
/// placement. The loop holds no key, so with the temple's keys inside it
/// a first key spent there strands the rest: a new game opens it then
/// ([`opens`]), as Ship does with them in their chests.
const FIRE_LOOP: oot_api::Placement = oot_api::Placement::FireTempleLoopDoor;

/// The loop door's id, as rules name it ([`word`]).
const FIRE_LOOP_LOCK: oot_api::Placement = oot_api::Placement::FireTempleLoopDoorLock;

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
    let mut door: BTreeMap<u64, u64> = BTreeMap::new();
    for (i, &(h, at)) in locks.iter().enumerate() {
        // The lowest lock it stands by is listed first, its door named.
        let id = (locks[..i].iter())
            .find(|(_, other)| dist(*other, at) < PAIR)
            .map_or(h, |(other, _)| door[other]);
        door.insert(h, id);
    }
    door
}

/// The Bool the game sets as the chain-locked door `door`, by placement,
/// first opens: the member of [`flag::IS_CHAIN_LOCK_DOOR_OPEN`] keyed by
/// it. The game knows it only by its hash.
pub fn open_flag(gd: &GameData, door: u64) -> Result<u32> {
    let doors = gd.members(murmur3(flag::IS_CHAIN_LOCK_DOOR_OPEN))?;
    let key = murmur3(door.to_string());
    let found = doors.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    found.with_context(|| format!("door {door} has no open flag"))
}

/// Whether a new game under `keys` opens the Fire Temple's loop door:
/// with its keys in their chests and `chests` shuffled, or kept inside it
/// one at a time. Behind the entry hall's Hammer statue, it takes a key
/// the loop doesn't give back, which strands the rest only when the
/// Megaton Hammer can come from outside.
pub fn opens(keys: &KeyModes, chests: bool) -> bool {
    (keys.setting() == DungeonKeys::Vanilla && chests) || unlocked(keys).is_some()
}

/// The doors a new game opens ([`opens`]), as its edits.
pub fn opened(gd: &GameData, keys: &KeyModes, chests: bool) -> Result<Vec<String>> {
    match opens(keys, chests) {
        true => Ok(vec![format!(
            "#{:08x}=true",
            open_flag(gd, FIRE_LOOP.hash())?
        )]),
        false => Ok(Vec::new()),
    }
}

/// The door the key calculator finds open, by its id ([`word`]): the
/// Fire Temple's loop door, where a new game opens it for keys kept
/// inside one at a time. With keys in their chests the count rules
/// allow for the door instead ([`spent`]).
pub fn unlocked(keys: &KeyModes) -> Option<u64> {
    (keys.singles_inside(Dungeon::FireTemple)).then(|| FIRE_LOOP_LOCK.hash())
}

/// The keys `dungeon` counts as spent before Link finds one where a new
/// game opens its door with its keys in their chests ([`opens`]): the
/// Fire Temple's one.
pub fn spent(dungeon: Dungeon) -> u32 {
    u32::from(dungeon == Dungeon::FireTemple)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::actor;
    use crate::placed::Pose;
    use crate::settings::KeyRings;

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
    /// Fire Temple's loop door by the flag the game sets as it opens. So
    /// does one that keeps the temple's keys inside it one at a time, and
    /// the calculator finds that door open. No other case opens it.
    #[test]
    fn keys_inside_the_fire_temple_open_its_loop_door() {
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let flag = open_flag(&gd, FIRE_LOOP.hash()).unwrap();
        let edit = format!("#{flag:08x}=true");
        let vanilla = KeyModes::fixed(DungeonKeys::Vanilla);
        assert_eq!(opened(&gd, &vanilla, true).unwrap(), [edit.as_str()]);
        assert!(opened(&gd, &vanilla, false).unwrap().is_empty());
        assert_eq!(unlocked(&vanilla), None);
        for keys in [
            KeyModes::fixed(DungeonKeys::Start),
            KeyModes::ringed(),
            KeyModes::fixed(DungeonKeys::Anywhere),
        ] {
            assert!(opened(&gd, &keys, true).unwrap().is_empty(), "{keys:?}");
        }
        let inside = |rings| KeyModes::roll(DungeonKeys::OwnDungeon, rings, 0);
        let rings = inside(KeyRings::On);
        assert!(!opens(&rings, true) && unlocked(&rings).is_none());
        let singles = inside(KeyRings::Off);
        assert_eq!(opened(&gd, &singles, true).unwrap(), [edit.as_str()]);
        assert_eq!(unlocked(&singles), Some(FIRE_LOOP_LOCK.hash()));
    }

    /// The loop door's id is that of the chain locks on it: the lock
    /// nearest the door, among the Fire Temple's.
    #[test]
    fn the_loop_doors_id_is_its_locks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let placed = Map::open(&romfs, Dungeon::FireTemple.name())
            .unwrap()
            .placements();
        let door = (placed.iter())
            .find(|p| p.hash == Some(FIRE_LOOP.hash()))
            .unwrap();
        let ids = doors(&placed);
        let near = |p: &&Placement| dist(p.pose.at, door.pose.at);
        let lock = (placed.iter())
            .filter(|p| p.hash.is_some_and(|h| ids.contains_key(&h)))
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .unwrap();
        assert_eq!(ids[&lock.hash.unwrap()], FIRE_LOOP_LOCK.hash());
    }

    use std::collections::BTreeSet;

    use crate::keys::DUNGEONS;
    use crate::placed::Map;
    use crate::rules::{Book, Expr};

    /// The small-key doors no rule names yet, by dungeon: derive finds no
    /// link across each and no check behind it.
    const UNNAMED: &[(&str, u64)] = &[];

    /// The `lock:` ids `expr` names.
    fn ids(expr: &Expr) -> impl Iterator<Item = u64> {
        (expr.words()).filter_map(|w| w.strip_prefix(LOCK)?.parse().ok())
    }

    /// Each dungeon with keys names its small-key doors: the `lock:` ids
    /// its rooms' rules name (yours over derived, as logic loads them) are
    /// the doors its maps place, as many as its keys, 39 in all.
    #[test]
    fn each_dungeon_names_every_small_key_door() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap();
        let mut all = 0;
        // Every dungeon's, at once: one fix often names doors in several.
        let mut wrong = vec![];
        for d in DUNGEONS {
            let area = d.name();
            let placed = Map::open(&romfs, area).unwrap().placements();
            let doors: BTreeSet<u64> = doors(&placed).into_values().collect();
            assert_eq!(
                doors.len(),
                d.keys() as usize,
                "{area}: its doors and its keys"
            );
            let mut named = BTreeSet::new();
            for r in book.rooms.iter().filter(|r| r.node == area) {
                named.extend(r.file.rules().flat_map(|(e, ..)| ids(e)));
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

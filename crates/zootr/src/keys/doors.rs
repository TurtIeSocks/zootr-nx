//! Small-key doors by name: each door's chain locks, one each side of it
//! (or one alone), and the `lock:` word rules name it by.

use std::collections::BTreeMap;

use crate::rules::rooms::LOCK;
use crate::tools::{self, Lock};
use crate::warp::Placement;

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
}

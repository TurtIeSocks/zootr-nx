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

    use std::collections::BTreeSet;

    use crate::keys::DUNGEONS;
    use crate::rules::{Book, Expr};

    /// The small-key doors no rule names yet, by dungeon: derive finds no
    /// link across each and no check behind it.
    const UNNAMED: &[(&str, u64)] = &[
        // Both doors' locks number one room each, the west door's the
        // cell's and the east door's the main hall's, so the room's
        // floor runs through the door.
        ("BottomOfTheWell", 3319209815529016108),
        ("BottomOfTheWell", 6473379215105332547),
        ("ForestTemple", 1606015627706811120),
        ("FireTemple", 724416859636160277),
        ("FireTemple", 3614902084320549987),
        ("FireTemple", 4570572956140385418),
        ("FireTemple", 14513911094637899073),
        // Water's derive is level-blind until the Water levels PR.
        ("WaterTemple", 2038425833565516354),
        ("WaterTemple", 2575464487536116969),
        ("WaterTemple", 2619204632418175456),
        ("WaterTemple", 8668424997716871402),
        ("ShadowTemple", 5488250920106304897),
        // Two of the maze's nine, which the door arcs don't reach (not
        // traced yet).
        ("GerudoTrainingGround", 16032980200030652239),
        ("GerudoTrainingGround", 16716979847497849479),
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
                    .chain(f.rupee.iter().map(|e| &e.expr));
                exprs.for_each(|e| ids(e, &mut named));
            }
            let stray: Vec<_> = named.difference(&doors).collect();
            assert!(stray.is_empty(), "{area}: no such door {stray:?}");
            let unnamed: Vec<u64> = (UNNAMED.iter())
                .filter(|(a, _)| *a == area)
                .map(|(_, id)| *id)
                .collect();
            let missing: Vec<_> = (doors.difference(&named))
                .filter(|id| !unnamed.contains(id))
                .collect();
            assert!(missing.is_empty(), "{area}: no rule names door {missing:?}");
            let stale: Vec<_> = unnamed.iter().filter(|id| named.contains(id)).collect();
            assert!(
                stale.is_empty(),
                "{area}: named now, off the list: {stale:?}"
            );
            all += doors.len();
        }
        assert_eq!(all, 39);
    }
}

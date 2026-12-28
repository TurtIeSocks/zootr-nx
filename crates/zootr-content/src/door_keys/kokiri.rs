//! The Kokiri's houses. The child's stand open: each shows a leaf swung wide
//! that nothing turns. The adult's have doors until the Forest Temple is
//! done, then the same leaves, and Link's own shows one once his door has
//! had its scene. With the doors locked, each house has its door at all
//! times, hung shut in its frame.

use anyhow::{Context, Result};
use oot_api::{Holds, Placement};
use ounce_formats::Byml;
use ounce_formats::vec3::dist;

use crate::checks::{self, GYAML, PRESENCE, ROTATE, TRANSLATE, hash_of, str_field, take_out};
use crate::known::{ActorName, actor};
use crate::placed::{Placement as Placed, Pose, pose_of};

/// The door of the adult's houses, which every house gets.
pub(super) const DOOR: &ActorName = actor::OBJ_KOKIRI_DOOR_A_03;

/// The open leaves that become doors.
const LEAVES: [Placement; 7] = [
    Placement::KFLinksHouseChildDoor,
    Placement::KFLinksHouseAdultDoor,
    Placement::KFMidosHouseChildDoor,
    Placement::KFKokiriShopChildDoor,
    Placement::KFSariasHouseChildDoor,
    Placement::KFKnowItAllBrothersHouseChildDoor,
    Placement::KFTwinsHouseChildDoor,
];

/// The adult's doors, which go once the Forest Temple is done.
const DOORS: [Placement; 5] = [
    Placement::KFMidosHouseAdultDoor,
    Placement::KFKokiriShopAdultDoor,
    Placement::KFSariasHouseAdultDoor,
    Placement::KFKnowItAllBrothersHouseAdultDoor,
    Placement::KFTwinsHouseAdultDoor,
];

/// The open leaves that take their places.
const AFTER: [Placement; 5] = [
    Placement::KFMidosHouseAdultOpenDoor,
    Placement::KFKokiriShopAdultOpenDoor,
    Placement::KFSariasHouseAdultOpenDoor,
    Placement::KFKnowItAllBrothersHouseAdultOpenDoor,
    Placement::KFTwinsHouseAdultOpenDoor,
];

/// What stands where a house's shut door does: its frame, or the door Link's
/// house has for its scene, whose frame is in the map's other half.
const FRAMES: [&ActorName; 2] = [
    actor::OBJ_KOKIRI_DOOR_PILLAR_A_01,
    actor::OBJ_KOKIRI_DOOR_A_01,
];

/// How far a leaf may stand from its frame, in m: the furthest is 0.13.
const NEAR: f32 = 0.5;

/// The frame a leaf at `at` hangs in.
fn frame(frames: &[Pose], at: [f32; 3]) -> Option<&Pose> {
    frames.iter().find(|f| dist(f.at, at) < NEAR)
}

fn is_frame(kind: &str) -> bool {
    FRAMES.iter().any(|f| *f == kind)
}

/// Shuts each open leaf among `doors`, in its frame among `placed`.
pub(super) fn shut(doors: &mut [Placed], placed: &[Placed]) {
    let frames: Vec<Pose> = (placed.iter().filter(|p| is_frame(&p.name)))
        .map(|p| p.pose)
        .collect();
    for door in doors {
        if door.hash.is_some_and(|h| LEAVES.holds(h))
            && let Some(frame) = frame(&frames, door.pose.at)
        {
            door.pose = *frame;
        }
    }
}

/// Hangs a door for good in each house of `root`, half of a map. Returns
/// whether it has any.
pub(super) fn hang(root: &mut Byml) -> Result<bool> {
    let frames: Vec<Pose> = (checks::actors(root)?.iter())
        .filter(|a| str_field(a, GYAML).is_some_and(is_frame))
        .map(pose_of)
        .collect();
    let mut changed = false;
    for door in checks::actors_mut(root)? {
        let Some(hash) = hash_of(door) else { continue };
        if LEAVES.holds(hash) {
            let at = pose_of(door).at;
            let frame = frame(&frames, at).with_context(|| format!("{hash} hangs in no frame"))?;
            let map = door.as_mut_map()?;
            map.insert(GYAML.into(), Byml::String(DOOR.get().into()));
            map.insert(TRANSLATE.into(), checks::triple(frame.at));
            map.insert(ROTATE.into(), checks::triple(frame.rotate));
        } else if DOORS.holds(hash) {
            door.as_mut_map()?.remove(PRESENCE);
        } else if AFTER.holds(hash) {
            take_out(door)?;
        } else {
            continue;
        }
        changed = true;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::game::dev_dump;

    /// Derive walls off the doorway, so it reads a leaf where its door hangs.
    #[test]
    fn a_leaf_is_read_shut_in_its_own_frame() {
        let at = |name: &str, hash, x, yaw| Placed {
            name: name.into(),
            hash,
            label: None,
            pose: Pose {
                at: [x, 0.0, 0.0],
                rotate: [0.0, yaw, 0.0],
                scale: [1.0; 3],
            },
            presence: None,
        };
        let frame = FRAMES[0].get();
        let placed = [at(frame, None, 9.0, 1.0), at(frame, None, 0.1, 2.0)];
        let mut doors = [LEAVES[0], DOORS[0]].map(|p| at("", Some(p.hash()), 0.0, 3.0));
        shut(&mut doors, &placed);
        assert_eq!(doors[0].pose, placed[1].pose);
        assert_eq!(doors[1].pose.rotate[1], 3.0);
    }

    /// Both ages' houses get the same doors in the same frames, there at all
    /// times, and no leaf is left open.
    #[test]
    fn every_house_has_its_door_shut_at_both_ages() {
        let Some(romfs) = dev_dump() else { return };
        let mut hung: BTreeMap<u64, [f32; 3]> = BTreeMap::new();
        let mut gone = 0;
        for rel in checks::banc_files(&romfs).unwrap() {
            let mut root = checks::load_banc(&romfs, &rel).unwrap().root;
            let changed = hang(&mut root).unwrap();
            assert!(!changed || rel.contains("KokiriForest"), "{rel}");
            for a in checks::actors(&root).unwrap() {
                let hash = hash_of(a).unwrap();
                if LEAVES.holds(hash) || DOORS.holds(hash) {
                    assert_eq!(str_field(a, GYAML), Some(DOOR.get()), "{hash}");
                    assert!(!a.as_map().unwrap().contains_key(PRESENCE), "{hash}");
                    hung.insert(hash, pose_of(a).at);
                }
                gone += usize::from(AFTER.holds(hash));
            }
        }
        assert_eq!(gone, AFTER.len());
        assert_eq!(hung.len(), LEAVES.len() + DOORS.len());
        for at in hung.values() {
            let pair = hung.values().filter(|b| dist(**b, *at) < 0.1).count();
            assert_eq!(pair, 2, "{at:?}");
        }
    }
}

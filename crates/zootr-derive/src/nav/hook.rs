//! A hookshot target as a pull reads it: which placements are targets, the
//! point each is aimed at, the faces its tip sticks in, and how far a hand
//! stands from them. Derive's pulls, its silver rupees and the map's
//! hookshot reach all read it.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use oot_api::Ability;
use ounce_formats::murmur3;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use crate::nav::kinds::seen;
use zootr_game::actors::ENEMY;
use zootr_game::known::actor;
use zootr_game::placed::{Placement, Pose};
use zootr_logic::rules::Book;
use zootr_logic::shape::{Face, cached, center, distance, hook_faces};

/// What a Scarecrow Marker's kind asks: Pierre stands on the marker
/// once the Scarecrow's Song calls him. The hook that reaches him is the
/// target's own word, by distance.
pub const PIERRE: Ability = Ability::ScarecrowsSong;
/// How far over his marker the hookshot strikes Pierre, in m: the middle
/// of his body, among the capsules his pack's shape marks to stick the
/// hookshot (body 1.15 m up, crossbar 1.32, head 1.75). Aimed
/// at the marker, a pull from below clips the ledge he stands on.
pub const PIERRE_BODY: f32 = 1.15;

/// Whether a placement's kind in `book` is a scarecrow marker, where
/// [`PIERRE`] calls him.
pub fn pierre(book: &Book) -> impl Fn(&Placement) -> bool {
    let kinds: HashSet<u32> = (book.kinds.iter())
        .filter(|k| k.needs == PIERRE.word())
        .map(|k| k.hash)
        .collect();
    move |p| kinds.contains(&murmur3(&p.name))
}

/// A placement a hook's tip sticks in, as a pull reads it.
pub struct Target<'p> {
    pub placement: &'p Placement,
    /// Where a pull to it is aimed: the center of what it sticks in, or
    /// Pierre's body over his marker.
    pub at: [f32; 3],
    /// What the tip sticks in, in the frame `placement`'s pose places.
    pub faces: Vec<Face>,
}

/// Every placement in `placed` a hook's tip sticks in, whatever its name:
/// a target, a chest, a scarecrow, a floating platform. `pierre` picks the
/// scarecrow markers, where the hook strikes Pierre's own body. Enemies
/// stick it too, but the hook hurts them rather than pulling Link, and
/// what Link can't see or touch (a cutscene's actors) is no target. The
/// pillar, post, mount or wall niche a target is fixed to goes by a
/// target's name but sticks nothing: the target on it is a placement of
/// its own.
pub fn targets<'p>(
    romfs: &Romfs,
    placed: &'p [Placement],
    pierre: impl Fn(&Placement) -> bool,
) -> Result<Vec<Target<'p>>> {
    let mut bodies = HashMap::new();
    let mut out = vec![];
    for p in placed {
        // Pierre waits on each marker until the song calls him: the marker
        // stands for him.
        let called = p.name == **actor::NPC_PIERRE_CALL_OCARINA;
        if called || p.name.starts_with(ENEMY) || !seen(&p.name) {
            continue;
        }
        let pierre = pierre(p);
        let (at, body) = aim(p, pierre);
        let faces = cached(&mut bodies, body, || hook_faces(romfs, body))?;
        if faces.is_empty() && !pierre {
            continue;
        }
        // A chest stands on its origin, a floating platform's sticky side
        // 1.5 m off it.
        let at = match pierre {
            true => at,
            false => center(faces, &p.pose).unwrap_or(at),
        };
        out.push(Target {
            placement: p,
            at,
            faces: faces.clone(),
        });
    }
    Ok(out)
}

/// Where a pull to `p` is aimed, and the actor whose body its tip sticks
/// in. Pierre (`pierre`: the marker's kind needs [`PIERRE`]) is struck in
/// his own body, standing on the marker.
fn aim(p: &Placement, pierre: bool) -> ([f32; 3], &str) {
    let [x, y, z] = p.pose.at;
    match pierre {
        true => ([x, y + PIERRE_BODY, z], actor::NPC_PIERRE.get()),
        false => (p.pose.at, p.name.as_str()),
    }
}

/// How far `hand` stands from the nearest of `faces` placed by `pose`, or
/// from `at` for a target with none.
pub fn far(faces: &[Face], pose: &Pose, at: [f32; 3], hand: [f32; 3]) -> f32 {
    distance(faces, pose, hand).unwrap_or_else(|| dist(hand, at))
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use zootr_game::known::{ActorName, MapName, actor, map};
    use zootr_game::placed::placements_in;

    /// The targets in `map` as `check` reads them, Pierre's markers known
    /// by their kind, as derive and the map know them.
    fn targets_in(map: &MapName, check: impl FnOnce(&[Target])) {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let placed = placements_in(&romfs, map.get()).unwrap();
        check(&targets(&romfs, &placed, pierre(&book)).unwrap());
    }

    fn count(targets: &[Target], name: &ActorName) -> usize {
        (targets.iter())
            .filter(|t| t.placement.name == name.get())
            .count()
    }

    /// A chest sticks the tip by its collision's hulls, whatever its name
    /// says, and is aimed at their middle, over its origin. Pierre, placed
    /// on his marker until the song calls him, is the marker's target, not
    /// a second one.
    #[test]
    fn a_chest_is_a_target_and_pierre_is_one() {
        targets_in(map::SACRED_FOREST_MEADOW_ADULT, |targets| {
            let chest = (targets.iter())
                .find(|t| t.placement.hash == Some(Check::SFMNearFTGrottoChest.hash()))
                .expect("the meadow's chest");
            assert_eq!(chest.placement.name, actor::OBJ_T_BOX_A_01.get());
            let over = chest.at[1] - chest.placement.pose.at[1];
            assert!(over > 0.1, "aimed {over} m over its origin");
            assert_eq!(count(targets, actor::NPC_PIERRE_CALL_OCARINA), 0);
            assert_eq!(count(targets, actor::OBJ_SCARECROW_MARKER_B_00), 1);
        });
    }

    /// The Water Temple's target pillars go by a target's name but stick
    /// nothing: the targets on them do, one on each.
    #[test]
    fn a_pillar_is_no_target_but_the_target_on_it_is() {
        targets_in(map::WATER_TEMPLE, |targets| {
            assert_eq!(
                count(targets, actor::OBJ_WATER_TEMPLE_HOOK_SHOT_TARGET_A_02),
                0
            );
            assert_eq!(
                count(targets, actor::OBJ_WATER_TEMPLE_HOOK_SHOT_TARGET_C_01),
                12
            );
        });
    }
}

//! Where a warp beside a placed actor puts Link: in front of it, by its
//! placement in the map's banc files.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use anyhow::{Result, ensure};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use crate::known::{ActorName, MapName, actor};
use crate::placed::{Placement, Pose, placements};

/// How far from the actor, and above where it stands, Link lands.
pub const AHEAD: f32 = 2.0;
pub const LIFT: f32 = 0.5;

crate::worded! {
    /// Which side of the actor Link lands on, by its facing.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        PartialEq,
        Eq,
        Hash,
        Serialize,
        Deserialize,
        schemars::JsonSchema,
    )]
    #[cfg_attr(feature = "specta", derive(specta::Type))]
    #[serde(rename_all = "lowercase")]
    #[schemars(description = "Which side of the actor Link lands on, as it faces.")]
    pub enum Side {
        #[default]
        Front = "front";
        Back = "back";
        Left = "left";
        Right = "right";
    }
}

/// `actor`'s placement in `map`, refusing one `map` doesn't place and
/// naming the maps that do.
pub fn placed<'a>(
    found: &'a BTreeMap<MapName, Placement>,
    map: &MapName,
    actor: &str,
) -> Result<&'a Placement> {
    ensure!(
        !found.is_empty(),
        "{actor} isn't placed in any map. `zootr probe actors` lists placed actors"
    );
    found.get(map).ok_or_else(|| {
        let maps: Vec<_> = found.keys().map(|m| m.get()).collect();
        anyhow::anyhow!(
            "{actor} isn't placed in {map}. Maps that place it: {}",
            maps.join(", ")
        )
    })
}

/// The spot `AHEAD` from `pose` on `side`, and `LIFT` above it. Its
/// forward is local `+Z` turned by its angles, X then Y then Z, flattened
/// to the ground. The game turns the other way from the textbook: a
/// quarter turn about `+Y` swings `+Z` to `-X` (chests turned that way
/// open only from there, on the bridge target). Left is a quarter turn from it, right handed with `+Y`
/// up. One facing straight up or down lands on the spot itself.
pub fn landing(pose: &Pose, side: Side) -> [f32; 3] {
    landing_at(pose, side, AHEAD)
}

/// [`landing`], `ahead` from `pose` instead of `AHEAD`.
pub fn landing_at(pose: &Pose, side: Side, ahead: f32) -> [f32; 3] {
    let [x, y, z] = pose.rotate;
    let (sx, cx) = x.sin_cos();
    let (sy, cy) = y.sin_cos();
    let (sz, cz) = z.sin_cos();
    let (fx, fz) = (sx * sz - cx * sy * cz, cx * cy);
    let flat = fx.hypot(fz);
    let (ux, uz) = if flat < 1e-3 {
        (0.0, 0.0)
    } else {
        (fx / flat * ahead, fz / flat * ahead)
    };
    let (dx, dz) = match side {
        Side::Front => (ux, uz),
        Side::Back => (-ux, -uz),
        Side::Left => (uz, -ux),
        Side::Right => (-uz, ux),
    };
    let [px, py, pz] = pose.at;
    [px + dx, py + LIFT, pz + dz]
}

/// Actors whose model turns the other way round from the rest, the
/// textbook way: the chests. Of the big ones, 10 of the 11 the other
/// machine's sweep opened stood Link there, and the boss key chest (`A_03`)
/// opened 2 times in 17 left unturned. The small ones open from the back
/// too, which hid it at a quarter turn: 102 degrees off, the unturned front
/// showed no "Open" and this one did (Hyrule Field's stone bridge, other
/// machine, 2026-12-30).
///
/// And the signs: of Kokiri Forest's 16, each showed Link its writing, its
/// edge or its bare back just as this turn has it (other machine,
/// 2026-12-30). A sign gives from any side, but Navi says there's no
/// writing on the wrong one.
fn mirrored(actor: &str) -> bool {
    let actor = crate::checks::host(actor);
    CHESTS
        .iter()
        .any(|chest| actor.contains(chest.trim_start_matches("Obj_")))
        || SIGNS.iter().any(|sign| **sign == *actor)
}

/// The chests seen to stand [`mirrored`].
const CHESTS: [&ActorName; 3] = [
    actor::OBJ_T_BOX_A_01,
    actor::OBJ_T_BOX_A_02,
    actor::OBJ_T_BOX_A_03,
];

/// The signs seen to stand [`mirrored`].
const SIGNS: [&ActorName; 9] = [
    actor::OBJ_GUIDE_POST_A_01,
    actor::OBJ_GUIDE_POST_A_02,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_01,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_02,
    actor::OBJ_KOKIRI_SIGNBOARD_A_01,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_02,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_03,
    actor::OBJ_KOKIRI_SIGNBOARD_GUIDE_ACTION_A_04,
    actor::OBJ_SIGN_BOARD_A_01,
];

/// The one actor used from its back: the Master Sword in its pedestal, which
/// Link draws or returns from the Door of Time's side and which offered
/// nothing from the other (Mac, 2026-12-23).
fn backwards(actor: &str) -> bool {
    *actor::OBJ_TIME_TEMPLE_MASTER_SWORD_A_01 == actor
}

/// `pose` as `actor` faces by it: turned the other way round for a mirrored
/// model, and a half turn for a backwards one, so its front is the side Link
/// uses it from.
pub fn facing(actor: &str, pose: &Pose) -> Pose {
    let [x, y, z] = pose.rotate;
    let y = match (mirrored(actor), backwards(actor)) {
        (true, _) => -y,
        (_, true) => y + PI,
        _ => y,
    };
    Pose {
        rotate: [x, y, z],
        ..*pose
    }
}

/// The sides in the order they're tried, front first, then left, right
/// and back.
const SIDES: [Side; 4] = [Side::Front, Side::Left, Side::Right, Side::Back];

/// The sides to try, `first` first, then the others of front,
/// left, right and back, in that order.
pub fn sides_from(first: Side) -> impl Iterator<Item = Side> {
    ranked(first, &[])
}

/// The sides to try, `first` first, then those of `then` in its order, then
/// the others of front, left, right and back, in that order.
pub fn ranked(first: Side, then: &[Side]) -> impl Iterator<Item = Side> {
    let rest = then.iter().copied().chain(SIDES);
    let mut seen = vec![first];
    std::iter::once(first).chain(rest.filter(move |s| {
        let new = !seen.contains(s);
        seen.push(*s);
        new
    }))
}

/// Where a warp to `side` of `actor`, a name or a placement's hash, in `map`
/// puts Link: the side it's used from ([`facing`]).
pub fn spot(romfs: &Romfs, map: &MapName, actor: &str, side: Side) -> Result<[f32; 3]> {
    let found = placements(romfs, actor)?;
    let at = placed(&found, map, actor)?;
    Ok(landing(&facing(&at.name, &at.pose), side))
}

/// `x,y,z` as a spot: three finite numbers.
pub fn point(text: &str) -> Option<[f32; 3]> {
    let parts: Vec<f32> = text
        .split(',')
        .map(|p| p.trim().parse().ok().filter(|n: &f32| n.is_finite()))
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

#[cfg(test)]
mod tests {

    use crate::known::{actor, area, map};
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::game::dev_dump_maps;
    use crate::placed::Map;

    #[test]
    fn a_point_is_three_finite_numbers() {
        assert_eq!(point("1, -2.5,3"), Some([1.0, -2.5, 3.0]));
        assert_eq!(point("1,2"), None);
        for odd in ["nan,0,0", "0,inf,0", "0,0,-infinity", "1e40,0,0"] {
            assert_eq!(point(odd), None, "{odd}");
        }
    }

    fn near_enough(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    #[test]
    fn link_lands_on_the_side_asked_for() {
        let pose = Pose {
            at: [1.0, 2.0, 3.0],
            rotate: [0.0; 3],
            scale: [1.0; 3],
        };
        let cases = [
            (Side::Front, [1.0, 2.5, 5.0]),
            (Side::Back, [1.0, 2.5, 1.0]),
            (Side::Left, [3.0, 2.5, 3.0]),
            (Side::Right, [-1.0, 2.5, 3.0]),
        ];
        for (side, want) in cases {
            let got = landing(&pose, side);
            assert!(near_enough(got, want), "{side:?}: {got:?}");
        }
    }

    #[test]
    fn link_lands_in_front_of_the_actor_by_its_facing() {
        let pose = |rotate| Pose {
            at: [1.0, 2.0, 3.0],
            rotate,
            scale: [1.0; 3],
        };
        let cases = [
            ([0.0; 3], [1.0, 2.5, 5.0]),
            ([0.0, FRAC_PI_2, 0.0], [-1.0, 2.5, 3.0]),
            ([0.0, -FRAC_PI_2, 0.0], [3.0, 2.5, 3.0]),
            // Zelda's angles: a half turn however the order reads them.
            ([PI, 0.0, -PI], [1.0, 2.5, 1.0]),
            ([-FRAC_PI_2, 0.0, 0.0], [1.0, 2.5, 3.0]),
        ];
        for (rotate, want) in cases {
            let got = landing(&pose(rotate), Side::Front);
            assert!(near_enough(got, want), "{rotate:?}: {got:?}");
        }
    }

    #[test]
    fn sides_go_first_then_ranked_then_the_rest() {
        let order = |first, then: &[Side]| ranked(first, then).collect::<Vec<_>>();
        assert_eq!(order(Side::Front, &[]), SIDES);
        let (l, r, f, b) = (Side::Left, Side::Right, Side::Front, Side::Back);
        assert_eq!(order(l, &[l, r, f, b]), [l, r, f, b]);
        assert_eq!(order(b, &[r]), [b, r, f, l], "the rest in their order");
    }

    #[test]
    fn a_chest_and_a_sign_turn_the_other_way_round() {
        needs_names!();
        let pose = Pose {
            at: [1.0, 2.0, 3.0],
            rotate: [0.0, FRAC_PI_2, 0.0],
            scale: [1.0; 3],
        };
        for turned in [
            actor::OBJ_T_BOX_A_01,
            actor::OBJ_T_BOX_A_02_NO_BAKE,
            actor::OBJ_T_BOX_A_03,
            actor::OBJ_SIGN_BOARD_A_01,
        ] {
            let at = landing(&facing(turned, &pose), Side::Front);
            assert!(near_enough(at, [3.0, 2.5, 3.0]), "{turned}: {at:?}");
        }
        let pot = landing(&facing("FakePot", &pose), Side::Front);
        assert!(near_enough(pot, [-1.0, 2.5, 3.0]), "{pot:?}");
        // Unturned, both face +Z.
        let ahead = Pose {
            rotate: [0.0; 3],
            ..pose
        };
        assert_eq!(facing(actor::OBJ_T_BOX_A_02, &ahead), ahead);
    }

    #[test]
    fn the_master_sword_is_used_from_its_back() {
        needs_names!();
        let pose = Pose {
            at: [1.0, 2.0, 3.0],
            rotate: [0.0; 3],
            scale: [1.0; 3],
        };
        let sword = actor::OBJ_TIME_TEMPLE_MASTER_SWORD_A_01;
        let at = landing(&facing(sword, &pose), Side::Front);
        assert!(near_enough(at, [1.0, 2.5, 1.0]), "{at:?}");
        let chest = landing(&facing(actor::OBJ_T_BOX_A_01, &pose), Side::Front);
        assert!(near_enough(chest, [1.0, 2.5, 5.0]), "{chest:?}");
    }

    /// By its name or its placement's hash, a sign is stood before on the
    /// side its writing is on.
    #[test]
    fn a_warp_lands_on_the_side_an_actor_is_used_from() {
        let Some((_dir, romfs)) = dev_dump_maps("warp-forest", &[area::KOKIRI_FOREST]) else {
            return;
        };
        let (forest, sign) = (map::KOKIRI_FOREST_CHILD, actor::OBJ_SIGN_BOARD_A_01);
        let all = Map::open(&romfs, forest).unwrap().placements();
        let one = all.iter().find(|p| sign == p.name.as_str()).unwrap();
        let want = landing(&facing(sign, &one.pose), Side::Front);
        let hash = one.hash.unwrap().to_string();
        for asked in [sign.get(), &hash] {
            let at = spot(&romfs, forest, asked, Side::Front).unwrap();
            assert!(near_enough(at, want), "{asked}: {at:?}, not {want:?}");
        }
    }

    #[test]
    fn a_warp_refuses_an_actor_the_map_doesnt_place() {
        let Some((_dir, romfs)) = dev_dump_maps("warp-castle", &[area::HYRULE_CASTLE]) else {
            return;
        };
        let zelda = actor::NPC_HYLIA_ZELDA_CHILD;
        let found = placements(&romfs, zelda).unwrap();
        let pose = &placed(&found, map::HYRULE_CASTLE, zelda).unwrap().pose;
        let shown = [5.1, 127.8, -256.5];
        assert!(
            pose.at.iter().zip(shown).all(|(a, b)| (a - b).abs() < 0.1),
            "{pose:?}"
        );
        let err = placed(&found, map::KOKIRI_FOREST_CHILD, zelda).unwrap_err();
        assert!(
            err.to_string()
                .contains(&format!("Maps that place it: {}", map::HYRULE_CASTLE)),
            "{err}"
        );
        let none = placements(&romfs, "Npc_N").unwrap();
        let err = placed(&none, map::HYRULE_CASTLE, "Npc_N").unwrap_err();
        assert!(err.to_string().contains("isn't placed in any map"), "{err}");
    }

    #[test]
    fn each_side_is_saved_as_its_word() {
        crate::world::same_words::<Side>();
    }
}

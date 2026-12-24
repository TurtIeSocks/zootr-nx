//! Why a hook caught nothing: the target isn't one, it's out of reach, or a
//! wall stands between. Read from the game's data once a shot missed, by
//! what the map's own hookshot reach goes by.

use std::path::Path;

use anyhow::Result;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use serde::Serialize;

use crate::dev::Dev;
use crate::live::Memory;
use crate::nav::here;
use crate::target::Picked;
use zootr_derive::nav::graph::HAND;
use zootr_derive::nav::hook;
use zootr_derive::nav::limits::limits;
use zootr_game::actors::ENEMY;
use zootr_game::placed::{Placement, Pose};
use zootr_logic::rules::Book;

/// Why a hook's shot caught nothing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Miss {
    /// Nothing on it holds a hook's tip.
    NoTarget,
    /// It is `away` m from Link's hand, past the hook's `reach`.
    TooFar { away: f32, reach: f32 },
    /// A wall or a floor stands between.
    Walled,
    /// It is in reach, and nothing on the map stands between.
    Unseen,
}

impl Miss {
    pub fn said(self) -> String {
        match self {
            Self::NoTarget => "it's nothing a hook catches".into(),
            Self::TooFar { away, reach } => {
                format!("too far: {away:.1} m from Link's hand, the hook reaches {reach:.1}")
            }
            Self::Walled => "a wall or a floor is in the way".into(),
            Self::Unseen => "the target is in reach, and the map shows nothing in the way".into(),
        }
    }
}

/// Why a hook (`long`: the Longshot) fired from `link` at `picked`, seen at
/// `at`, caught nothing.
pub(super) fn read<M: Memory>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    (link, picked, at): ([f32; 3], &Picked, [f32; 3]),
    long: bool,
) -> Result<Miss> {
    let level = here::level(dev, romfs, game)?;
    let placed = match picked {
        Picked::Hash(hash) => Some(level.placement(*hash)?),
        Picked::Point(_) | Picked::Loose(_) => None,
    };
    let hand = [link[0], link[1] + HAND, link[2]];
    let away = away(romfs, placed, at, hand)?;
    let sees = || level.graph().sees(link, at);
    Ok(judged(away, limits().hook(long), sees))
}

/// How far `hand` is from what a hook sticks in on `placed`, which stands at
/// `at` now. None when it sticks in nothing. An enemy is hurt by a hook, and
/// a point or a drop has no shape known: each is as far as it is.
fn away(
    romfs: &Romfs,
    placed: Option<&Placement>,
    at: [f32; 3],
    hand: [f32; 3],
) -> Result<Option<f32>> {
    let Some(p) = placed.filter(|p| !p.name.starts_with(ENEMY)) else {
        return Ok(Some(dist(hand, at)));
    };
    let here = Placement {
        pose: Pose { at, ..p.pose },
        ..p.clone()
    };
    let one = [here];
    let found = hook::targets(romfs, &one, hook::pierre(&Book::load()?))?;
    let far = |t: &hook::Target| hook::far(&t.faces, &t.placement.pose, t.at, hand);
    Ok(found.first().map(far))
}

fn judged(away: Option<f32>, reach: f32, sees: impl FnOnce() -> bool) -> Miss {
    match away {
        None => Miss::NoTarget,
        Some(away) if away > reach => Miss::TooFar { away, reach },
        Some(_) if !sees() => Miss::Walled,
        Some(_) => Miss::Unseen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{actor, map};
    use zootr_game::placed::placements_in;

    #[test]
    fn a_miss_says_no_target_then_too_far_then_a_wall() {
        let far = Miss::TooFar {
            away: 12.0,
            reach: 10.0,
        };
        assert_eq!(judged(None, 10.0, || true), Miss::NoTarget);
        assert_eq!(judged(Some(12.0), 10.0, || false), far);
        assert_eq!(judged(Some(8.0), 10.0, || false), Miss::Walled);
        assert_eq!(judged(Some(8.0), 10.0, || true), Miss::Unseen);
        assert_eq!(
            far.said(),
            "too far: 12.0 m from Link's hand, the hook reaches 10.0"
        );
    }

    /// The pillar a target hangs on goes by a target's name and holds no
    /// hook, the target on it does, and it's measured where it stands now.
    #[test]
    fn a_target_is_told_from_the_pillar_it_hangs_on() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let placed = placements_in(&romfs, map::WATER_TEMPLE.get()).unwrap();
        let read = |name: &str| {
            let p = placed.iter().find(|p| p.name == name).unwrap();
            let [x, y, z] = p.pose.at;
            let moved = [x, y + 50.0, z];
            let hand = [x, y + 45.0, z];
            away(&romfs, Some(p), moved, hand).unwrap()
        };
        let pillar = actor::OBJ_WATER_TEMPLE_HOOK_SHOT_TARGET_A_02;
        assert_eq!(read(pillar.get()), None);
        let target = actor::OBJ_WATER_TEMPLE_HOOK_SHOT_TARGET_C_01;
        let away = read(target.get()).unwrap();
        assert!((3.0..6.0).contains(&away), "{away} m");
    }

    #[test]
    fn an_enemy_or_a_point_is_as_far_as_it_is() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let (at, hand) = ([0.0, 0.0, 4.0], [0.0; 3]);
        assert_eq!(away(&romfs, None, at, hand).unwrap(), Some(4.0));
        let foe = Placement {
            name: format!("{ENEMY}FakeFoe"),
            hash: None,
            label: None,
            pose: Pose {
                at,
                rotate: [0.0; 3],
                scale: [1.0; 3],
            },
            presence: None,
        };
        assert_eq!(away(&romfs, Some(&foe), at, hand).unwrap(), Some(4.0));
    }
}

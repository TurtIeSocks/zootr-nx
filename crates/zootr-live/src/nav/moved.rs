//! What Link stands on when the map's own floor isn't it: a thing moved off
//! its placement, like the Spirit Temple's platform once it's lowered.
//! The level is built from the placements, so there the floor read as
//! below his feet, or as nothing.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::vec3::{dist, flat};
use ounce_romfs::Romfs;

use zootr_derive::nav::bounds::{Verdict, Where};
use zootr_derive::nav::shape::{Solid, parts_of};
use zootr_game::placed::{Placement, Pose};

/// How far off its placement a thing has moved, in m: more than an idle
/// sway or a float's bob.
const MOVED: f32 = 0.5;
/// How far from Link a thing's middle may be with him on it, in m.
const NEAR: f32 = 15.0;
/// How far his feet may be over or under a thing's shape, in m.
const FEET: f32 = 0.3;

/// `w`, the verdict on Link at `at`, unknown instead of out of bounds when
/// a thing of `placed` that moved holds him: `live` is where each stands.
pub fn on_moved(
    romfs: &Romfs,
    w: Where,
    placed: &[Placement],
    live: &HashMap<u64, [f32; 3]>,
    at: [f32; 3],
) -> Result<Where> {
    if !matches!(w.verdict, Verdict::OutOfBounds(_)) || w.abyss.is_some() {
        return Ok(w);
    }
    Ok(match under(placed, live, at, |p| parts_of(romfs, p))? {
        Some(p) => Where {
            verdict: Verdict::Unknown(format!(
                "standing on {}, moved from where the map has it",
                p.name
            )),
            ..w
        },
        None => w,
    })
}

/// The thing of `placed` that moved and has Link's feet at `at` within its
/// `parts`, the nearest first.
fn under(
    placed: &[Placement],
    live: &HashMap<u64, [f32; 3]>,
    at: [f32; 3],
    parts: impl Fn(&Placement) -> Result<Vec<Solid>>,
) -> Result<Option<Placement>> {
    let mut moved: Vec<Placement> = (placed.iter())
        .filter_map(|p| {
            let now = *live.get(&p.hash?)?;
            let pose = Pose { at: now, ..p.pose };
            let near = dist(now, p.pose.at) > MOVED && flat(now, at) < NEAR;
            near.then(|| Placement { pose, ..p.clone() })
        })
        .collect();
    moved.sort_by(|a, b| flat(a.pose.at, at).total_cmp(&flat(b.pose.at, at)));
    for p in moved {
        let holds = (parts(&p)?.iter())
            .any(|s| (s.low - FEET..=s.high + FEET).contains(&at[1]) && s.holds([at[0], at[2]]));
        if holds {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_derive::nav::fixture::placed;

    /// A platform 4 m wide and 1 m thick, its top at its own height.
    fn platform(p: &Placement) -> Result<Vec<Solid>> {
        let [x, y, z] = p.pose.at;
        let ring = [[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]];
        Ok(vec![Solid {
            name: p.name.clone(),
            hash: p.hash,
            ring: ring.map(|[a, b]| [x + a, z + b]).to_vec(),
            low: y - 1.0,
            high: y,
        }])
    }

    #[test]
    fn a_lowered_platform_holds_link_and_one_still_up_does_not() {
        let up = placed("FakePlatform", Some(4), [0.0, 20.0, 0.0]);
        let things = [up];
        let held = |now: [f32; 3], at| {
            let live = HashMap::from([(4, now)]);
            let on = under(&things, &live, at, platform).unwrap();
            on.is_some()
        };
        assert!(held([0.0, 5.0, 0.0], [1.0, 5.0, 1.0]));
        // Beside it, over it, and with it where the map has it: its floor
        // is the level's own there.
        assert!(!held([0.0, 5.0, 0.0], [3.0, 5.0, 0.0]));
        assert!(!held([0.0, 5.0, 0.0], [1.0, 9.0, 1.0]));
        assert!(!held([0.0, 20.0, 0.0], [1.0, 20.0, 1.0]));
        // Gone from the game.
        let gone = under(&things, &HashMap::new(), [1.0, 5.0, 1.0], platform);
        assert!(gone.unwrap().is_none());
    }
}

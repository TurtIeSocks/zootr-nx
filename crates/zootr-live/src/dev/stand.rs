//! `dev warp HASH --side`: where Link lands beside a placed actor, from
//! where its live actor stands now (a pushed block has moved off its
//! placement) and clear of its collision body: a front warp at the fixed
//! 2 m shoved a Ganon's Castle statue 1.15 m (2026-12-02). `top` lands on
//! its top face, `below` on the floor under it, refused when it rests on
//! that floor.

use std::fmt;
use std::path::Path;

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use ounce_formats::Romfs;
use serde::Serialize;

use super::Dev;
use super::body::{self, Body};
use super::evidence;
use crate::live::Memory;
use crate::nav::Level;
use crate::warp::{self, AHEAD, Pose, Side};

/// How far past its body a side warp lands, in m.
const CLEAR: f32 = 0.6;
/// How far above the spot Link lands, as every warp does, in m.
const LIFT: f32 = 0.5;
/// The least room under a thing that `below` lands in, in m: a child
/// stands about this tall.
const HEADROOM: f32 = 1.0;
/// How far down the floor under a thing is looked for, in m.
const DOWN: f32 = 200.0;

/// Which side of a thing Link lands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize)]
pub enum Spot {
    #[default]
    Front,
    Back,
    Left,
    Right,
    /// On its top face.
    Top,
    /// On the floor under it.
    Below,
}

impl Spot {
    /// The side it is, for the four round it.
    fn side(self) -> Option<Side> {
        match self {
            Spot::Front => Some(Side::Front),
            Spot::Back => Some(Side::Back),
            Spot::Left => Some(Side::Left),
            Spot::Right => Some(Side::Right),
            Spot::Top | Spot::Below => None,
        }
    }
}

/// How far from a thing's middle a side warp lands: clear of its `body`'s
/// farthest corner, and never nearer than [`AHEAD`].
pub fn ahead(body: Option<Body>) -> f32 {
    body.map_or(AHEAD, |b| (b.reach() + CLEAR).max(AHEAD))
}

/// Where a `top` warp lands: over the middle of its top face.
pub fn top(at: [f32; 3], body: Body) -> [f32; 3] {
    [at[0], at[1] + body.max[1] + LIFT, at[2]]
}

/// Where a `below` warp lands: on `floor`, the height of the floor under
/// it, refused when there's none or when its underside is less than
/// [`HEADROOM`] above it.
pub fn below(at: [f32; 3], body: Body, floor: Option<f32>) -> Result<[f32; 3]> {
    let Some(floor) = floor else {
        bail!("no floor under it");
    };
    let room = at[1] + body.min[1] - floor;
    if room < HEADROOM {
        bail!("it's solid down to the floor: {room:.2} m of room under it");
    }
    Ok([at[0], floor + LIFT, at[2]])
}

/// Where a warp to a placed actor landed, and whether it read the actor's
/// live position or its placement.
#[derive(Serialize)]
pub struct Placed {
    pub spot: Spot,
    pub live: bool,
}

/// What a warp did: the hook's word for it, and where Link landed.
#[derive(Serialize)]
pub struct Warped {
    pub done: &'static str,
    pub target: String,
    /// `None` for a warp onto a spot `x,y,z`.
    pub placed: Option<Placed>,
}

impl fmt::Display for Warped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self { done, target, .. } = self;
        match &self.placed {
            None => write!(f, "{done} beside {target}"),
            Some(Placed { spot, live }) => {
                let from = if *live { "live" } else { "placed" };
                let said = format!("{done} {spot:?} of {target} (where it stands {from})");
                f.write_str(&said.to_lowercase())
            }
        }
    }
}

/// Warp Link to `spot` of `target`, a placement hash or actor name of the
/// map he's in, or onto `target` read as a spot `x,y,z`.
pub fn warp<M: Memory>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    target: &str,
    spot: Spot,
) -> Result<Warped> {
    if let Some(at) = warp::point(target) {
        let done = dev.warp(at)?;
        return Ok(Warped {
            done,
            target: target.into(),
            placed: None,
        });
    }
    let map = dev.state()?.map;
    let hash = target.parse::<u64>().ok();
    let placed = warp::placements_in(romfs, &map)?;
    let p = (placed.iter())
        .find(|p| hash.is_some() && p.hash == hash || p.name == target)
        .with_context(|| {
            format!("{target} isn't placed in {map}. `zootr probe actors` lists placed actors")
        })?;
    let live = match hash {
        Some(h) => evidence::live(dev, h)?.map(|a| a.pos),
        None => None,
    };
    let pose = Pose {
        at: live.unwrap_or(p.pose.at),
        ..p.pose
    };
    let body = body::body(romfs, &p.name, pose.scale).unwrap_or(None);
    let needs = || body.with_context(|| format!("{} has no collision shape", p.name));
    let at = match spot.side() {
        Some(side) => warp::landing_at(&pose, side, ahead(body)),
        None if spot == Spot::Top => top(pose.at, needs()?),
        None => {
            let body = needs()?;
            let under = [pose.at[0], pose.at[1] + body.min[1] - 0.05, pose.at[2]];
            let level = Level::read(dev, romfs, game)?;
            let floor = (level.graph().floor_under(under, DOWN, |_| true)).map(|s| s.at[1]);
            below(pose.at, body, floor).with_context(|| format!("below {target}"))?
        }
    };
    Ok(Warped {
        done: dev.warp(at)?,
        target: target.into(),
        placed: Some(Placed {
            spot,
            live: live.is_some(),
        }),
    })
}

/// Warp Link to `side` of `actor` in the map he's in, or to `actor` read
/// as a spot `x,y,z`, saying what it did.
pub fn beside<M: Memory>(game: &Dev<M>, romfs: &Romfs, actor: &str, side: Side) -> Result<String> {
    let at = match warp::point(actor) {
        Some(at) => at,
        None => warp::spot(romfs, &game.state()?.map, actor, side)?,
    };
    Ok(format!("{} beside {actor}", game.warp(at)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Body = Body {
        min: [-0.75, 0.0, -0.75],
        max: [0.75, 1.5, 0.75],
    };

    #[test]
    fn a_side_lands_clear_of_its_body_and_never_nearer_than_before() {
        assert_eq!(ahead(None), AHEAD);
        assert_eq!(ahead(Some(BLOCK)), AHEAD);
        let statue = Body {
            min: [-2.0, 0.0, -2.0],
            max: [2.0, 6.0, 2.0],
        };
        let off = ahead(Some(statue));
        assert!((off - (8.0f32.sqrt() + CLEAR)).abs() < 1e-5, "{off}");
    }

    #[test]
    fn top_lands_on_its_top_face() {
        assert_eq!(top([1.0, 10.0, 2.0], BLOCK), [1.0, 10.0 + 1.5 + LIFT, 2.0]);
    }

    #[test]
    fn below_lands_on_the_floor_unless_it_rests_there() {
        let platform = Body {
            min: [-2.0, -0.5, -2.0],
            max: [2.0, 0.0, 2.0],
        };
        assert_eq!(
            below([0.0, 5.0, 0.0], platform, Some(0.0)).unwrap(),
            [0.0, LIFT, 0.0]
        );
        // A block on the floor: no room under it.
        let err = below([0.0, 0.0, 0.0], BLOCK, Some(0.0)).unwrap_err();
        assert!(err.to_string().contains("solid"), "{err}");
        assert!(below([0.0, 5.0, 0.0], platform, None).is_err());
    }

    #[test]
    fn a_warp_says_where_it_landed_in_lowercase_words() {
        let by_spot = Warped {
            done: "warped",
            target: "1,2,3".into(),
            placed: None,
        };
        assert_eq!(by_spot.to_string(), "warped beside 1,2,3");
        let by_actor = |spot, live| {
            let placed = Some(Placed { spot, live });
            let target = "FakeBlock".into();
            Warped {
                done: "warped",
                target,
                placed,
            }
        };
        assert_eq!(
            by_actor(Spot::Front, true).to_string(),
            "warped front of fakeblock (where it stands live)"
        );
        assert_eq!(
            by_actor(Spot::Below, false).to_string(),
            "warped below of fakeblock (where it stands placed)"
        );
    }
}

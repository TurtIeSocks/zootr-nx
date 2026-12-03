//! `dev warp HASH --side`: where Link lands beside a placed actor, from
//! where its live actor stands now (a pushed block has moved off its
//! placement) and clear of its collision body: a front warp at the fixed
//! 2 m shoved a Ganon's Castle statue 1.15 m (2026-12-02). `top` lands on
//! its top face, `below` on the floor under it, refused when it rests on
//! that floor.

use std::fmt;
use std::path::Path;

use std::sync::LazyLock;

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use clap::builder::PossibleValue;
use ounce_formats::Romfs;
use serde::{Serialize, Serializer};

use super::Dev;
use super::body::{self, Body};
use super::evidence;
use crate::live::Memory;
use crate::nav::Level;
use crate::warp::{self, AHEAD, Placement, Pose, Side};

/// How far past its body a side warp lands, in m.
const CLEAR: f32 = 0.6;
/// How far above the spot Link lands, as every warp does, in m.
const LIFT: f32 = 0.5;
/// The least room under a thing that `below` lands in, in m: a child
/// stands about this tall.
const HEADROOM: f32 = 1.0;
/// How far down the floor under a thing is looked for, in m.
const DOWN: f32 = 200.0;

/// Where Link lands by a thing: one of [`Side`]'s four round it, its top
/// face, or the floor under it. The four sides are `Side`'s alone: only
/// `top` and `below` need the thing's body, which a placement can't give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Side(Side),
    /// On its top face.
    Top,
    /// On the floor under it.
    Below,
}

impl Default for Spot {
    fn default() -> Self {
        Spot::Side(Side::default())
    }
}

/// Every spot, `Side`'s first.
static SPOTS: LazyLock<Vec<Spot>> = LazyLock::new(|| {
    let sides = Side::value_variants().iter().map(|&s| Spot::Side(s));
    sides.chain([Spot::Top, Spot::Below]).collect()
});

impl ValueEnum for Spot {
    fn value_variants<'a>() -> &'a [Self] {
        &SPOTS
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        match self {
            Spot::Side(side) => side.to_possible_value(),
            Spot::Top => Some(PossibleValue::new("top").help("On its top face")),
            Spot::Below => Some(PossibleValue::new("below").help("On the floor under it")),
        }
    }
}

impl Spot {
    /// Its word: `front`, `top`.
    pub fn name(self) -> String {
        let named = self.to_possible_value().expect("every spot has a name");
        named.get_name().to_owned()
    }

    /// How a warp says it: `front of`, `on top of`, `below`.
    fn words(self) -> String {
        match self {
            Spot::Side(_) => format!("{} of", self.name()),
            Spot::Top => "on top of".into(),
            Spot::Below => "below".into(),
        }
    }
}

impl fmt::Display for Spot {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.name())
    }
}

impl Serialize for Spot {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.name())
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

/// Where Link lands at `spot` of `name` standing at `pose`, unchecked: a
/// side as it faces ([`warp::facing`]), so a big chest's front is the side
/// it opens from. `floor` finds the floor under a spot, for `below`.
fn asked(
    name: &str,
    pose: &Pose,
    spot: Spot,
    body: Option<Body>,
    floor: impl FnOnce([f32; 3]) -> Result<Option<f32>>,
) -> Result<[f32; 3]> {
    Ok(match (spot, body) {
        (Spot::Side(side), body) => warp::landing_at(&warp::facing(name, pose), side, ahead(body)),
        (Spot::Top, Some(body)) => top(pose.at, body),
        (Spot::Below, Some(body)) => {
            let under = [pose.at[0], pose.at[1] + body.min[1] - 0.05, pose.at[2]];
            below(pose.at, body, floor(under)?)?
        }
        (_, None) => unreachable!("aim refuses top and below without a body"),
    })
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
                let spot = spot.words();
                write!(f, "{done} {spot} {target} (where it stands {from})")
            }
        }
    }
}

/// A warp to a placed actor, checked against the map's files before
/// anything is sent: the actor is placed there, and `top` and `below`
/// have its body to land by.
pub struct Aim {
    target: String,
    spot: Spot,
    hash: Option<u64>,
    placed: Placement,
    body: Option<Body>,
}

/// Aim at `spot` of `target`, a placement hash or actor name `map`
/// places. Refuses an actor the map doesn't place, and `top` or `below`
/// of one with no collision shape.
pub fn aim(romfs: &Romfs, map: &str, target: &str, spot: Spot) -> Result<Aim> {
    let hash = target.parse::<u64>().ok();
    let placed = (warp::placements_in(romfs, map)?.into_iter())
        .find(|p| hash.is_some() && p.hash == hash || p.name == target)
        .with_context(|| {
            format!("{target} isn't placed in {map}. `zootr probe actors` lists placed actors")
        })?;
    let body = body::body(romfs, &placed.name, placed.pose.scale).unwrap_or(None);
    if body.is_none() && !matches!(spot, Spot::Side(_)) {
        bail!("{} has no collision shape to land {spot} of", placed.name);
    }
    Ok(Aim {
        target: target.into(),
        spot,
        hash,
        placed,
        body,
    })
}

impl Aim {
    /// Warp Link there, by where the actor stands live when it's aimed at
    /// by hash and loaded, else by its placement.
    pub fn land<M: Memory>(self, dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Warped> {
        let Self {
            target,
            spot,
            hash,
            placed,
            body,
        } = self;
        let live = match hash {
            Some(h) => evidence::live(dev, h)?.map(|a| a.pos),
            None => None,
        };
        let pose = Pose {
            at: live.unwrap_or(placed.pose.at),
            ..placed.pose
        };
        let floor = |under| {
            let level = Level::read(dev, romfs, game)?;
            Ok((level.graph().floor_under(under, DOWN, |_| true)).map(|s| s.at[1]))
        };
        let at = asked(&placed.name, &pose, spot, body, floor)
            .with_context(|| format!("{} {target}", spot.words()))?;
        Ok(Warped {
            done: dev.warp(at)?,
            target,
            placed: Some(Placed {
                spot,
                live: live.is_some(),
            }),
        })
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
    aim(romfs, &dev.state()?.map, target, spot)?.land(dev, romfs, game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::actor;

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
            by_actor(Spot::default(), true).to_string(),
            "warped front of FakeBlock (where it stands live)"
        );
        assert_eq!(
            by_actor(Spot::Top, true).to_string(),
            "warped on top of FakeBlock (where it stands live)"
        );
        assert_eq!(
            by_actor(Spot::Below, false).to_string(),
            "warped below FakeBlock (where it stands placed)"
        );
    }

    #[test]
    fn a_side_is_by_its_facing_so_a_big_chest_s_front_is_where_it_opens() {
        needs_names!();
        let pose = Pose {
            at: [0.0; 3],
            rotate: [0.0, 0.7, 0.0],
            scale: [1.0; 3],
        };
        let no_floor = |_| -> Result<Option<f32>> { unreachable!("a side reads no floor") };
        let front = Spot::Side(Side::Front);
        let small = asked(actor::OBJ_T_BOX_A_01, &pose, front, None, no_floor).unwrap();
        assert_eq!(small, warp::landing_at(&pose, Side::Front, AHEAD));
        let big = asked(actor::OBJ_T_BOX_A_02, &pose, front, None, no_floor).unwrap();
        let faced = warp::facing(actor::OBJ_T_BOX_A_02, &pose);
        assert_eq!(big, warp::landing_at(&faced, Side::Front, AHEAD));
        assert_ne!(big, small);
    }

    #[test]
    fn spots_are_sides_four_then_top_and_below_by_their_words() {
        let names: Vec<String> = Spot::value_variants().iter().map(|s| s.name()).collect();
        assert_eq!(names, ["front", "back", "left", "right", "top", "below"]);
        assert_eq!(Spot::from_str("top", false), Ok(Spot::Top));
        assert_eq!(Spot::from_str("left", false), Ok(Spot::Side(Side::Left)));
        let json = serde_json::to_string(&Spot::Side(Side::Back)).unwrap();
        assert_eq!(json, "\"back\"");
    }
}

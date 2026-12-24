//! `dev warp HASH --side`: where Link lands beside a placed actor, from
//! where its live actor stands now (a pushed block has moved off its
//! placement) and clear of its collision body: a front warp at the fixed
//! 2 m shoved a Ganon's Castle statue 1.15 m (2026-12-02). `top` lands on
//! its top face, `below` on the floor under it, refused when it rests on
//! that floor. `auto`, the default, tries the spot `use` stands at, then
//! those, and lands on the first that `dev where` judges in bounds.

use std::fmt;
use std::sync::LazyLock;

use anyhow::{Result, bail};
use clap::ValueEnum;
use clap::builder::PossibleValue;
use ounce_formats::vec3::flat;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::body::Body;
use crate::nav::act;
use zootr_derive::nav::bounds::{Sight, Under, Verdict};
use zootr_derive::nav::{clear, kinds};
use zootr_game::placed::{Placement, Pose};
use zootr_game::warp::{self, AHEAD, Side};

mod aim;
pub mod counter;
mod ice;

pub use aim::{Aim, Planned, Resolved, aim, resolve, warp};

/// How far past its body a side warp lands, in m.
const CLEAR: f32 = 0.6;
/// How far above the spot Link lands, as every warp does, in m.
const LIFT: f32 = 0.5;
/// The least room under a thing that `below` lands in, in m: a child
/// stands about this tall.
const HEADROOM: f32 = 1.0;
/// How far down the floor under a thing is looked for, in m.
const DOWN: f32 = 200.0;
/// The highest top Link climbs onto himself, in m. `auto` lands on a higher
/// one only once no side passes: the 7 m rock in Ganon's Castle has its top
/// up by the ceiling.
const CLIMBED: f32 = 2.5;
/// How far a side warp drops to the floor under it and still lands beside
/// the thing, in m: past it, Link falls away from it.
const DROP: f32 = 2.0;
/// How far Link may end under the spot a warp asks for and still have
/// landed by it, in m: past it he fell.
const FELL: f32 = DROP + LIFT;

/// Where Link lands by a thing: one of [`Side`]'s four round it, its top
/// face, the floor under it, or the first of those that passes ([`choose`]).
/// The four sides are `Side`'s alone: only `top` and `below` need the
/// thing's body, which a placement can't give.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spot {
    /// Where Link can use it, else the first spot in bounds.
    #[default]
    Auto,
    Side(Side),
    /// On its top face.
    Top,
    /// On the floor under it.
    Below,
}

/// Every spot: `auto`, `Side`'s four, then `top` and `below`.
static SPOTS: LazyLock<Vec<Spot>> = LazyLock::new(|| {
    let sides = Side::value_variants().iter().map(|&s| Spot::Side(s));
    let spots = std::iter::once(Spot::Auto).chain(sides);
    spots.chain([Spot::Top, Spot::Below]).collect()
});

impl ValueEnum for Spot {
    fn value_variants<'a>() -> &'a [Self] {
        &SPOTS
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        match self {
            Spot::Auto => Some(
                PossibleValue::new("auto")
                    .help("Where Link can use it, else the first spot in bounds"),
            ),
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
            Spot::Auto => "beside".into(),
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

/// A [`Spot`] by its word, as the app names it: `Spot` crosses to the app
/// as this union (`Spot` there is the generator's).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
#[schemars(
    description = "Where by a thing Link lands: auto (where he can use it, else the first spot in bounds), on one of its sides as it faces, on top of it, or below it."
)]
pub enum WarpSpot {
    Auto,
    Front,
    Back,
    Left,
    Right,
    Top,
    Below,
}

impl From<WarpSpot> for Spot {
    fn from(word: WarpSpot) -> Self {
        match word {
            WarpSpot::Auto => Spot::Auto,
            WarpSpot::Front => Spot::Side(Side::Front),
            WarpSpot::Back => Spot::Side(Side::Back),
            WarpSpot::Left => Spot::Side(Side::Left),
            WarpSpot::Right => Spot::Side(Side::Right),
            WarpSpot::Top => Spot::Top,
            WarpSpot::Below => Spot::Below,
        }
    }
}

impl<'de> Deserialize<'de> for Spot {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        WarpSpot::deserialize(d).map(Spot::from)
    }
}

#[cfg(feature = "specta")]
impl specta::Type for Spot {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <WarpSpot as specta::Type>::definition(types)
    }
}

/// How far from a thing's middle a side warp lands: clear of its `body`'s
/// farthest corner, or [`AHEAD`] for a thing with none. A small thing
/// (a sign, a pot) lands Link within A's reach of it, nearer than `AHEAD`.
pub fn ahead(body: Option<Body>) -> f32 {
    body.map_or(AHEAD, |b| b.reach() + CLEAR)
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

/// The yaw Link faces, landed at `at` by `name` standing at `pose`, 0
/// facing `+z`: toward it, or on its top or the floor under it, where that
/// has no direction, the way it faces ([`warp::facing`]). `None` for one
/// facing straight up or down.
pub fn yaw(name: &str, pose: &Pose, at: [f32; 3]) -> Option<f32> {
    let toward = |from: [f32; 3], to: [f32; 3]| {
        let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
        (dx.hypot(dz) > 1e-3).then(|| dx.atan2(dz))
    };
    toward(at, pose.at).or_else(|| {
        let ahead = warp::landing_at(&warp::facing(name, pose), Side::Front, 1.0);
        toward(pose.at, ahead)
    })
}

/// The spot a warp asks for to land Link's feet at `p`.
fn lifted(p: [f32; 3]) -> [f32; 3] {
    [p[0], p[1] + LIFT, p[2]]
}

/// Where Link's feet land of a warp to `p`: under its lift.
fn dropped(p: [f32; 3]) -> [f32; 3] {
    [p[0], p[1] - LIFT, p[2]]
}

/// The side of a thing facing as `faced` that `p` is nearest.
fn side_of(faced: &Pose, p: [f32; 3]) -> Side {
    let off = |side: &Side| flat(warp::landing_at(faced, *side, 1.0), p);
    (warp::sides_from(Side::Front))
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .expect("a thing has four sides")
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
        (Spot::Auto, _) => unreachable!("auto is chosen, not asked"),
        (_, None) => unreachable!("aim refuses top and below without a body"),
    })
}

/// A spot [`choose`] tries: one `use` stands at, by its side, or one a
/// warp lands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Try {
    Use(Side),
    /// Where a shopkeeper's customer stands ([`counter::customer`]), and
    /// the side of him that is.
    Counter(Side),
    At(Spot),
}

impl Try {
    /// The spot a warp lands at for it.
    pub fn spot(self) -> Spot {
        match self {
            Try::Use(side) | Try::Counter(side) => Spot::Side(side),
            Try::At(spot) => spot,
        }
    }
}

impl fmt::Display for Try {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Try::Use(side) => write!(f, "use {}", Spot::Side(*side)),
            Try::Counter(_) => f.write_str("counter"),
            Try::At(spot) => write!(f, "{spot}"),
        }
    }
}

impl Serialize for Try {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

/// A spot [`choose`] passed over: where, when it has one, and why.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Failed {
    pub tried: Try,
    pub at: Option<[f32; 3]>,
    pub why: String,
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let at = self.at.map_or("-".into(), zootr_game::checks::xyz);
        let tried = self.tried.to_string();
        write!(f, "{tried:<11} {at:<20} {}", self.why)
    }
}

/// The spot [`choose`] picked, and the ones before it that failed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chosen {
    pub tried: Try,
    pub at: [f32; 3],
    pub passed: Vec<Failed>,
}

/// No spot [`choose`] tried passed: each one, and why.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Refused {
    pub target: String,
    pub failed: Vec<Failed>,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "no spot by {} passes:", self.target)?;
        for failed in &self.failed {
            write!(f, "\n  {failed}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Refused {}

/// Where `auto` lands Link by `placed`, standing at `at`, with collision
/// `body`, on the level `sight` judges: the first spot that passes of
/// `customer`, where a shopkeeper's stands, the spots `use` stands at,
/// front first (for a thing it faces or breaks), its top when Link climbs
/// that high ([`CLIMBED`]), its four sides clear of its body, those on the
/// navmesh first, a higher top, then the floor under it. A spot passes when
/// `dev where` doesn't judge it out of bounds, logic lists it, it isn't
/// inside another placed solid, and a use spot has floor at the thing's
/// level ([`act::footed`]), when it has more than one.
pub fn choose(
    sight: &Sight,
    placed: &Placement,
    at: [f32; 3],
    body: Option<Body>,
    customer: Option<[f32; 3]>,
) -> Result<Chosen, Refused> {
    let graph = sight.graph();
    let pose = Pose { at, ..placed.pose };
    let thing = Placement {
        pose,
        ..placed.clone()
    };
    let faced = warp::facing(&placed.name, &pose);
    let mut spots: Vec<(Try, Result<[f32; 3], String>)> = vec![];
    if let Some(p) = customer {
        spots.push((Try::Counter(side_of(&faced, p)), Ok(lifted(p))));
    }
    let act = kinds::kind_of(&placed.name).and_then(|k| k.act);
    let uses = act.map_or(vec![], |a| act::use_spots(&thing, a, Side::Front, &[]));
    // Its level only picks between sides: the Master Sword has one.
    let sided = uses.len() > 1;
    for (side, p) in uses {
        spots.push((Try::Use(side), Ok(p)));
    }
    let onto = body.map(|b| (Try::At(Spot::Top), Ok(top(at, b))));
    let (low, high) = match body {
        Some(b) if b.max[1] > CLIMBED => (None, onto),
        _ => (onto, None),
    };
    spots.extend(low);
    // A side of a thing hung on a wall is over the floor, where Link drops
    // to: it's judged there, under the warp's lift.
    let mut sides: Vec<(Side, [f32; 3])> = warp::sides_from(Side::Front)
        .map(|side| {
            let p = warp::landing_at(&faced, side, ahead(body));
            let floor = graph.floor_under(p, DROP + LIFT, |_| true);
            (side, floor.map_or(p, |s| lifted([p[0], s.at[1], p[2]])))
        })
        .collect();
    // The navmesh keeps its distance from the walls: a side only the
    // collision holds can be the gap between the thing and one.
    sides.sort_by_key(|&(_, p)| sight.at(dropped(p)).under != Under::Navmesh);
    spots.extend((sides.into_iter()).map(|(side, p)| (Try::At(Spot::Side(side)), Ok(p))));
    spots.extend(high);
    if let Some(body) = body {
        let under = [at[0], at[1] + body.min[1] - 0.05, at[2]];
        let floor = (graph.floor_under(under, DOWN, |_| true)).map(|s| s.at[1]);
        let p = below(at, body, floor).map_err(|e| e.to_string());
        spots.push((Try::At(Spot::Below), p));
    }
    // Each spot is judged where Link's feet are asked for, under the lift
    // every warp adds: he lands over it and drops onto it.
    let why = |tried: Try, p: [f32; 3]| {
        let feet = dropped(p);
        let verdict = sight.at(feet).verdict;
        if matches!(verdict, Verdict::OutOfBounds(_)) || verdict.is_unlisted() {
            return Some(verdict.to_string());
        }
        if let Some(s) = clear::standing_in(graph, feet, clear::own(&thing)) {
            let hash = s.hash.map(|h| format!(" {h}")).unwrap_or_default();
            return Some(format!("inside {}{hash}", s.name));
        }
        let footed = !sided || !matches!(tried, Try::Use(_)) || act::footed(graph, at[1], p);
        (!footed).then(|| "no floor at its level".into())
    };
    let mut failed = vec![];
    for (tried, p) in spots {
        let (at, why) = match p {
            Ok(p) => match why(tried, p) {
                None => {
                    let passed = failed;
                    return Ok(Chosen {
                        tried,
                        at: p,
                        passed,
                    });
                }
                Some(why) => (Some(p), why),
            },
            Err(why) => (None, why),
        };
        failed.push(Failed { tried, at, why });
    }
    let target = placed.hash.map_or(placed.name.clone(), |h| h.to_string());
    Err(Refused { target, failed })
}

/// Where a warp to a placed actor landed, whether it read the actor's
/// live position or its placement, and for `auto`, what it chose.
#[derive(Serialize)]
pub struct Placed {
    pub spot: Spot,
    pub live: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto: Option<Chosen>,
    /// The red ice it's frozen in, which Link lands beside instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ice: Option<u64>,
}

/// Where the game put Link after a warp held, its own throw back to his
/// last safe spot, and how far that is from the spot, measured flat.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Thrown {
    pub at: [f32; 3],
    pub off: f32,
}

/// What a warp did: the hook's word for it, where Link landed, and the
/// yaw it turned him to.
#[derive(Serialize)]
pub struct Warped {
    pub done: &'static str,
    pub target: String,
    /// `None` for a warp onto a spot `x,y,z`.
    pub placed: Option<Placed>,
    /// `None` where he keeps his facing ([`yaw`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yaw: Option<f32>,
    /// `None` where he stayed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thrown: Option<Thrown>,
    /// How far he fell from the spot, in m, when nothing held him near it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fell: Option<f32>,
}

impl fmt::Display for Warped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self { done, target, .. } = self;
        let by = match &self.placed {
            None => format!("to {target}"),
            Some(Placed { spot, live, .. }) => {
                let from = if *live { "live" } else { "placed" };
                format!("{} {target} (where it stands {from})", spot.words())
            }
        };
        match self.thrown {
            Some(Thrown { at: [x, y, z], off }) => write!(
                f,
                "thrown back by the game to {x:.1},{y:.1},{z:.1}, {off:.1} m off the warp {by}"
            )?,
            None => write!(f, "{done} {by}")?,
        }
        if self.yaw.is_some() {
            write!(f, ", facing it")?;
        }
        if let Some(ice) = self.placed.as_ref().and_then(|p| p.ice) {
            write!(f, ", outside the red ice {ice} it's frozen in")?;
        }
        if let Some(fell) = self.fell {
            write!(f, ", then fell {fell:.1} m: nothing holds him there")?;
        }
        if let Some(Placed {
            auto: Some(Chosen { tried, passed, .. }),
            ..
        }) = &self.placed
        {
            write!(f, ", auto's first to pass: {tried}")?;
            for failed in passed {
                write!(f, "\n  {failed}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use super::*;
    use zootr_derive::nav::Level;
    use zootr_derive::nav::fixture::{mesh, placed, quad, turned};
    use zootr_derive::nav::kinds::Act;
    use zootr_derive::nav::shape::Solid;
    use zootr_game::known::actor;

    const BLOCK: Body = Body {
        min: [-0.75, 0.0, -0.75],
        max: [0.75, 1.5, 0.75],
    };

    #[test]
    fn a_side_lands_clear_of_its_body_or_ahead_with_none() {
        assert_eq!(ahead(None), AHEAD);
        let block = ahead(Some(BLOCK));
        assert!((block - (2.0 * 0.75f32 * 0.75).sqrt() - CLEAR).abs() < 1e-5);
        assert!(block < AHEAD, "a small thing lands within reach: {block}");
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
            yaw: None,
            thrown: None,
            fell: None,
        };
        assert_eq!(by_spot.to_string(), "warped to 1,2,3");
        let by_actor = |spot, live| {
            let placed = Some(Placed {
                spot,
                live,
                auto: None,
                ice: None,
            });
            let target = "FakeBlock".into();
            Warped {
                done: "warped",
                target,
                placed,
                yaw: None,
                thrown: None,
                fell: None,
            }
        };
        assert_eq!(
            by_actor(Spot::Side(Side::Front), true).to_string(),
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
        let failed = Failed {
            tried: Try::Use(Side::Front),
            at: Some([1.0, 2.0, 3.0]),
            why: "inside FakePot 9".into(),
        };
        let auto = Chosen {
            tried: Try::Use(Side::Left),
            at: [0.0; 3],
            passed: vec![failed],
        };
        let warped = Warped {
            done: "warped",
            target: "FakeChest".into(),
            placed: Some(Placed {
                spot: auto.tried.spot(),
                live: true,
                auto: Some(auto),
                ice: None,
            }),
            yaw: None,
            thrown: None,
            fell: None,
        };
        assert_eq!(
            warped.to_string(),
            "warped left of FakeChest (where it stands live), auto's first to pass: use left\n  \
             use front   1.0,2.0,3.0          inside FakePot 9"
        );
    }

    #[test]
    fn a_warp_the_game_threw_back_says_where_link_ended_up() {
        let warped = Warped {
            done: "thrown back",
            target: "FakeChest".into(),
            placed: Some(Placed {
                spot: Spot::Side(Side::Front),
                live: true,
                auto: None,
                ice: None,
            }),
            yaw: Some(1.0),
            thrown: Some(Thrown {
                at: [-45.86, 118.4, 15.48],
                off: 93.04,
            }),
            fell: None,
        };
        assert_eq!(
            warped.to_string(),
            "thrown back by the game to -45.9,118.4,15.5, 93.0 m off the warp \
             front of FakeChest (where it stands live), facing it"
        );
        // A point under the floor, put back up on it.
        let onto_point = Warped {
            done: "thrown back",
            target: "-38,96,100".into(),
            placed: None,
            yaw: None,
            thrown: Some(Thrown {
                at: [-38.0, 104.8, 100.0],
                off: 0.0,
            }),
            fell: None,
        };
        assert_eq!(
            onto_point.to_string(),
            "thrown back by the game to -38.0,104.8,100.0, 0.0 m off the warp to -38,96,100"
        );
    }

    #[test]
    fn a_warp_says_that_link_fell_and_what_a_thing_is_frozen_in() {
        let onto = |placed, fell| Warped {
            done: "warped",
            target: "FakeKing".into(),
            placed,
            yaw: None,
            thrown: None,
            fell,
        };
        assert_eq!(
            onto(None, Some(20.04)).to_string(),
            "warped to FakeKing, then fell 20.0 m: nothing holds him there"
        );
        let beside = Placed {
            spot: Spot::Side(Side::Front),
            live: true,
            auto: None,
            ice: Some(7),
        };
        assert_eq!(
            onto(Some(beside), None).to_string(),
            "warped front of FakeKing (where it stands live), outside the red ice 7 it's frozen in"
        );
    }

    /// Whether Link at `from`, facing `yaw`, looks at `to`.
    fn looks_at(from: [f32; 3], yaw: f32, to: [f32; 3]) -> bool {
        let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
        let far = dx.hypot(dz);
        (from[0] + yaw.sin() * far - to[0]).abs() < 1e-4
            && (from[2] + yaw.cos() * far - to[2]).abs() < 1e-4
    }

    #[test]
    fn a_warp_beside_a_thing_faces_it_from_each_side() {
        let pose = Pose {
            at: [1.0, 2.0, 3.0],
            rotate: [0.0, 0.7, 0.0],
            scale: [1.0; 3],
        };
        for side in Side::value_variants() {
            let at = warp::landing_at(&pose, *side, AHEAD);
            let yaw = yaw("FakePot", &pose, at).unwrap();
            assert!(looks_at(at, yaw, pose.at), "{side:?}: {yaw}");
        }
        // In front of a thing facing +z, Link faces -z.
        let ahead = Pose {
            rotate: [0.0; 3],
            ..pose
        };
        let front = warp::landing_at(&ahead, Side::Front, AHEAD);
        let yaw = yaw("FakePot", &ahead, front).unwrap();
        assert!((yaw.abs() - PI).abs() < 1e-5, "{yaw}");
    }

    #[test]
    fn on_top_link_faces_the_way_the_thing_does() {
        // A quarter turn about +Y faces a chest -X.
        let chest = Pose {
            at: [1.0, 2.0, 3.0],
            rotate: [0.0, FRAC_PI_2, 0.0],
            scale: [1.0; 3],
        };
        let yaw = yaw("FakeChest", &chest, top(chest.at, CHEST)).unwrap();
        assert!((yaw + FRAC_PI_2).abs() < 1e-5, "{yaw}");
        let under = below(chest.at, CHEST, Some(-5.0)).unwrap();
        assert_eq!(super::yaw("FakeChest", &chest, under), Some(yaw));
        // One facing straight up has no way to face: Link keeps his.
        let up = Pose {
            rotate: [-FRAC_PI_2, 0.0, 0.0],
            ..chest
        };
        assert_eq!(super::yaw("FakeChest", &up, top(up.at, CHEST)), None);
    }

    #[test]
    fn a_warp_says_it_faces_the_thing() {
        let warped = Warped {
            done: "warped",
            target: "FakeChest".into(),
            placed: Some(Placed {
                spot: Spot::Side(Side::Front),
                live: false,
                auto: None,
                ice: None,
            }),
            yaw: Some(1.0),
            thrown: None,
            fell: None,
        };
        assert_eq!(
            warped.to_string(),
            "warped front of FakeChest (where it stands placed), facing it"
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

    /// A small chest's body, made up: a metre wide, 0.8 m deep and high.
    const CHEST: Body = Body {
        min: [-0.5, 0.0, -0.4],
        max: [0.5, 0.8, 0.4],
    };

    /// A footprint from (`x0`, `z0`) to (`x1`, `z1`), from the floor to
    /// `high`.
    fn solid(name: &str, hash: u64, [x0, z0, x1, z1]: [f32; 4], high: f32) -> Solid {
        Solid {
            name: name.into(),
            hash: Some(hash),
            ring: vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]],
            low: 0.0,
            high,
        }
    }

    /// Where `auto` lands by `thing` on floor `rings`, among `solids`.
    fn chosen(
        thing: &Placement,
        rings: &[Vec<[f32; 3]>],
        solids: Vec<Solid>,
        body: Option<Body>,
    ) -> Result<Chosen, Refused> {
        let mut level = Level::new("FakeMap", mesh(rings), vec![thing.clone()]);
        level.solids = solids;
        choose(&Sight::bare(&level), thing, thing.pose.at, body, None)
    }

    #[test]
    fn auto_lands_a_chest_at_its_use_spot_on_the_side_it_opens_from() {
        needs_names!();
        let floor = [quad(-4.0, -4.0, 4.0, 4.0, 0.0)];
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(1), [0.0; 3]);
        let got = chosen(&chest, &floor, vec![], Some(CHEST)).unwrap();
        assert_eq!(got.tried, Try::Use(Side::Front));
        // 0.8 m in front, where `use` presses A, and the warp's lift over it.
        assert_eq!(got.at, [0.0, LIFT, 0.8]);
        assert!(got.passed.is_empty(), "{:?}", got.passed);
        // A big chest opens from the other side of its pose's front.
        let big = turned(actor::OBJ_T_BOX_A_02, Some(2), [0.0; 3], [0.0, 0.7, 0.0]);
        let got = chosen(&big, &floor, vec![], Some(CHEST)).unwrap();
        assert_eq!(got.tried, Try::Use(Side::Front));
        let Some(Act::Face { stand }) = kinds::kind_of(&big.name).and_then(|k| k.act) else {
            panic!("a big chest is faced");
        };
        let faced = warp::facing(&big.name, &big.pose);
        assert_eq!(got.at, warp::landing_at(&faced, Side::Front, stand));
        assert_ne!(got.at, warp::landing_at(&big.pose, Side::Front, stand));
        // Placed a little over the floor, Link lands there and drops: his
        // spot is judged at his feet, not at the warp's lift over them.
        let raised = placed(actor::OBJ_T_BOX_A_01, Some(3), [0.0, 0.4, 0.0]);
        let got = chosen(&raised, &floor, vec![], Some(CHEST)).unwrap();
        assert_eq!(got.tried, Try::Use(Side::Front));
    }

    #[test]
    fn auto_lands_by_a_chest_over_a_void_on_the_first_side_with_floor() {
        needs_names!();
        // Floor up to 0.4 m past the chest's middle, so its front (+Z) and
        // its left (+X) hang over nothing, and its right has floor.
        let floor = [quad(-4.0, -4.0, 0.4, 0.4, 0.0)];
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(1), [0.0; 3]);
        let got = chosen(&chest, &floor, vec![], Some(CHEST)).unwrap();
        assert_eq!(got.tried, Try::Use(Side::Right));
        assert_eq!(got.at, [-0.8, LIFT, 0.0]);
        let passed: Vec<Try> = got.passed.iter().map(|f| f.tried).collect();
        assert_eq!(passed, [Try::Use(Side::Front), Try::Use(Side::Left)]);
        for failed in &got.passed {
            assert_eq!(failed.why, "out of bounds (nothing under him)");
        }
    }

    #[test]
    fn auto_skips_a_use_spot_inside_a_pot() {
        needs_names!();
        let floor = [quad(-4.0, -4.0, 4.0, 4.0, 0.0)];
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(1), [0.0; 3]);
        // A pot on the chest's front spot, and the chest's own footprint,
        // which its use spots stand within Link's girth of.
        let pot = solid("FakePot", 9, [-0.2, 0.6, 0.2, 1.0], 0.6);
        let own = solid(actor::OBJ_T_BOX_A_01, 1, [-0.5, -0.4, 0.5, 0.4], 0.8);
        let got = chosen(&chest, &floor, vec![pot, own], Some(CHEST)).unwrap();
        assert_eq!(got.tried, Try::Use(Side::Left));
        assert_eq!(got.passed.len(), 1);
        assert_eq!(got.passed[0].why, "inside FakePot 9");
    }

    #[test]
    fn auto_starts_at_the_top_of_a_thing_use_doesnt_know() {
        // The floor, and the block's top face, which the map holds as floor.
        let floor = [
            quad(-4.0, -4.0, 4.0, 4.0, 0.0),
            quad(-0.75, -0.75, 0.75, 0.75, 1.5),
        ];
        let block = placed("FakeBlock", Some(3), [0.0; 3]);
        let got = chosen(&block, &floor, vec![], Some(BLOCK)).unwrap();
        assert_eq!(got.tried, Try::At(Spot::Top));
        assert_eq!(got.at, top([0.0; 3], BLOCK));
    }

    /// The 7 m rock in Ganon's Castle has floor on its top, up by the
    /// ceiling: Link goes beside it, and up there only with no side left.
    #[test]
    fn auto_lands_beside_a_thing_too_tall_to_climb() {
        let tall = Body {
            max: [0.75, 7.4, 0.75],
            ..BLOCK
        };
        let top = quad(-0.75, -0.75, 0.75, 0.75, 7.4);
        let ground = quad(-4.0, -4.0, 4.0, 4.0, 0.0);
        let rock = placed("FakeBlock", Some(4), [0.0; 3]);
        let got = chosen(&rock, &[ground, top.clone()], vec![], Some(tall)).unwrap();
        assert_eq!(got.tried, Try::At(Spot::Side(Side::Front)));
        let got = chosen(&rock, &[top], vec![], Some(tall)).unwrap();
        assert_eq!(got.tried, Try::At(Spot::Top));
    }

    /// The Domain's shopkeeper faces away from his counter: a spot by his
    /// front is behind it, and the game puts Link back out of the shop.
    #[test]
    fn auto_lands_at_a_shops_counter_before_its_keepers_front() {
        let floor = [quad(-4.0, -4.0, 4.0, 4.0, 0.0)];
        let keeper = placed("FakeKeeper", Some(8), [0.0; 3]);
        let level = Level::new("FakeMap", mesh(&floor), vec![keeper.clone()]);
        let counter = Some([0.2, 0.0, -1.5]);
        let sight = Sight::bare(&level);
        let got = choose(&sight, &keeper, [0.0; 3], None, counter).unwrap();
        assert_eq!(got.tried, Try::Counter(Side::Back));
        assert_eq!(got.at, [0.2, LIFT, -1.5]);
        assert_eq!(got.tried.spot(), Spot::Side(Side::Back));
    }

    #[test]
    fn auto_drops_a_side_onto_the_floor_under_a_thing_on_a_wall() {
        // A thing hung 1 m up a wall: its sides at its height are over the
        // floor, where Link lands and drops to.
        let floor = [quad(-4.0, -4.0, 4.0, 4.0, 0.0)];
        let spider = placed("FakeSpider", Some(5), [0.0, 1.0, 0.0]);
        let got = chosen(&spider, &floor, vec![], None).unwrap();
        assert_eq!(got.tried, Try::At(Spot::Side(Side::Front)));
        let side = warp::landing_at(&spider.pose, Side::Front, AHEAD);
        assert_eq!(got.at, [side[0], LIFT, side[2]]);
        // One high up: its floor is a fall away from it, not beside it.
        let high = placed("FakeSpider", Some(6), [0.0, 5.0, 0.0]);
        assert!(chosen(&high, &floor, vec![], None).is_err());
    }

    #[test]
    fn auto_refuses_when_nothing_passes_and_says_why_each_failed() {
        needs_names!();
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(77), [0.0; 3]);
        let refused = chosen(&chest, &[], vec![], Some(CHEST)).unwrap_err();
        let tried: Vec<String> = refused.failed.iter().map(|f| f.tried.to_string()).collect();
        assert_eq!(
            tried,
            [
                "use front",
                "use left",
                "use right",
                "use back",
                "top",
                "front",
                "left",
                "right",
                "back",
                "below"
            ]
        );
        let said = refused.to_string();
        assert!(
            said.starts_with("no spot by 77 passes:\n  use front "),
            "{said}"
        );
        assert_eq!(said.matches("out of bounds (nothing under him)").count(), 9);
        assert!(
            said.ends_with("below       -                    no floor under it"),
            "{said}"
        );
        // Asked for, its front lands there all the same.
        let pose = chest.pose;
        let front = Spot::Side(Side::Front);
        let no_floor = |_| -> Result<Option<f32>> { unreachable!("a side reads no floor") };
        let at = asked(&chest.name, &pose, front, Some(CHEST), no_floor).unwrap();
        assert_eq!(at, warp::landing_at(&pose, Side::Front, ahead(Some(CHEST))));
    }

    #[test]
    fn spots_are_auto_then_sides_four_then_top_and_below_by_their_words() {
        let names: Vec<String> = Spot::value_variants().iter().map(|s| s.name()).collect();
        assert_eq!(
            names,
            ["auto", "front", "back", "left", "right", "top", "below"]
        );
        assert_eq!(Spot::default(), Spot::Auto);
        assert_eq!(Spot::from_str("top", false), Ok(Spot::Top));
        assert_eq!(Spot::from_str("left", false), Ok(Spot::Side(Side::Left)));
        let json = serde_json::to_string(&Spot::Side(Side::Back)).unwrap();
        assert_eq!(json, "\"back\"");
        // The app's words are the command line's, each read back as itself.
        for &spot in Spot::value_variants() {
            let json = serde_json::to_string(&spot).unwrap();
            assert_eq!(serde_json::from_str::<Spot>(&json).unwrap(), spot);
        }
    }
}

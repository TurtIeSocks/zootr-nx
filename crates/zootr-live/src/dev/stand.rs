//! `dev warp HASH --side`: where Link lands beside a placed actor, from
//! where its live actor stands now (a pushed block has moved off its
//! placement) and clear of its collision body: a front warp at the fixed
//! 2 m shoved a Ganon's Castle statue 1.15 m (2026-12-02). `top` lands on
//! its top face, `below` on the floor under it, refused when it rests on
//! that floor. `auto`, the default, tries the spot `use` stands at, then
//! those, and lands on the first that `dev where` judges in bounds.

use std::fmt;
use std::path::Path;

use std::sync::LazyLock;

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use clap::builder::PossibleValue;
use ounce_formats::Romfs;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::Dev;
use super::body::{self, Body};
use super::evidence;
use super::timing::timed;
use crate::checks::flat;
use crate::live::Memory;
use crate::nav::bounds::{Sight, Verdict};
use crate::nav::shape::Solid;
use crate::nav::{Level, act, clear, kept, kinds};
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
/// How far a side warp drops to the floor under it and still lands beside
/// the thing, in m: past it, Link falls away from it.
const DROP: f32 = 2.0;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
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
    At(Spot),
}

impl Try {
    /// The spot a warp lands at for it.
    pub fn spot(self) -> Spot {
        match self {
            Try::Use(side) => Spot::Side(side),
            Try::At(spot) => spot,
        }
    }
}

impl fmt::Display for Try {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Try::Use(side) => write!(f, "use {}", Spot::Side(*side)),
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
        let at = self.at.map_or("-".into(), crate::checks::xyz);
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
/// `body`, on the level `sight` judges: the first spot that passes of the
/// spots `use` stands at, front first (for a thing it faces or breaks),
/// its top, its four sides clear of its body, then the floor under it. A
/// spot passes when `dev where` doesn't judge it out of bounds, it isn't
/// inside another placed solid, and a use spot has floor at the thing's
/// level ([`act::footed`]).
pub fn choose(
    sight: &Sight,
    placed: &Placement,
    at: [f32; 3],
    body: Option<Body>,
) -> Result<Chosen, Refused> {
    let graph = sight.graph();
    let pose = Pose { at, ..placed.pose };
    let thing = Placement {
        pose,
        ..placed.clone()
    };
    let mut spots: Vec<(Try, Result<[f32; 3], String>)> = vec![];
    let act = kinds::kind_of(&placed.name).and_then(|k| k.act);
    for (side, p) in act.map_or(vec![], |a| act::use_spots(&thing, a, Side::Front, &[])) {
        spots.push((Try::Use(side), Ok(p)));
    }
    if let Some(body) = body {
        spots.push((Try::At(Spot::Top), Ok(top(at, body))));
    }
    let faced = warp::facing(&placed.name, &pose);
    // A side of a thing hung on a wall is over the floor, where Link drops
    // to: it's judged there, under the warp's lift.
    for side in warp::sides_from(Side::Front) {
        let p = warp::landing_at(&faced, side, ahead(body));
        let p = (graph.floor_under(p, DROP + LIFT, |_| true))
            .map_or(p, |s| [p[0], s.at[1] + LIFT, p[2]]);
        spots.push((Try::At(Spot::Side(side)), Ok(p)));
    }
    if let Some(body) = body {
        let under = [at[0], at[1] + body.min[1] - 0.05, at[2]];
        let floor = (graph.floor_under(under, DOWN, |_| true)).map(|s| s.at[1]);
        let p = below(at, body, floor).map_err(|e| e.to_string());
        spots.push((Try::At(Spot::Below), p));
    }
    let own = |s: &Solid| {
        s.hash.is_some() && s.hash == placed.hash
            || s.name == placed.name && s.holds([at[0], at[2]])
    };
    // Each spot is judged where Link's feet are asked for, under the lift
    // every warp adds: he lands over it and drops onto it.
    let why = |tried: Try, p: [f32; 3]| {
        let feet = [p[0], p[1] - LIFT, p[2]];
        let verdict = sight.at(feet).verdict;
        if let Verdict::OutOfBounds(_) = verdict {
            return Some(verdict.to_string());
        }
        if let Some(s) = clear::standing_in(graph, feet, own) {
            let hash = s.hash.map(|h| format!(" {h}")).unwrap_or_default();
            return Some(format!("inside {}{hash}", s.name));
        }
        let footed = !matches!(tried, Try::Use(_)) || act::footed(graph, at[1], p);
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
}

impl fmt::Display for Warped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self { done, target, .. } = self;
        match &self.placed {
            None => write!(f, "{done} beside {target}"),
            Some(Placed { spot, live, auto }) => {
                let from = if *live { "live" } else { "placed" };
                let words = spot.words();
                let by = format!("{words} {target} (where it stands {from})");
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
                if let Some(Chosen { tried, passed, .. }) = auto {
                    write!(f, ", auto's first to pass: {tried}")?;
                    for failed in passed {
                        write!(f, "\n  {failed}")?;
                    }
                }
                Ok(())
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
    if body.is_none() && matches!(spot, Spot::Top | Spot::Below) {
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
        let (at, auto) = match spot {
            Spot::Auto => {
                let level = timed("level", || kept::floored(dev, romfs, game))?;
                let sight = timed("sight", || Sight::physical(romfs, &level))?;
                let chosen = choose(&sight, &placed, pose.at, body)?;
                (chosen.at, Some(chosen))
            }
            asked_for => {
                let floor = |under| {
                    let level = Level::read(dev, romfs, game)?;
                    Ok((level.graph().floor_under(under, DOWN, |_| true)).map(|s| s.at[1]))
                };
                let at = asked(&placed.name, &pose, asked_for, body, floor)
                    .with_context(|| format!("{} {target}", asked_for.words()))?;
                (at, None)
            }
        };
        let yaw = yaw(&placed.name, &pose, at);
        let done = timed("warp", || dev.warp_facing(at, yaw))?;
        let thrown = timed("watch", || dev.thrown_back(at))?.map(|here| Thrown {
            at: here,
            off: flat(here, at),
        });
        Ok(Warped {
            done: thrown.map_or(done, |_| "thrown back"),
            target,
            placed: Some(Placed {
                spot: auto.as_ref().map_or(spot, |c| c.tried.spot()),
                live: live.is_some(),
                auto,
            }),
            yaw,
            thrown,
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
            yaw: None,
            thrown: None,
        });
    }
    aim(romfs, &dev.state()?.map, target, spot)?.land(dev, romfs, game)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use super::*;
    use crate::known::actor;
    use crate::nav::fixture::{mesh, placed, quad, turned};
    use crate::nav::kinds::Act;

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
        };
        assert_eq!(by_spot.to_string(), "warped beside 1,2,3");
        let by_actor = |spot, live| {
            let placed = Some(Placed {
                spot,
                live,
                auto: None,
            });
            let target = "FakeBlock".into();
            Warped {
                done: "warped",
                target,
                placed,
                yaw: None,
                thrown: None,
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
            }),
            yaw: None,
            thrown: None,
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
            }),
            yaw: Some(1.0),
            thrown: Some(Thrown {
                at: [-45.86, 118.4, 15.48],
                off: 93.04,
            }),
        };
        assert_eq!(
            warped.to_string(),
            "thrown back by the game to -45.9,118.4,15.5, 93.0 m off the warp \
             front of FakeChest (where it stands live), facing it"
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
            }),
            yaw: Some(1.0),
            thrown: None,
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
        choose(&Sight::bare(&level), thing, thing.pose.at, body)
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

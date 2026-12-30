//! `use`: stand where a placement's kind needs, face it, then press A or
//! walk through, and see whether anything came of it.

use std::fmt;
use std::path::PathBuf;

use anyhow::{Context, Result};
use ounce_formats::vec3::{dist, flat};
use serde::Serialize;

use ounce_romfs::Romfs;

use super::drive::{Drive, SLIDE, SPEED, Sense, TAP_MS};
use super::here;
use super::went::{Done, Reason, Went};
use crate::dev::{Dev, camera};
use crate::gear;
use crate::live::Memory;
use crate::play::Input;
use crate::target::Target;
use zootr_derive::nav::clockwise;
use zootr_derive::nav::graph::Graph;
use zootr_derive::nav::kinds::{self, Act, Blow};
use zootr_derive::nav::route;
use zootr_derive::nav::{Level, flat_dir};
use zootr_game::placed::Placement;
use zootr_game::warp::{self, Side};

/// How near the spot Link stands, in m.
const STAND: f32 = 0.4;
/// How near a thing Link still faces it and presses A, or how near a door's
/// spot he still walks through it, when the walk is blocked, in m. A
/// chest's own lid can stop him short of the spot with the game already
/// offering "Open" (a big chest's 1.3 m off its middle), and a door's frame
/// short of the door (0.8 m at Mido's).
const REACH: f32 = 1.5;

/// What came of using a placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// A text box or a scene started.
    Event,
    /// Link stands past the door, or the door's map loads.
    Entered,
    /// Nothing started.
    Nothing,
}

said!(Touch {
    Event => "event",
    Entered => "entered",
    Nothing => "nothing",
});

/// A use: what came of it, the walk to the spot and a frame of the game
/// after it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Used {
    pub name: String,
    pub hash: Option<u64>,
    pub result: Touch,
    pub went: Went,
    /// Quarter hearts Link lost on the way and at it: something attacking,
    /// when it came to nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hurt: Option<i32>,
    /// The side of a thing to face Link faced it from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    pub shot: Option<PathBuf>,
    /// Whether Link got close enough to act on it: a dive's is where he is.
    #[serde(skip)]
    pub reached: bool,
}

impl fmt::Display for Used {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "use {}", self.name)?;
        if let Some(hash) = self.hash {
            write!(f, " {hash}")?;
        }
        write!(f, ": {}\nwalk: {}", self.result, self.went)?;
        if let Some(q) = self.hurt {
            write!(f, "\nhurt: {} hearts", q as f32 / 4.0)?;
        }
        if let Some(shot) = &self.shot {
            write!(f, "\nframe: {}", shot.display())?;
        }
        Ok(())
    }
}

/// How near a spot to face from the floor at its holder's level must come,
/// in m. Mido's back chests stop 0.45 m off theirs and still open.
const FOOTED: f32 = 0.5;

/// The spot to stand at to use `placement` by `act` over `graph`, for Link
/// at `link`. A thing to face is faced from its front, unless clutter or a
/// ledge leaves no floor near that at its level (Mido's front chests), then
/// from the first other side with some. A side with floor Link can walk to
/// comes before one he can't (a gap between paired boxes).
fn stand(graph: &Graph, placement: &Placement, act: Act, link: [f32; 3]) -> [f32; 3] {
    stand_from(graph, placement, act, link, Side::Front, &[]).1
}

/// [`stand`], trying the `first` side, then `then`'s, before the others, with the side a
/// thing to face is faced from.
pub(super) fn stand_from(
    graph: &Graph,
    placement: &Placement,
    act: Act,
    link: [f32; 3],
    first: Side,
    then: &[Side],
) -> (Option<Side>, [f32; 3]) {
    let at = placement.pose.at;
    match act {
        Act::Face { .. } | Act::Break { .. } | Act::Shake { .. } => {
            let footed = |p: &[f32; 3]| footed(graph, at[1], *p);
            let walked = |p: &[f32; 3]| route::plan(graph, link, *p).is_ok();
            let sides = use_spots(placement, act, first, then);
            let found = (sides.iter().find(|(_, p)| footed(p) && walked(p)))
                .or_else(|| sides.iter().find(|(_, p)| footed(p)));
            let (side, spot) = *found.unwrap_or(&sides[0]);
            (Some(side), spot)
        }
        Act::Through { stand } => {
            let [ux, uz] = flat_dir(at, link);
            (None, [at[0] + ux * stand, at[1], at[2] + uz * stand])
        }
        Act::Over => (None, at),
    }
}

/// The spots Link stands at to act on `placement` by `act`, by its sides
/// as it faces ([`warp::facing`]), `first` first, then `then`'s, then the
/// others: none for a thing walked through or over. The Master Sword has
/// only its front: from the other sides the game offers nothing (Mac,
/// 2026-12-23).
pub(crate) fn use_spots(
    placement: &Placement,
    act: Act,
    first: Side,
    then: &[Side],
) -> Vec<(Side, [f32; 3])> {
    let (Act::Face { stand } | Act::Break { stand, .. } | Act::Shake { stand, .. }) = act else {
        return vec![];
    };
    let pose = warp::facing(&placement.name, &placement.pose);
    let only = kinds::is_pedestal(&placement.name).then_some(Side::Front);
    (warp::ranked(first, then))
        .filter(|side| only.is_none_or(|o| o == *side))
        .map(|side| (side, warp::landing_at(&pose, side, stand)))
        .collect()
}

/// Whether `p` has floor within [`FOOTED`] of it at height `y`, its
/// holder's level.
pub(crate) fn footed(graph: &Graph, y: f32, p: [f32; 3]) -> bool {
    let level = [p[0], y, p[2]];
    (graph.locate(level)).is_some_and(|s| dist(s.at, level) <= FOOTED)
}

/// Whether a walk got Link close enough to act: he arrived, or it stopped
/// `short` m from where he acts, at most `reach`, blocked or with no route.
/// A holder on floor the navmesh leaves out (the Well's chest on its
/// Lens of Truth crypt) has no route to it, and its straight push stops
/// short of the arrival circle, yet A opens it from 0.8 m (Mac,
/// 2026-11-16).
fn within_reach(went: &Went, short: Option<f32>, reach: f32) -> bool {
    let near = matches!(went.reason, Some(Reason::Blocked | Reason::NoRoute));
    went.result == Done::Arrived || (near && short.is_some_and(|d| d <= reach))
}

/// How `use` acts on `placement`, or why it can't.
pub(super) fn act_of(placement: &Placement) -> Result<Act> {
    let name = &placement.name;
    kinds::kind_of(name).and_then(|k| k.act).with_context(|| {
        let pointer = kinds::climbs(name).then_some(kinds::USE_SAYS);
        let said = format!("{name} isn't something `use` knows how to use");
        match pointer {
            Some(pointer) => format!("{said}: {pointer}"),
            None => said,
        }
    })
}

/// The spot `use` walks to for `placement` over `graph`, for Link at `link`.
pub fn spot(graph: &Graph, placement: &Placement, link: [f32; 3]) -> Result<[f32; 3]> {
    Ok(stand(graph, placement, act_of(placement)?, link))
}

/// The frame of using `what`, a placement's hash or a loose drop's name,
/// in a folder of its own.
pub fn frame(what: impl fmt::Display) -> Result<PathBuf> {
    let dir = crate::play::folder("play", &format!("use {what}"))?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join(format!("use-{what}.png")))
}

impl<S: Sense, I: Input> Drive<'_, S, I> {
    /// Break the thing at `at` by holding each of `by` in turn, Link
    /// facing it, then step onto its spot and press A to take what it
    /// dropped there. A floor rupee is taken by the step, but a stand-in
    /// lies there under "Take" until A (Mac, 2026-11-14). No ZL between
    /// the blows: it would turn him to an enemy in reach.
    fn smash(&mut self, at: [f32; 3], by: Blow) -> Result<Touch> {
        self.face(at)?;
        // The camera behind him, so a run-up's stick runs where he faces:
        // `face` leaves it where it was when he already faced `at`, and the
        // box's roll went off sideways and climbed it (Mac, 2026-11-14).
        self.input.press("ZL")?;
        std::thread::sleep(self.settle);
        self.deal(by)?;
        self.steer_at(at)?;
        if !self.sense.state()?.event {
            self.input.press("A")?;
        }
        self.event()
    }

    /// Run at the thing at `at` with `by`, squared up to it: a trunk is
    /// narrow, and from as far off as [`Drive::face`] allows, two rolls of
    /// four went past it (Hyrule Field, other machine, 2026-12-29).
    fn bonk(&mut self, at: [f32; 3], stand: f32, by: Blow) -> Result<()> {
        self.face(at)?;
        self.sense.square_up(&mut *self.input, at)?;
        let Some((&(run, ms), roll)) = by.split_first() else {
            return Ok(());
        };
        let off = flat(self.sense.link()?, at);
        self.input.hold(run, run_up(ms, off - stand))?;
        self.deal(roll)
    }

    /// Hold each of `by` in turn, then wait for Link to stop.
    pub(crate) fn deal(&mut self, by: Blow) -> Result<()> {
        for &(buttons, ms) in by {
            self.input.hold(buttons, ms)?;
        }
        std::thread::sleep(self.settle);
        Ok(())
    }

    /// Whether an event started within the wait.
    fn event(&self) -> Result<Touch> {
        Ok(if self.watch(|s| s.event)? {
            Touch::Event
        } else {
            Touch::Nothing
        })
    }

    /// Walk to the spot `placement` needs and use it, saving a frame of
    /// what came of it as `shot`, when given.
    pub fn touch(
        &mut self,
        graph: &Graph,
        placement: &Placement,
        shot: impl Into<Option<PathBuf>>,
    ) -> Result<Used> {
        let act = act_of(placement)?;
        let hearts = self.sense.hearts()?;
        let link = self.sense.link()?;
        let (side, spot) = stand_from(graph, placement, act, link, self.side, &self.then);
        let went = if self.here {
            Went::here()
        } else {
            self.walk(graph, spot, STAND)?
        };
        // Stopped short of reach but near: slide round what stopped him.
        let near = dist(self.sense.link()?, placement.pose.at);
        let went = match (went.reason, act) {
            (Some(Reason::Blocked | Reason::NoRoute), Act::Face { .. })
                if near > REACH && near <= SLIDE =>
            {
                self.slide(went, spot, STAND)?
            }
            _ => went,
        };
        // Blocked within reach is as good as there: a chest's lid or a
        // door's frame can stop Link short of his spot.
        let off = dist(self.sense.link()?, placement.pose.at);
        let (short, reach) = match act {
            // A roll's run-up starts further off than REACH, and so does a
            // talk with someone as big as Medigoron.
            Act::Face { stand } | Act::Break { stand, .. } | Act::Shake { stand, .. } => {
                (Some(off), REACH.max(stand))
            }
            _ => (went.left, REACH),
        };
        let reached = within_reach(&went, short, reach);
        let result = match (went.result, act) {
            (_, Act::Face { stand }) if reached => {
                if self.here {
                    // One tap: the camera the warp left behind him stays
                    // only until he turns. A talks from 30 degrees off.
                    self.steer(placement.pose.at, TAP_MS)?;
                } else {
                    // Again after closing in: a push into a person slides
                    // Link round them, and Anju's "Talk" stayed hidden
                    // with him turned away (other machine, 2026-11-17).
                    self.face(placement.pose.at)?;
                    self.close_in(placement.pose.at, stand)?;
                    self.face(placement.pose.at)?;
                }
                self.input.press("A")?;
                self.event()?
            }
            (_, Act::Break { by, .. }) if reached => self.smash(placement.pose.at, by)?,
            (_, Act::Shake { stand, by }) if reached => {
                self.bonk(placement.pose.at, stand, by)?;
                self.event()?
            }
            (_, Act::Through { .. }) if reached => self.through(placement.pose.at, spot)?,
            (Done::Arrived, Act::Over) => self.event()?,
            // Walking onto an item starts its event before the walk is over.
            (_, Act::Over) if went.reason == Some(Reason::Event) => Touch::Event,
            _ => Touch::Nothing,
        };
        let used = self.used(placement, result, went, hearts, side, shot)?;
        Ok(Used { reached, ..used })
    }

    /// Hold `button` for `ms` where Link is, and watch for what it starts
    /// on `placement`: a dive straight down onto it.
    pub(super) fn hold_on(
        &mut self,
        placement: &Placement,
        button: &str,
        ms: u64,
        shot: impl Into<Option<PathBuf>>,
    ) -> Result<Used> {
        let hearts = self.sense.hearts()?;
        self.input.hold(button, ms)?;
        let result = self.event()?;
        self.used(placement, result, Went::here(), hearts, None, shot)
    }

    /// What came of using `placement`, with the hearts lost since Link had
    /// `hearts`, and a frame saved as `shot`, when given.
    fn used(
        &mut self,
        placement: &Placement,
        result: Touch,
        went: Went,
        hearts: i32,
        side: Option<Side>,
        shot: impl Into<Option<PathBuf>>,
    ) -> Result<Used> {
        let lost = hearts - self.sense.hearts()?;
        Ok(Used {
            name: placement.name.clone(),
            hash: placement.hash,
            result,
            went,
            hurt: (lost > 0).then_some(lost),
            reached: true,
            side,
            shot: shot.into().filter(|s| self.input.shot(s).is_ok()),
        })
    }
}

/// `use`: walk to the spot the placement with `hash` needs in Link's map,
/// and use it.
pub fn used<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    hash: u64,
) -> Result<Used> {
    let level = here::level(dev, romfs)?;
    let placement = level.placement(hash)?;
    used_in(dev, input, &level, placement, Some(frame(hash)?))
}

/// [`used`] on `placement` in `level`, Link's, saving a frame as `shot` when given.
pub(crate) fn used_in<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    level: &Level,
    placement: &Placement,
    shot: Option<PathBuf>,
) -> Result<Used> {
    Drive::new(dev, input).touch(&level.graph(), placement, shot)
}

/// The least a run-up runs before its roll, in ms: [`kinds::ROLL`]'s.
const LEAST_RUN: f32 = 100.0;

/// How long to run up from `further` m past the spot a run-up of `ms` is
/// for, so the roll starts as far off as it would from there. The taps that
/// square Link up walk him nearer, and a run-up as long as ever had him up
/// against the trunk before he rolled (other machine, 2026-12-29).
fn run_up(ms: u64, further: f32) -> u64 {
    (ms as f32 + further / SPEED * 1000.0).max(LEAST_RUN) as u64
}

/// How far off `target` `face` may leave Link, in degrees: finer than the
/// stick's eighths, which turn him by 45.
const FINE: f32 = 4.0;
/// How many turns `face` makes: near a target, the taps' few steps move its
/// bearing.
const FINE_TURNS: usize = 3;

/// Whether Link `astray` degrees off a target faces it.
fn faces(astray: f32) -> bool {
    astray <= FINE
}

/// Whether Link faces `target` after [`faced`] aimed at it, and how far
/// off it he stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Faced {
    pub target: String,
    pub facing: bool,
    /// Flat distance to it, in m.
    pub off: f32,
    /// Link swam at the surface.
    pub swimming: bool,
    /// How far the taps turned him, in degrees.
    pub turned: f32,
    /// How far his facing is off the target after, in degrees.
    pub astray: f32,
}

impl fmt::Display for Faced {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = if self.facing { "facing" } else { "not facing" };
        write!(f, "{word} {}, {:.1} m off", self.target, self.off)?;
        write!(f, ", {:.0} deg off his facing", self.astray)?;
        match self.swimming {
            true => write!(f, ", swimming"),
            false => Ok(()),
        }
    }
}

/// Up to [`FINE_TURNS`] turns by the camera ([`camera::face`]) until Link
/// faces `at` within [`FINE`] degrees: how far off his facing it is after,
/// in degrees. Once even when he faces it already, so the camera ends behind
/// him and the stick is his. Never by ZL: it turned him to an enemy in
/// reach, up to 170 degrees off (Hyrule Field, 2026-12-23).
pub(crate) fn square_up<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    at: [f32; 3],
) -> Result<f32> {
    let mut astray = 0.0;
    for _ in 0..FINE_TURNS {
        camera::face(dev, input, at)?;
        astray = clockwise(dev.yaw()?, dev.link()?, at).abs().to_degrees();
        if faces(astray) {
            break;
        }
    }
    Ok(astray)
}

/// [`square_up`] to `target`: whether Link faces it, and how far off it is,
/// flat. Afloat it's the same: the game's heading was his actor's in
/// all 24 turns of a run there (Mac, 2026-12-23).
pub fn faced<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    target: &Target,
) -> Result<Faced> {
    let picked = target.picked(dev, romfs)?;
    let at = picked.now(dev, picked.spot(dev, romfs)?)?;
    let level = here::level(dev, romfs)?;
    let swimming = !gear::iron(dev)? && level.graph().in_water(dev.link()?);
    let before = dev.yaw()?;
    let astray = square_up(dev, input, at)?;
    let (after, link) = (dev.yaw()?, dev.link()?);
    Ok(Faced {
        target: target.to_string(),
        facing: faces(astray),
        off: flat(link, at),
        swimming,
        turned: clockwise(after, [0.0; 3], [before.sin(), 0.0, before.cos()])
            .abs()
            .to_degrees(),
        astray,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::sim::{self, Eyes, touched};
    use std::path::Path;
    use zootr_derive::nav::fixture::{mesh, placed, quad};
    use zootr_derive::nav::graph::step_up;
    use zootr_derive::nav::kinds::{BONK, ROLL, SWORD, THROW};
    use zootr_game::known::actor;
    use zootr_game::warp::Side;

    #[test]
    fn a_ladder_or_a_wall_is_refused_with_a_pointer_to_climb_and_a_pot_without() {
        let refusal = |name| {
            format!(
                "{:#}",
                act_of(&placed(name, Some(1), [0.0; 3])).unwrap_err()
            )
        };
        for name in ["Obj_FakeLadder", "Land_FakeIvyClimbable_A_01"] {
            let said = refusal(name);
            assert!(
                said.contains("isn't something `use` knows how to use"),
                "{said}"
            );
            assert!(said.ends_with("`climb` takes it"), "{said}");
        }
        let tree = refusal("Obj_FakeDekuTree");
        assert!(tree.ends_with("`use` knows how to use"), "{tree}");
    }

    /// `face` said facing with Link 17 degrees off: the stick's eighths
    /// had him within 20 (2026-12-07).
    #[test]
    fn facing_is_within_a_few_degrees() {
        assert!(faces(3.0));
        assert!(!faces(17.0));
    }

    /// An A press starts an event when Link faces -Z.
    fn answers_to_the_north(eyes: &Eyes) {
        eyes.0.borrow_mut().after_press = Some(Box::new(|w| {
            w.event |= w.presses.last().is_some_and(|b| b == "A") && w.yaw.cos() < -0.9;
        }));
    }

    #[test]
    fn a_chest_fronting_clutter_is_used_from_a_side_with_floor() {
        // A chest at the origin facing +Z. Clutter 0.8 m up covers its
        // front and left, the floor at its level lies to its right.
        let room = mesh(&[
            quad(-3.0, -3.0, -0.5, 3.0, 0.0),
            quad(-0.5, 0.3, 3.0, 3.0, 0.8),
        ]);
        let graph = Graph::build(&room, &[], step_up());
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(1), [0.0; 3]);
        let face = Act::Face { stand: 0.8 };
        let at = stand(&graph, &chest, face, [0.0; 3]);
        assert_eq!(at, warp::landing_at(&chest.pose, Side::Right, 0.8));
        // One in the open is used from its front.
        let open = placed(actor::OBJ_T_BOX_A_01, Some(2), [-1.5, 0.0, -1.5]);
        let at = stand(&graph, &open, face, [0.0; 3]);
        assert_eq!(at, warp::landing_at(&open.pose, Side::Front, 0.8));
        // A big chest turns the other way round.
        let mut big = placed(actor::OBJ_T_BOX_A_02, Some(3), [-1.5, 0.0, -1.5]);
        big.pose.rotate = [0.0, 0.7, 0.0];
        let at = stand(&graph, &big, face, [0.0; 3]);
        let faced = warp::facing(&big.name, &big.pose);
        assert_eq!(at, warp::landing_at(&faced, Side::Front, 0.8));
        assert_ne!(at, warp::landing_at(&big.pose, Side::Front, 0.8));
    }

    #[test]
    fn a_box_is_rolled_into_from_a_side_link_can_walk_to() {
        // A box at the origin. Its left run-up lies on a patch of floor no
        // walk reaches, the way a pair of boxes leaves only a gap between
        // them (Death Mountain Crater, Mac, 2026-11-14).
        let stand = 1.4;
        let roll = Act::Break { stand, by: ROLL };
        let crate_ = placed(actor::OBJ_BROKEN_BOX_A_01, Some(1), [0.0; 3]);
        let left = warp::landing_at(&crate_.pose, Side::Left, stand);
        let [x, z] = [left[0], left[2]];
        let (x0, x1) = if x < 0.0 {
            (x + 0.8, 4.0)
        } else {
            (-4.0, x - 0.8)
        };
        let room = mesh(&[
            quad(x - 0.4, z - 0.4, x + 0.4, z + 0.4, 0.0),
            quad(x0, -4.0, x1, 4.0, 0.0),
        ]);
        let graph = Graph::build(&room, &[], step_up());
        let (side, at) = stand_from(&graph, &crate_, roll, [0.0, 0.0, 3.0], Side::Left, &[]);
        assert_ne!(side, Some(Side::Left), "{at:?}");
        assert!(route::plan(&graph, [0.0, 0.0, 3.0], at).is_ok(), "{at:?}");
    }

    #[test]
    fn a_use_says_how_much_link_was_hurt_on_the_way() {
        needs_names!();
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(77), [10.0, 0.0, 2.0]);
        // Something bites him a quarter heart each push, and A opens nothing.
        let (used, _) = touched(&chest, |eyes| {
            eyes.0.borrow_mut().after_push = Some(Box::new(|w| w.hearts -= 1));
        });
        assert_eq!(used.result, Touch::Nothing);
        assert!(used.hurt.is_some_and(|q| q > 0), "{used:?}");
        assert!(used.to_string().contains("hurt: "), "{used}");
        let (used, _) = touched(&chest, answers_to_the_north);
        assert_eq!(used.hurt, None);
    }

    #[test]
    fn a_keeper_across_a_counter_is_turned_to_with_one_tap_and_no_zl() {
        needs_names!();
        // Warped onto the customer spot, facing away from the keeper.
        let keeper = placed(actor::NPC_GORON_011_SHOP_CHILD, Some(77), [2.0, 0.0, 0.0]);
        let room = mesh(&[quad(0.0, 0.0, 20.0, 4.0, 0.0)]);
        let graph = Graph::build(&room, &[], step_up());
        let (eyes, mut hands) = sim::start([2.0, 0.0, 2.0], 0.0);
        answers_to_the_north(&eyes);
        eyes.0.borrow_mut().warped();
        let mut drive = sim::drive(&eyes, &mut hands);
        drive.here = true;
        let used = drive
            .touch(&graph, &keeper, PathBuf::from("use.png"))
            .unwrap();
        assert_eq!(used.result, Touch::Event);
        let world = eyes.0.borrow();
        assert_eq!(world.pushes.len(), 1, "{:?}", world.pushes);
        assert!(
            !world.presses.iter().any(|b| b == "ZL"),
            "{:?}",
            world.presses
        );
        assert!((world.at[2] - 2.0).abs() < 0.1, "{:?}", world.at);
    }

    #[test]
    fn a_chest_is_faced_from_in_front_then_opened_with_a() {
        needs_names!();
        // It faces +Z, so its front is where Link has to stand.
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(77), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&chest, answers_to_the_north);
        assert_eq!(used.result, Touch::Event);
        assert_eq!(used.went.result, Done::Arrived);
        let world = eyes.0.borrow();
        assert!((world.at[0] - 10.0).abs() < 0.5 && (world.at[2] - 2.8).abs() < 0.5);
        assert_eq!(world.presses.last().map(String::as_str), Some("A"));
        // ZL goes before the walk and each turn, and A isn't pressed twice.
        assert_eq!(world.presses.iter().filter(|b| *b == "A").count(), 1);
        assert_eq!(used.shot.as_deref(), Some(Path::new("frames/use-77.png")));
        assert_eq!(world.shots, [PathBuf::from("frames/use-77.png")]);
    }

    /// Using `name` at (10, 0, 2) holds every one of `by`, then leaves
    /// Link on its spot and presses A there. The buttons pressed.
    fn broken_by(name: &str, by: Blow) -> Vec<String> {
        let thing = placed(name, Some(77), [10.0, 0.0, 2.0]);
        let (_, eyes) = touched(&thing, |_| {});
        let world = eyes.0.borrow();
        let presses = &world.presses;
        for (buttons, _) in by {
            assert!(presses.iter().any(|b| b == buttons), "{presses:?}");
        }
        let off = (world.at[0] - 10.0).hypot(world.at[2] - 2.0);
        assert!(off < 0.5, "{:?} is {off} m off its spot", world.at);
        assert_eq!(presses.last().map(String::as_str), Some("A"), "{presses:?}");
        presses.clone()
    }

    #[test]
    fn a_run_up_from_nearer_is_shorter() {
        let far = run_up(250, 0.0);
        assert_eq!(far, 250);
        assert!((100..far).contains(&run_up(250, -0.4)));
        assert!(run_up(250, 0.4) > far);
        assert_eq!(run_up(250, -2.0), 100);
    }

    /// Squared up, as the stick's eighths leave him up to 20 degrees wide of
    /// it. A trunk stands on: a step onto its spot would push Link into it,
    /// and an A there roll him at it again.
    #[test]
    fn a_tree_is_rolled_into_and_left_standing() {
        needs_names!();
        let tree = placed(actor::OBJ_TREE_A_01, Some(77), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&tree, |_| {});
        assert!(used.reached, "{used:?}");
        let world = eyes.0.borrow();
        let blow: Vec<&str> = BONK.iter().map(|&(b, _)| b).collect();
        let last = &world.presses[world.presses.len() - blow.len()..];
        assert_eq!(last, blow, "{:?}", world.presses);
        let astray = clockwise(world.yaw, world.at, tree.pose.at).abs();
        assert!(faces(astray.to_degrees()), "{astray} rad off");
    }

    #[test]
    fn a_pot_is_struck_with_the_sword_and_its_drop_taken_on_its_spot() {
        needs_names!();
        let presses = broken_by(actor::OBJ_POT_A_01, SWORD);
        // Only the take: an A before the blow would lift it.
        assert_eq!(presses.iter().filter(|b| *b == "A").count(), 1);
    }

    #[test]
    fn a_rock_is_lifted_and_thrown_and_its_spot_stepped_on() {
        needs_names!();
        let presses = broken_by(actor::OBJ_LIFT_ROCK_A_01, THROW);
        assert_eq!(presses.iter().filter(|b| *b == "A").count(), 3);
    }

    #[test]
    fn a_box_is_rolled_into_and_its_spot_stepped_on() {
        needs_names!();
        broken_by(actor::OBJ_BROKEN_BOX_A_01, ROLL);
    }

    #[test]
    fn a_chest_that_answers_nothing_is_nothing_with_a_frame() {
        needs_names!();
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(77), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&chest, |_| {});
        assert_eq!(used.result, Touch::Nothing);
        assert_eq!(eyes.0.borrow().shots.len(), 1);
    }

    #[test]
    fn the_master_sword_is_used_only_from_its_front() {
        needs_names!();
        let sword = placed(
            actor::OBJ_TIME_TEMPLE_MASTER_SWORD_A_01,
            Some(5),
            [10.0, 0.5, 2.0],
        );
        let act = act_of(&sword).unwrap();
        let sides: Vec<Side> = use_spots(&sword, act, Side::Left, &[Side::Back])
            .into_iter()
            .map(|(side, _)| side)
            .collect();
        assert_eq!(sides, [Side::Front]);
    }

    #[test]
    fn an_item_is_walked_over_and_its_event_counts() {
        let item = placed("Item_G", Some(9), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&item, |e| {
            e.0.borrow_mut().after_push = Some(Box::new(|w| {
                w.event |= (w.at[0] - 10.0).abs() < 0.5;
            }));
        });
        assert_eq!(used.result, Touch::Event);
        assert!(eyes.0.borrow().presses.iter().all(|b| b == "ZL"));
    }

    #[test]
    fn a_walk_that_gives_up_presses_nothing_more() {
        needs_names!();
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(77), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&chest, |e| {
            e.0.borrow_mut().walls = vec![[5.0, 0.0, 5.2, 4.0]];
            answers_to_the_north(e);
        });
        assert_eq!(used.result, Touch::Nothing);
        assert_eq!(used.went.reason, Some(Reason::Blocked));
        assert!(eyes.0.borrow().presses.iter().all(|b| b == "ZL"));
        assert!(used.shot.is_some());
    }

    #[test]
    fn a_walk_blocked_within_reach_still_faces_and_presses_a() {
        needs_names!();
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(77), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&chest, |e| {
            e.0.borrow_mut().walls = vec![[9.2, 0.0, 9.4, 4.0]];
        });
        assert_eq!(used.went.reason, Some(Reason::Blocked));
        assert_eq!(
            eyes.0.borrow().presses.last().map(String::as_str),
            Some("A")
        );
    }

    #[test]
    fn a_walk_stopped_near_slides_round_and_presses_a() {
        needs_names!();
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(77), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&chest, |e| {
            e.0.borrow_mut().walls = vec![[8.0, 0.0, 8.2, 2.8]];
            answers_to_the_north(e);
        });
        let pushes = eyes.0.borrow().pushes.len();
        assert_eq!(used.result, Touch::Event, "{used:?} after {pushes} pushes");
        assert_eq!(
            eyes.0.borrow().presses.last().map(String::as_str),
            Some("A")
        );
    }

    #[test]
    fn a_walk_that_stops_out_of_range_steps_in_before_a() {
        // The Well's key chest shows "Open" only within 0.9 m, and the
        // walk's arrival let Link stop 1.0 m off (Mac, 2026-11-16).
        needs_names!();
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(77), [10.0, 0.0, 2.0]);
        let (used, eyes) = touched(&chest, |e| {
            // The walk's first push past 1.0 m stops there, short of the
            // 0.8 m spot but within arrival of it.
            let mut short = true;
            e.0.borrow_mut().after_push = Some(Box::new(move |w| {
                let off = flat(w.at, [10.0, 0.0, 2.0]);
                if short && off < 1.0 {
                    let k = 1.0 / off;
                    w.at = [10.0 + (w.at[0] - 10.0) * k, 0.0, 2.0 + (w.at[2] - 2.0) * k];
                    short = false;
                }
            }));
            e.0.borrow_mut().after_press = Some(Box::new(|w| {
                let near = flat(w.at, [10.0, 0.0, 2.0]) <= 0.9;
                w.event |= near && w.presses.last().is_some_and(|b| b == "A");
            }));
        });
        let at = eyes.0.borrow().at;
        assert_eq!(used.result, Touch::Event, "Link at {at:?}");
    }

    #[test]
    fn a_person_is_faced_again_after_the_push_in_slides_link_round() {
        // Anju showed "Talk" only with Link facing her, and the push in
        // left him turned away (other machine, 2026-11-17).
        needs_names!();
        let person = [10.0, 0.0, 2.0];
        let anju = placed(actor::NPC_HYLIA_049_ADULT, Some(77), person);
        let (used, eyes) = touched(&anju, |e| {
            let (mut short, mut slid) = (true, false);
            e.0.borrow_mut().after_push = Some(Box::new(move |w| {
                let off = flat(w.at, person);
                // The walk stops 1.6 m off, like the arrival did.
                if short && off < 1.6 {
                    let k = 1.6 / off;
                    w.at = [10.0 + (w.at[0] - 10.0) * k, 0.0, 2.0 + (w.at[2] - 2.0) * k];
                    short = false;
                // The push in meets her and turns him a quarter away.
                } else if !short && !slid && off < 1.3 {
                    w.yaw += std::f32::consts::FRAC_PI_2;
                    slid = true;
                }
            }));
            e.0.borrow_mut().after_press = Some(Box::new(move |w| {
                let (sin, cos) = w.yaw.sin_cos();
                let off = flat(w.at, person);
                let ahead = ((person[0] - w.at[0]) * sin + (person[2] - w.at[2]) * cos) / off;
                let a = w.presses.last().is_some_and(|b| b == "A");
                w.event |= a && ahead > 30f32.to_radians().cos();
            }));
        });
        let world = eyes.0.borrow();
        assert_eq!(
            used.result,
            Touch::Event,
            "Link at {:?} yaw {}",
            world.at,
            world.yaw
        );
    }

    #[test]
    fn blocked_or_no_route_within_reach_counts_as_there() {
        let went = |result, reason| Went {
            result,
            reason,
            secs: 1.0,
            legs: 2,
            left: Some(0.8),
        };
        let blocked = went(Done::GaveUp, Some(Reason::Blocked));
        assert!(within_reach(&blocked, Some(0.8), REACH));
        assert!(!within_reach(&blocked, Some(REACH + 0.1), REACH));
        assert!(!within_reach(&blocked, None, REACH));
        let no_route = went(Done::GaveUp, Some(Reason::NoRoute));
        assert!(within_reach(&no_route, Some(0.8), REACH));
        assert!(!within_reach(&no_route, Some(REACH + 0.1), REACH));
        let budget = went(Done::GaveUp, Some(Reason::Budget));
        assert!(!within_reach(&budget, Some(0.1), REACH));
        assert!(within_reach(&went(Done::Arrived, None), None, REACH));
    }

    #[test]
    fn the_deku_tree_has_no_use() {
        let tree = placed("Land_FakeDekuTree", Some(1), [10.0, 0.0, 2.0]);
        let room = mesh(&[quad(0.0, 0.0, 20.0, 4.0, 0.0)]);
        let graph = Graph::build(&room, &[], step_up());
        let (eyes, mut hands) = sim::start([2.0, 0.0, 2.0], 0.0);
        let err = (sim::drive(&eyes, &mut hands))
            .touch(&graph, &tree, PathBuf::from("frames/use-tree.png"))
            .unwrap_err();
        assert!(err.to_string().contains("isn't something"), "{err}");
    }

    #[test]
    fn each_kind_stands_where_the_table_says() {
        needs_names!();
        let at = [10.0, 0.0, 2.0];
        let near = |a: [f32; 3], b: [f32; 2]| (a[0] - b[0]).hypot(a[2] - b[1]) < 1e-4;
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(1), at);
        let act = |p: &Placement| kinds::kind_of(&p.name).and_then(|k| k.act).unwrap();
        // With no floor anywhere, a chest keeps its front.
        let bare = mesh(&[]);
        let graph = Graph::build(&bare, &[], step_up());
        // 0.8 m in front by its own facing, whichever side Link is on.
        assert!(near(
            stand(&graph, &chest, act(&chest), [0.0; 3]),
            [10.0, 2.8]
        ));
        assert!(near(
            stand(&graph, &chest, act(&chest), [30.0, 0.0, 9.0]),
            [10.0, 2.8]
        ));
        // 1 m before a door, on Link's side.
        let door = placed(actor::OBJ_KOKIRI_DOOR_A_02, Some(2), at);
        assert!(near(
            stand(&graph, &door, act(&door), [2.0, 0.0, 2.0]),
            [9.0, 2.0]
        ));
        assert!(near(
            stand(&graph, &door, act(&door), [30.0, 0.0, 2.0]),
            [11.0, 2.0]
        ));
        // On an item.
        let item = placed("Item_G", Some(3), at);
        assert!(near(
            stand(&graph, &item, act(&item), [0.0; 3]),
            [10.0, 2.0]
        ));
    }

    #[test]
    fn facing_says_whether_he_does_and_how_far_off() {
        let faced = |astray| Faced {
            target: "FakeBlock".into(),
            facing: faces(astray),
            off: 2.26,
            swimming: false,
            turned: 10.0,
            astray,
        };
        assert_eq!(
            faced(2.4).to_string(),
            "facing FakeBlock, 2.3 m off, 2 deg off his facing"
        );
        assert_eq!(
            faced(32.4).to_string(),
            "not facing FakeBlock, 2.3 m off, 32 deg off his facing"
        );
        let swam = Faced {
            swimming: true,
            ..faced(2.4)
        };
        assert_eq!(
            swam.to_string(),
            "facing FakeBlock, 2.3 m off, 2 deg off his facing, swimming"
        );
    }
}

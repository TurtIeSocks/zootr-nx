//! `dev push`: push or pull a block (a pushable `Obj_MovableBox_*`) one
//! step at a time, from where its live actor stands now, not its
//! placement, and say where each step left it and Link.
//!
//! Link is warped 2 m off the face the block moves away from (for a pull,
//! the face it moves toward), turned to it, and walked up to it. Each step
//! is ZL (the camera behind him), A alone to grab, then A held with the
//! stick: up pushes, down pulls (other machine, 2026-12-02). Walking into
//! a block doesn't push it: from some sides Link climbs it instead. A block moves along its faces only, so the way is
//! the world axis nearest the goal: every block placement seen turns by
//! half turns only.

use std::fmt;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, BymlMap, Romfs};
use serde::Serialize;

use super::Dev;
use super::evidence;
use crate::checks::flat;
use crate::known::{self, Name, field};
use crate::live::Memory;
use crate::nav::drive::Drive;
use crate::nav::trace::{self, Step};
use crate::play::Input;

/// How many times a push that never grabbed is tried from the start:
/// the grab is flaky, and A with the stick by hand moved blocks `dev
/// push` had called `no grab` (2026-12-02).
const GRABS: usize = 3;
/// How far off its face Link is warped, in m: 0.6 m off, the stick's
/// taps never turned him to it (other machine, 2026-12-02).
const GAP: f32 = 2.0;
/// How near the face the walk in stops, in m.
const TOUCH: f32 = 0.2;
/// Farther off the face than this after the walk in, Link can't grab it,
/// in m: a pot 0.75 m before a block in Dodongo's Cavern stopped him 1.8 m
/// off (other machine, 2026-12-02).
const REACH: f32 = 0.6;
/// How long each step holds A alone to grab, then A and the stick, in s,
/// and how long the block then gets to stop. Pushed at once, the stick
/// walked Link into a block he stood 0.3 m off after a step, and he
/// climbed it (other machine, 2026-12-02).
const GRAB: f32 = 0.3;
const STEP: f32 = 0.6;
const SETTLE: Duration = Duration::from_millis(500);
/// A step that moves the block less than this moved it nowhere, in m.
const MOVED: f32 = 0.1;
/// How many steps in a row that move it nowhere end the push.
const STILLS: usize = 2;
/// How far Link must rise above where he started to have climbed the
/// block, in m.
const CLIMB: f32 = 0.6;
/// How far below the block's foot Link may stand after the warp, in m:
/// lower, that side has no floor.
const FLOOR: f32 = 1.0;
/// A block within this of the goal, flat, and no more than [`ALONG`]
/// short of it along the way, has reached it, in m.
const NEAR: f32 = 1.0;
const ALONG: f32 = 0.4;
/// The lift grade a grab needs (`PlayerStatus` enum).
const GRADE: &str = "#59979321";

/// Push or pull.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    Push,
    Pull,
}

impl Way {
    /// One step's control lines: A alone to grab, then the stick with it.
    fn steps(self) -> Vec<Step> {
        let stick = match self {
            Way::Push => "A+LUp",
            Way::Pull => "A+LDown",
        };
        vec![Step::Hold("A".into(), GRAB), Step::Hold(stick.into(), STEP)]
    }
}

/// How a push ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ended {
    /// The block is at the goal.
    Reached,
    /// It moved, then stopped moving.
    Stuck,
    /// Link mounted it instead of grabbing it.
    Climbed,
    /// It never moved: Link holds nothing.
    NoGrab,
    /// A map load or another map.
    LeftMap,
    /// Its live actor went.
    Gone,
    /// Every step allowed was taken.
    Max,
}

impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Ended::Reached => "reached",
            Ended::Stuck => "stuck",
            Ended::Climbed => "climbed",
            Ended::NoGrab => "no grab",
            Ended::LeftMap => "left map",
            Ended::Gone => "gone",
            Ended::Max => "max steps",
        })
    }
}

/// Where one step left the block and Link.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stepped {
    /// The block, `None` once its live actor went.
    pub block: Option<[f32; 3]>,
    pub link: [f32; 3],
    /// How far the block moved in the step, flat, in m.
    pub moved: f32,
    /// Link left the map during it.
    pub left: bool,
}

/// What a push did.
#[derive(Debug, Serialize)]
pub struct Pushed {
    pub hash: u64,
    pub name: String,
    pub way: Way,
    /// The world axis it was pushed along, `+x`, `-z` and so on.
    pub axis: String,
    /// The block's live spot before the first step.
    pub start: [f32; 3],
    pub goal: Option<[f32; 3]>,
    /// Half its side along the way, from its pack and scale.
    pub half: f32,
    /// The tries it took: a `no grab` is tried again.
    pub tries: usize,
    /// Where Link stood to grab it, before the first step, and how far
    /// off its face, flat.
    pub link: [f32; 3],
    pub off: f32,
    pub steps: Vec<Stepped>,
    pub ended: Ended,
}

fn xyz(at: [f32; 3]) -> String {
    format!("{:.2},{:.2},{:.2}", at[0], at[1], at[2])
}

impl fmt::Display for Pushed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let way = match self.way {
            Way::Push => "push",
            Way::Pull => "pull",
        };
        write!(
            f,
            "{} {} at {}: {way} {}",
            self.name,
            self.hash,
            xyz(self.start),
            self.axis
        )?;
        if let Some(goal) = self.goal {
            write!(f, " to {} ({:.2} m)", xyz(goal), flat(self.start, goal))?;
        }
        write!(
            f,
            "\nLink at {}, {:.2} m off its face ({:.2} m from its middle)",
            xyz(self.link),
            self.off,
            self.half
        )?;
        for (i, s) in self.steps.iter().enumerate() {
            let block = s.block.map_or("gone".into(), xyz);
            write!(
                f,
                "\nstep {}: block {block} (moved {:.2} m), Link {}",
                i + 1,
                s.moved,
                xyz(s.link)
            )?;
        }
        write!(f, "\n{}", self.ended)?;
        if self.tries > 1 {
            write!(f, " after {} tries", self.tries)?;
        }
        if self.ended == Ended::NoGrab {
            write!(
                f,
                " (a grab needs the lift grade: zootr set '{GRADE}' '?', Middle for a silver block)"
            )?;
        }
        Ok(())
    }
}

/// The world axis nearest the way from `from` to `to`, flat, as a unit
/// `[x, z]`.
pub fn axis(from: [f32; 3], to: [f32; 3]) -> [f32; 2] {
    nearest([to[0] - from[0], to[2] - from[2]])
}

/// The world axis nearest `[x, z]`.
fn nearest([x, z]: [f32; 2]) -> [f32; 2] {
    match x.abs() >= z.abs() {
        true => [1f32.copysign(x), 0.0],
        false => [0.0, 1f32.copysign(z)],
    }
}

/// The world axis nearest clock hour `hour` from a facing of `yaw` (12
/// ahead, 3 to the right).
pub fn axis_of_hour(yaw: f32, hour: u8) -> [f32; 2] {
    let want = yaw - f32::from(hour % 12) * std::f32::consts::FRAC_PI_6;
    nearest([want.sin(), want.cos()])
}

/// `+x`, `-z` and so on.
pub fn named(axis: [f32; 2]) -> String {
    match axis {
        [x, 0.0] => format!("{}x", if x > 0.0 { '+' } else { '-' }),
        [_, z] => format!("{}z", if z > 0.0 { '+' } else { '-' }),
    }
}

/// Where Link stands for `way` along `axis`, `off` m from the block's
/// middle: behind the face the block moves away from for a push, the face
/// it moves toward for a pull, at the block's foot.
pub fn stand(block: [f32; 3], axis: [f32; 2], off: f32, way: Way) -> [f32; 3] {
    let off = match way {
        Way::Push => -off,
        Way::Pull => off,
    };
    [block[0] + axis[0] * off, block[1], block[2] + axis[1] * off]
}

/// Whether the block at `at` has reached `goal`, pushed along `axis`.
pub fn reached(at: [f32; 3], goal: [f32; 3], axis: [f32; 2]) -> bool {
    let short = (goal[0] - at[0]) * axis[0] + (goal[2] - at[2]) * axis[1];
    flat(at, goal) <= NEAR && short <= ALONG
}

/// How the push ends before its first step, the block at `block`: Link
/// rose `rose` m in the walk in, and stopped `off` m off its face.
pub fn before(
    block: [f32; 3],
    rose: f32,
    off: f32,
    goal: Option<[f32; 3]>,
    axis: [f32; 2],
) -> Option<Ended> {
    match () {
        _ if rose > CLIMB => Some(Ended::Climbed),
        _ if goal.is_some_and(|g| reached(block, g, axis)) => Some(Ended::Reached),
        _ if off > REACH => Some(Ended::NoGrab),
        _ => None,
    }
}

/// How the push ends after `steps`, or `None` to step again: Link
/// started at `link`'s height, with at most `max` steps.
pub fn ended(
    steps: &[Stepped],
    link: [f32; 3],
    goal: Option<[f32; 3]>,
    axis: [f32; 2],
    max: usize,
) -> Option<Ended> {
    let last = steps.last()?;
    let Some(at) = last.block else {
        return Some(match last.left {
            true => Ended::LeftMap,
            false => Ended::Gone,
        });
    };
    let still = |s: &&Stepped| s.moved < MOVED;
    let stills = steps.iter().rev().take_while(still).count();
    Some(match () {
        _ if last.left => Ended::LeftMap,
        _ if last.link[1] - link[1] > CLIMB => Ended::Climbed,
        _ if goal.is_some_and(|g| reached(at, g, axis)) => Ended::Reached,
        _ if stills >= STILLS && stills == steps.len() => Ended::NoGrab,
        _ if stills >= STILLS => Ended::Stuck,
        _ if steps.len() >= max => Ended::Max,
        _ => return None,
    })
}

/// Half a block's sides along x and z, in m, from its actor's pack: the
/// side lengths its box parameters give (2.5 m for the Fire, Forest and
/// Water blocks, 4.5 m for the silver one), else its body shape's extent
/// (the 1.5 m block's parameters give none), times its placement's
/// `scale`.
pub fn halves(romfs: &Romfs, actor: &str, scale: [f32; 3]) -> Result<[f32; 2]> {
    let pack = ActorPack::load(romfs, actor)?;
    // Short keys (`Max`, `X`) are in no name table: match them by hash.
    let get = |m: &BymlMap, k: &Name| {
        m.iter()
            .find(|(key, _)| known::hash(key) == k.0)
            .map(|e| e.1.clone())
    };
    let float = |m: &BymlMap, k: &Name| get(m, k).and_then(|v| v.as_float().ok());
    let map = |m: &BymlMap, k: &Name| get(m, k).and_then(|v| v.as_map().ok().cloned());
    let (mut sides, mut body) = (None::<[f32; 2]>, None::<[f32; 2]>);
    let wider = |a: Option<[f32; 2]>, b: [f32; 2]| match a {
        Some(a) if a[0].max(a[1]) >= b[0].max(b[1]) => a,
        _ => b,
    };
    for path in pack.files().iter().filter(|f| f.ends_with(".bgyml")) {
        let Ok(Some(param)) = pack.resolve(path) else {
            continue;
        };
        let side = |k| float(&param, k).map(|l| l / 2.0);
        if let (Some(x), Some(z)) = (side(field::X_SIDE_LENGTH), side(field::Z_SIDE_LENGTH)) {
            sides = Some(wider(sides, [x, z]));
        }
        let max = (path.contains(BODY))
            .then(|| map(&param, field::AUTO_CALC))
            .flatten()
            .and_then(|c| map(&c, field::MAX));
        if let Some(max) = max
            && let (Some(x), Some(z)) = (float(&max, field::X), float(&max, field::Z))
        {
            body = Some(wider(body, [x, z]));
        }
    }
    let [x, z] = (sides.or(body)).with_context(|| format!("{actor}'s pack gives no size"))?;
    Ok([x * scale[0], z * scale[2]])
}

/// The body shape a block stands on, among the sensors' larger ones.
const BODY: &str = "__Physical.phive__ShapeParam";

/// Whether a push that ended `ended` on try `tries` is tried again.
pub fn again(ended: Option<Ended>, tries: usize) -> bool {
    ended == Some(Ended::NoGrab) && tries < GRABS
}

/// ZL alone, so the camera is behind Link and the stick's up is his
/// ahead: the stick is the camera's, and with the camera off to his side
/// the first push walked him away along the block's face (other machine,
/// 2026-12-02).
fn behind<I: Input>(input: &mut I) -> Result<()> {
    input.press("ZL")?;
    std::thread::sleep(SETTLE);
    Ok(())
}

/// Where the block is toward: a goal spot, or a clock hour from Link's
/// facing.
#[derive(Clone, Copy, Debug)]
pub enum Toward {
    Goal([f32; 3]),
    Hour(u8),
}

/// Push (or pull) the block whose placement hash is `hash` toward
/// `toward`, a step at a time, for at most `max` steps. A push that never
/// grabbed it is tried from the start again, [`GRABS`] tries in all.
pub fn push<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    hash: u64,
    toward: Toward,
    way: Way,
    max: usize,
) -> Result<Pushed> {
    let block = evidence::live(dev, hash)?
        .with_context(|| format!("{hash} has no live actor: not loaded, or not here"))?;
    let start = block.pos;
    let (axis, goal) = match toward {
        Toward::Goal(goal) => (self::axis(start, goal), Some(goal)),
        Toward::Hour(hour) => (axis_of_hour(dev.yaw()?, hour), None),
    };
    let map = dev.state()?.map;
    let placed = crate::warp::placements_in(romfs, &map)?;
    let scale = (placed.iter().find(|p| p.hash == Some(hash))).map_or([1.0; 3], |p| p.pose.scale);
    let [hx, hz] = halves(romfs, &block.name, scale)?;
    let half = if axis[0] != 0.0 { hx } else { hz };
    let face = stand(start, axis, half, way);
    let mut tries = 0;
    loop {
        tries += 1;
        dev.warp(stand(start, axis, half + GAP, way))?;
        let link = dev.link()?;
        ensure!(
            link[1] >= start[1] - FLOOR,
            "no floor beside {hash} on that side: Link stands at {link:?}"
        );
        let mut drive = Drive::new(dev, input);
        // One call often leaves him short of facing it (`dev face`).
        if !drive.face(face)? {
            drive.face(face)?;
        }
        drive.close_in(face, TOUCH)?;
        let held = dev.link()?;
        let mut steps: Vec<Stepped> = vec![];
        let mut at = start;
        let off = flat(held, face);
        let mut done = before(start, held[1] - link[1], off, goal, axis);
        while done.is_none() {
            behind(drive.input)?;
            trace::trace(
                dev,
                &mut *drive.input,
                &way.steps(),
                SETTLE.as_secs_f32(),
                None,
            )?;
            let block = evidence::live(dev, hash)?.map(|a| a.pos);
            let state = dev.state()?;
            steps.push(Stepped {
                block,
                link: dev.link()?,
                moved: block.map_or(0.0, |b| flat(at, b)),
                left: state.loading || state.map != map,
            });
            at = block.unwrap_or(at);
            done = ended(&steps, link, goal, axis, max);
        }
        if again(done, tries) {
            continue;
        }
        return Ok(Pushed {
            hash,
            name: block.name,
            way,
            axis: named(axis),
            start,
            goal,
            half,
            tries,
            link: held,
            off,
            steps,
            ended: done.unwrap_or(Ended::Max),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: [f32; 2] = [1.0, 0.0];

    fn step(block: [f32; 3], moved: f32) -> Stepped {
        Stepped {
            block: Some(block),
            link: [0.0; 3],
            moved,
            left: false,
        }
    }

    /// The 1.5 m block's parameters give no sides, so its body does; the
    /// Fire Temple's block and the silver one give theirs.
    #[test]
    fn a_blocks_size_comes_from_its_pack_and_scale() {
        use crate::known::actor;
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let half = |a: &str, s: f32| halves(&romfs, a, [s; 3]).unwrap();
        let near = |[x, z]: [f32; 2], want: f32| (x - want).abs() < 0.01 && (z - want).abs() < 0.01;
        assert!(near(half(actor::OBJ_MOVABLE_BOX_A_04.get(), 1.0), 2.25));
        assert!(near(half(actor::OBJ_MOVABLE_BOX_A_01.get(), 1.0), 0.745));
        assert!(near(
            half(actor::OBJ_FIRE_TEMPLE_MOVABLE_BOX_A_02.get(), 1.0),
            1.25
        ));
        assert!(near(half(actor::OBJ_MOVABLE_BOX_A_05.get(), 2.0), 2.5));
    }

    #[test]
    fn only_a_no_grab_is_tried_again_and_at_most_three_times() {
        assert!(again(Some(Ended::NoGrab), 1));
        assert!(again(Some(Ended::NoGrab), 2));
        assert!(!again(Some(Ended::NoGrab), GRABS));
        assert!(!again(Some(Ended::Stuck), 1));
        assert!(!again(None, 1));
    }

    #[test]
    fn a_step_grabs_with_a_before_the_stick() {
        let lines = |w: Way| -> Vec<String> { w.steps().iter().map(Step::to_string).collect() };
        assert_eq!(
            lines(Way::Push),
            [format!("A~{GRAB}"), format!("A+LUp~{STEP}")]
        );
        assert_eq!(lines(Way::Pull)[1], format!("A+LDown~{STEP}"));
        for step in Way::Pull.steps() {
            assert_eq!(Step::parse(&step.to_string()).unwrap(), step);
        }
    }

    #[test]
    fn the_way_is_the_world_axis_nearest_the_goal() {
        // Deku Tree room 4: the block goes 5.3 m east and off its ledge.
        let deku = axis([-25.4, 80.1, -6.3], [-20.1, 77.2, -6.2]);
        assert_eq!(deku, [1.0, 0.0]);
        assert_eq!(named(deku), "+x");
        // Dodongo's Cavern room 13: 6 m north, 0.7 m east.
        let dc = axis([51.5, 110.8, -2.0], [52.2, 110.8, -8.0]);
        assert_eq!(dc, [0.0, -1.0]);
        assert_eq!(named(dc), "-z");
    }

    #[test]
    fn an_hour_is_clockwise_of_links_facing() {
        // Facing +Z (yaw 0): 12 is +z, 3 to his right is -x, 6 is -z.
        assert_eq!(named(axis_of_hour(0.0, 12)), "+z");
        assert_eq!(named(axis_of_hour(0.0, 3)), "-x");
        assert_eq!(named(axis_of_hour(0.0, 6)), "-z");
        assert_eq!(named(axis_of_hour(0.0, 9)), "+x");
        // Facing +X: 12 is +x, 1 is still nearest it.
        let east = std::f32::consts::FRAC_PI_2;
        assert_eq!(named(axis_of_hour(east, 1)), "+x");
    }

    #[test]
    fn link_stands_behind_a_push_and_ahead_of_a_pull() {
        let block = [10.0, 5.0, 0.0];
        assert_eq!(
            stand(block, X, 0.75 + GAP, Way::Push),
            [10.0 - 0.75 - GAP, 5.0, 0.0]
        );
        assert_eq!(
            stand(block, X, 0.75 + GAP, Way::Pull),
            [10.0 + 0.75 + GAP, 5.0, 0.0]
        );
    }

    #[test]
    fn a_block_reaches_a_goal_off_its_axis_and_below_it() {
        let axis = [0.0, -1.0];
        let goal = [52.2, 110.8, -8.0];
        assert!(!reached([51.5, 110.8, -2.0], goal, axis));
        assert!(!reached([51.5, 110.8, -7.25], goal, axis));
        assert!(reached([51.5, 110.8, -8.0], goal, axis));
        // Pushed off its ledge, it lands on the goal below.
        assert!(reached([-20.15, 77.2, -6.3], [-20.1, 77.2, -6.2], X));
    }

    #[test]
    fn a_push_ends_before_its_first_step_when_link_cant_hold_it() {
        let block = [0.0; 3];
        let goal = Some([3.0, 0.0, 0.0]);
        // Walked in to 0.2 m off the face: on.
        assert_eq!(before(block, 0.0, 0.2, goal, X), None);
        // Up on it, or stopped short by a pot in front: never grabbed.
        assert_eq!(before(block, 1.5, 0.2, goal, X), Some(Ended::Climbed));
        assert_eq!(before(block, 0.0, 1.8, goal, X), Some(Ended::NoGrab));
        // Already there.
        assert_eq!(
            before(block, 0.0, 0.2, Some(block), X),
            Some(Ended::Reached)
        );
    }

    #[test]
    fn a_push_ends_on_what_its_last_step_did() {
        let link = [0.0; 3];
        let at = |x| [x, 0.0, 0.0];
        let end = |steps: &[Stepped], goal| ended(steps, link, goal, X, 8);
        // Moving and short of the goal: on.
        assert_eq!(end(&[step(at(0.75), 0.75)], Some(at(3.0))), None);
        assert_eq!(
            end(&[step(at(3.0), 0.75)], Some(at(3.0))),
            Some(Ended::Reached)
        );
        // Never moved, twice: no grab. Once is tried again.
        assert_eq!(end(&[step(at(0.0), 0.0)], None), None);
        let never = [step(at(0.0), 0.0), step(at(0.0), 0.0)];
        assert_eq!(end(&never, None), Some(Ended::NoGrab));
        // Moved, then stopped twice: stuck.
        let stopped = [
            step(at(0.75), 0.75),
            step(at(0.75), 0.0),
            step(at(0.75), 0.0),
        ];
        assert_eq!(end(&stopped, None), Some(Ended::Stuck));
        // A step that moved resets the count.
        let again = [
            step(at(0.0), 0.0),
            step(at(0.75), 0.75),
            step(at(0.75), 0.0),
        ];
        assert_eq!(end(&again, None), None);
        // Link up on top: climbed.
        let mut up = step(at(0.0), 0.0);
        up.link = [0.0, 1.5, 0.0];
        assert_eq!(end(&[up], None), Some(Ended::Climbed));
        // A load, or the block gone.
        let mut left = step(at(0.75), 0.75);
        left.left = true;
        assert_eq!(end(&[left], None), Some(Ended::LeftMap));
        let gone = Stepped {
            block: None,
            ..step(at(0.0), 0.0)
        };
        assert_eq!(end(&[gone], None), Some(Ended::Gone));
        // Every step taken.
        let all: Vec<_> = (1..=8).map(|i| step(at(i as f32 * 0.75), 0.75)).collect();
        assert_eq!(end(&all, None), Some(Ended::Max));
    }
}

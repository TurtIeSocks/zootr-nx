//! The camera, turned by the right stick until its look passes through a
//! point (read from the camera actor's rotation, so the loop closes on what
//! the game holds), and Link turned the way it looks.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result};

use super::Dev;
use super::evidence;
use crate::live::{Memory, actors};
use crate::nav::drive::TAP_MS;
use crate::play::Input;
use zootr_derive::nav::flat_dir;
use zootr_game::known::actor;

/// The camera's turn per millisecond of a full stick, in degrees, as first
/// guessed: each axis learns its own from the turns it makes.
const RATE: f32 = 0.06;
/// How near the target's bearing the camera's look must come, in degrees:
/// over half the 2 degrees a frame's push turns it, or it swings past.
const NEAR: f32 = 1.2;
/// The same out of aim: over half the 4.5 degrees a frame turns it at 30
/// frames a second, the least a push can (Mac, 2026-12-23).
const LOOSE: f32 = 2.5;
/// How long the game gets to answer a push: a turn began up to 170 ms after
/// the push ended (Mac, 2026-12-23). Read sooner, a turn still to come was
/// pushed for again, and the camera ended up to 100 degrees off.
const ANSWER: Duration = Duration::from_millis(220);
/// How long a turn must stand still to be over, over two frames, and how
/// many such looks it gets.
const QUIET: Duration = Duration::from_millis(70);
const LOOKS: usize = 10;
/// How many taps turn Link the way the camera looks: about one in six did
/// nothing, and in water one turns him 10 to 55 degrees (Mac, 2026-12-23).
const TAPS: usize = 4;
/// How many stick turns the camera gets. It orbits Link as it turns, so
/// the target's bearing moves too, and a turn or two more go to that.
const TURNS: usize = 16;
/// The shortest and longest stick turn, in ms.
const SHORTEST: u64 = 34;
const LONGEST: u64 = 1500;
/// The least turn, in degrees, that teaches an axis its rate.
const LEARN: f32 = 1.0;
/// How far off the camera a look along Link's bearing aims, in m: far
/// enough that the camera's offset from him turns it by nothing.
const FAR: f32 = 1000.0;

/// Where the camera is and where it looks, from its pose
/// ([`actors::pose`]): the look is minus the rotation's third column.
/// Pitch and yaw in radians, pitch up from level, yaw as Link's (he faces
/// `(sin, 0, cos)` of it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub at: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
}

impl View {
    pub fn of(pose: [f32; 12]) -> Self {
        let look = [-pose[5], -pose[8], -pose[11]];
        Self {
            at: [pose[0], pose[1], pose[2]],
            pitch: look[1].clamp(-1.0, 1.0).asin(),
            yaw: look[0].atan2(look[2]),
        }
    }

    /// The pitch and yaw a look from here at `target` has.
    pub fn toward(&self, target: [f32; 3]) -> (f32, f32) {
        let [dx, dy, dz] = [0, 1, 2].map(|k| target[k] - self.at[k]);
        (dy.atan2(dx.hypot(dz)), dx.atan2(dz))
    }

    /// How far the look is off `target`, pitch and yaw, in degrees: what
    /// to turn by. Yaw wraps to the short way round.
    pub fn off(&self, target: [f32; 3]) -> (f32, f32) {
        let (pitch, yaw) = self.toward(target);
        (
            (pitch - self.pitch).to_degrees(),
            wrap(yaw - self.yaw).to_degrees(),
        )
    }

    /// How far two looks are apart, by the axis more so, in degrees.
    fn apart(&self, other: &Self) -> f32 {
        let pitch = (self.pitch - other.pitch).abs();
        pitch.max(wrap(self.yaw - other.yaw).abs()).to_degrees()
    }
}

/// An angle in radians, the short way round: -PI to PI.
fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// One axis of the right stick: its two directions and what a millisecond
/// turns the camera, in degrees, toward the first. Learned as it turns.
struct Axis {
    more: &'static str,
    less: &'static str,
    rate: f32,
}

impl Axis {
    /// The stick and how long to push it to turn `by` degrees, or `None`
    /// when it's within `near`.
    fn turn(&self, by: f32, near: f32) -> Option<(&'static str, u64)> {
        if by.abs() <= near {
            return None;
        }
        let ms = (by / self.rate).abs().round() as u64;
        let side = if (by > 0.0) == (self.rate > 0.0) {
            self.more
        } else {
            self.less
        };
        Some((side, ms.clamp(SHORTEST, LONGEST)))
    }

    /// Learn from a push of `ms` toward `side` that turned the camera
    /// `turned` degrees.
    fn learn(&mut self, side: &str, ms: u64, turned: f32) {
        if turned.abs() < LEARN {
            return;
        }
        let toward = if side == self.more { 1.0 } else { -1.0 };
        self.rate = toward * turned / ms as f32;
    }
}

/// The right stick's axes: up raises the look (other machine, 2026-12-01).
/// Which way right turns the yaw is learned at the first turn.
fn axes() -> [Axis; 2] {
    [
        Axis {
            more: "RUp",
            less: "RDown",
            rate: RATE,
        },
        Axis {
            more: "RLeft",
            less: "RRight",
            rate: RATE,
        },
    ]
}

/// The camera actor's look now.
pub(super) fn view<M: Memory>(dev: &Dev<M>, camera: u64) -> Result<View> {
    Ok(View::of(actors::pose(dev.game(), camera)?))
}

/// The next push that brings the look nearer a target `off` it (pitch and
/// yaw, in degrees): the axis, the stick and how long. The two take turns,
/// the one not pushed `last` first, as one may never get there: the pitch
/// stuck at its limit a few degrees short took every push, and the yaw
/// was left up to 171 degrees off (2026-12-22).
fn next_push(
    axes: &[Axis; 2],
    off: (f32, f32),
    near: f32,
    last: Option<usize>,
) -> Option<(usize, (&'static str, u64))> {
    let order = match last {
        Some(0) => [1, 0],
        _ => [0, 1],
    };
    let off = [off.0, off.1];
    (order.into_iter()).find_map(|i| Some((i, axes[i].turn(off[i], near)?)))
}

/// What `read` says once it stands still after a push: [`ANSWER`] for the
/// game to start on it, then until two looks [`QUIET`] apart are within half
/// a degree, `apart` being how far two are.
fn at_rest<T>(
    read: impl Fn() -> Result<T>,
    apart: impl Fn(&T, &T) -> f32,
    wait: &mut dyn FnMut(Duration) -> Result<()>,
) -> Result<T> {
    wait(ANSWER)?;
    let mut last = read()?;
    for _ in 0..LOOKS {
        wait(QUIET)?;
        let now = read()?;
        let still = apart(&last, &now) < 0.5;
        last = now;
        if still {
            break;
        }
    }
    Ok(last)
}

/// Turn the camera until its `look` passes within [`LOOSE`] of `target`, or
/// [`TURNS`] pushes are spent. With `held` (ZR, to stay in aim), it's held
/// through each push and each wait, back to back: that leaves no frame
/// between them, so a hook doesn't fire. There it's within [`NEAR`]. The
/// look it ended on and the pushes made. Read in aim before a push was
/// over, it swung past a target it had been on (Mac, 2026-12-30).
pub(super) fn turn_to<I: Input>(
    look: &dyn Fn() -> Result<View>,
    input: &mut I,
    held: Option<&str>,
    target: [f32; 3],
    wait: &dyn Fn(Duration),
) -> Result<(View, usize)> {
    let near = held.map_or(LOOSE, |_| NEAR);
    let settled = |input: &mut I| {
        at_rest(look, View::apart, &mut |d| match held {
            Some(held) => input.hold(held, d.as_millis() as u64),
            None => {
                wait(d);
                Ok(())
            }
        })
    };
    let mut axes = axes();
    let mut was = match held {
        Some(_) => settled(input)?,
        None => look()?,
    };
    let mut last = None;
    for turn in 0..TURNS {
        let Some((i, (side, ms))) = next_push(&axes, was.off(target), near, last) else {
            return Ok((was, turn));
        };
        last = Some(i);
        match held {
            Some(held) => input.hold(&format!("{held}+{side}"), ms)?,
            None => input.hold(side, ms)?,
        }
        let now = settled(input)?;
        let turned = match i {
            0 => (now.pitch - was.pitch).to_degrees(),
            _ => wrap(now.yaw - was.yaw).to_degrees(),
        };
        axes[i].learn(side, ms, turned);
        was = now;
    }
    Ok((was, TURNS))
}

/// Tap ahead until Link's `yaw` is within [`LOOSE`] of `to`, the way the
/// camera looks, for at most [`TAPS`]. A tap that turned him partway makes
/// the next twice as long. One that did nothing doesn't: held longer, it
/// would walk him off his spot.
fn follow<I: Input>(
    yaw: &dyn Fn() -> Result<f32>,
    input: &mut I,
    to: f32,
    wait: &dyn Fn(Duration),
) -> Result<()> {
    let apart = |a: &f32, b: &f32| wrap(a - b).abs().to_degrees();
    let (mut now, mut ms) = (yaw()?, TAP_MS);
    for _ in 0..TAPS {
        if apart(&now, &to) <= LOOSE {
            break;
        }
        input.stick("up", ms)?;
        let after = at_rest(yaw, apart, &mut |d| {
            wait(d);
            Ok(())
        })?;
        if apart(&now, &after) > LEARN {
            ms *= 2;
        }
        now = after;
    }
    Ok(())
}

/// A point [`FAR`] from the camera at `eye` along Link's bearing from
/// `link` to `at`, at the look's `pitch`: a look at it runs the way he
/// should face, its pitch kept.
fn along(eye: [f32; 3], pitch: f32, link: [f32; 3], at: [f32; 3]) -> [f32; 3] {
    let [ux, uz] = flat_dir(link, at);
    [
        eye[0] + ux * FAR,
        eye[1] + FAR * pitch.tan(),
        eye[2] + uz * FAR,
    ]
}

/// Where the game's camera actor sits.
pub(super) fn camera<M: Memory>(dev: &Dev<M>) -> Result<u64> {
    let camera = evidence::named(dev, actor::PLAYER_CAMERA)?;
    Ok(camera.context("no camera actor in the game")?.at)
}

/// Turn Link to face `at`, finer than the stick's eighths can: the right
/// stick turns the camera to look along his bearing to `at`, then taps
/// ahead turn him the way it looks, as the stick goes by the camera.
pub fn face<M: Memory, I: Input>(dev: &Dev<M>, input: &mut I, at: [f32; 3]) -> Result<()> {
    let camera = camera(dev)?;
    let look = || view(dev, camera);
    let now = look()?;
    let ahead = along(now.at, now.pitch, dev.link()?, at);
    let (look, _) = turn_to(&look, input, None, ahead, &sleep)?;
    follow(&|| dev.yaw(), input, look.yaw, &sleep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::Path;

    /// A camera at `at` looking along `look` (a unit vector), with an
    /// upright frame round it.
    fn pose(at: [f32; 3], look: [f32; 3]) -> [f32; 12] {
        // Only the third column is read: minus the look.
        let mut p = [0.0; 12];
        p[..3].copy_from_slice(&at);
        p[5] = -look[0];
        p[8] = -look[1];
        p[11] = -look[2];
        p
    }

    #[test]
    fn the_look_is_minus_the_third_column() {
        // As read live: the camera above Link looking 70 degrees down, +Z.
        let raw = [
            -1.376, 104.923, -1.924, -1.0, 0.006, -0.002, 0.0, 0.342, 0.940, 0.006, 0.940, -0.342,
        ];
        let v = View::of(raw);
        assert!((v.pitch.to_degrees() + 70.0).abs() < 0.5, "{v:?}");
        assert!(v.yaw.to_degrees().abs() < 1.0, "{v:?}");
    }

    #[test]
    fn a_target_up_and_ahead_wants_the_look_raised() {
        let level = View::of(pose([0.0, 100.0, 0.0], [0.0, 0.0, 1.0]));
        let (up, side) = level.off([0.0, 110.0, 10.0]);
        assert!((up - 45.0).abs() < 0.01);
        assert!(side.abs() < 0.01);
        // To +X is a positive yaw, as Link's.
        let (_, side) = level.off([10.0, 100.0, 0.0]);
        assert!((side - 90.0).abs() < 0.01);
        // The short way round across the back.
        let back = View::of(pose([0.0; 3], [0.1f32.sin(), 0.0, -(0.1f32.cos())]));
        let (_, side) = back.off([-(0.1f32.sin()), 0.0, -(0.1f32.cos())]);
        assert!(side.abs() < 12.0, "{side}");
    }

    #[test]
    fn a_look_along_links_bearing_keeps_its_pitch() {
        // The camera behind and above Link, looking 20 degrees down.
        let (link, at) = ([0.0, 0.0, 0.0], [3.0, 1.0, 4.0]);
        let pitch = -20f32.to_radians();
        let eye = [0.5, 2.0, -3.0];
        let look = View {
            at: eye,
            pitch,
            yaw: 3f32.atan2(4.0),
        };
        let (up, side) = look.off(along(eye, pitch, link, at));
        assert!(up.abs() < 0.01 && side.abs() < 0.01, "{up} {side}");
    }

    #[test]
    fn an_axis_pushes_toward_the_turn_for_as_long_as_its_rate_says() {
        let [pitch, _] = axes();
        assert_eq!(pitch.turn(1.0, NEAR), None);
        assert_eq!(pitch.turn(30.0, NEAR), Some(("RUp", 500)));
        assert_eq!(pitch.turn(-30.0, NEAR), Some(("RDown", 500)));
        assert_eq!(pitch.turn(1.5, NEAR), Some(("RUp", SHORTEST)));
        assert_eq!(pitch.turn(200.0, NEAR), Some(("RUp", LONGEST)));
    }

    #[test]
    fn a_stuck_pitch_leaves_the_yaw_its_turns() {
        let axes = axes();
        let behind = (4.7, -171.9);
        let first = next_push(&axes, behind, NEAR, None).unwrap();
        assert_eq!(first.0, 0);
        let second = next_push(&axes, behind, NEAR, Some(0)).unwrap();
        assert_eq!(second.0, 1, "the pitch had its turn");
        assert_eq!(next_push(&axes, behind, NEAR, Some(1)).unwrap().0, 0);
        // One near enough takes no turn from the other.
        assert_eq!(next_push(&axes, (4.7, 0.5), NEAR, Some(0)).unwrap().0, 0);
        assert_eq!(next_push(&axes, (0.5, 9.0), NEAR, Some(1)).unwrap().0, 1);
        assert_eq!(next_push(&axes, (0.5, 0.5), NEAR, None), None);
    }

    #[test]
    fn an_axis_learns_which_way_and_how_fast_it_turns() {
        let [_, mut yaw] = axes();
        // RLeft turned the yaw down 12 degrees in 200 ms: left is less.
        yaw.learn("RLeft", 200, -12.0);
        assert_eq!(yaw.turn(30.0, NEAR), Some(("RRight", 500)));
        // Too small a turn to learn from.
        yaw.learn("RRight", 34, 0.2);
        assert_eq!(yaw.turn(-6.0, NEAR), Some(("RLeft", 100)));
    }

    /// A game that answers a stick late and in steps, as measured on the Mac
    /// at 30 frames a second (2026-12-23): a push turns nothing for its first
    /// 200 ms, then 4.5 degrees a frame for as many frames as it lasted.
    #[derive(Default)]
    struct Slow {
        /// The camera's yaw and Link's, in degrees.
        camera: f32,
        link: f32,
        /// What each still has to turn, and in how long it starts.
        owed: (f32, f32),
        starts: u64,
        /// How far one tap of 80 ms turns him: past a half turn on land.
        tap: f32,
        /// Taps left that do nothing.
        deaf: usize,
        taps: Vec<u64>,
    }

    struct Pad<'a>(&'a RefCell<Slow>);

    impl Slow {
        fn pass(&mut self, wait: Duration) {
            let ms = wait.as_millis() as u64;
            let ran = ms.saturating_sub(self.starts);
            self.starts = self.starts.saturating_sub(ms);
            let step = |owed: &mut f32, most: f32| {
                let by = owed.clamp(-most, most);
                *owed -= by;
                by
            };
            let frames = (ran / 33) as f32;
            self.camera += step(&mut self.owed.0, 4.5 * frames);
            self.link += step(&mut self.owed.1, 15.0 * frames);
        }
    }

    impl Input for Pad<'_> {
        fn running(&self) -> bool {
            true
        }
        fn launch(&mut self, _: Option<&Path>) -> Result<()> {
            unreachable!()
        }
        fn keys(&self) -> Result<()> {
            Ok(())
        }
        fn hold(&mut self, button: &str, ms: u64) -> Result<()> {
            let mut game = self.0.borrow_mut();
            let button = button.strip_prefix("ZR+").unwrap_or(button);
            if button == "ZR" {
                game.pass(Duration::from_millis(ms));
                return Ok(());
            }
            let way = if button == "RLeft" { 4.5 } else { -4.5 };
            game.owed.0 += way * ms.div_ceil(34) as f32;
            game.starts = 200;
            game.pass(Duration::from_millis(ms));
            Ok(())
        }
        fn stick(&mut self, _: &str, ms: u64) -> Result<()> {
            let mut game = self.0.borrow_mut();
            game.taps.push(ms);
            if game.deaf > 0 {
                game.deaf -= 1;
                return Ok(());
            }
            let most = game.tap * ms as f32 / TAP_MS as f32;
            // He turns the short way round, whichever way the camera came.
            let by = wrap((game.camera - game.link).to_radians()).to_degrees();
            game.owed.1 = by.clamp(-most, most);
            game.starts = 200;
            game.pass(Duration::from_millis(ms));
            Ok(())
        }
        fn shot(&mut self, _: &Path) -> Result<()> {
            unreachable!()
        }
    }

    /// Link's taps and how far he ends off a bearing of `at` degrees.
    fn turned(game: Slow, at: f32) -> (Vec<u64>, f32) {
        let game = RefCell::new(game);
        let wait = |d| game.borrow_mut().pass(d);
        let look = || {
            Ok(View {
                at: [0.0; 3],
                pitch: 0.0,
                yaw: wrap(game.borrow().camera.to_radians()),
            })
        };
        let yaw = || Ok(wrap(game.borrow().link.to_radians()));
        let (sin, cos) = at.to_radians().sin_cos();
        let ahead = [FAR * sin, 0.0, FAR * cos];
        let (end, _) = turn_to(&look, &mut Pad(&game), None, ahead, &wait).unwrap();
        follow(&yaw, &mut Pad(&game), end.yaw, &wait).unwrap();
        let off = wrap(at.to_radians() - yaw().unwrap()).to_degrees().abs();
        (game.into_inner().taps, off)
    }

    /// 43 of 54 `face` calls ended off their target, up to 160 degrees: the
    /// camera was read before a push had turned it (Mac, 2026-12-23).
    #[test]
    fn a_camera_that_answers_late_still_ends_on_the_bearing() {
        for at in [7.0, -20.0, 95.0, 178.0, -140.0] {
            let land = Slow {
                tap: 180.0,
                ..Slow::default()
            };
            let (taps, off) = turned(land, at);
            assert_eq!(taps, [TAP_MS], "{at}");
            assert!(off <= LOOSE, "{at}: {off} off");
        }
    }

    #[test]
    fn a_camera_in_aim_is_read_once_it_stands_still() {
        for at in [9.0, -18.0, 45.0] {
            let game = RefCell::new(Slow::default());
            let look = || {
                Ok(View {
                    at: [0.0; 3],
                    pitch: 0.0,
                    yaw: wrap(game.borrow().camera.to_radians()),
                })
            };
            let (sin, cos) = f32::to_radians(at).sin_cos();
            let ahead = [FAR * sin, 0.0, FAR * cos];
            let wait = |_| unreachable!("ZR is held through every wait");
            let (end, turns) = turn_to(&look, &mut Pad(&game), Some("ZR"), ahead, &wait).unwrap();
            let rest = View {
                yaw: wrap(game.borrow().camera.to_radians()),
                ..end
            };
            assert!(end.apart(&rest) < 0.5, "{at}: still turning");
            assert!(
                end.off(ahead).1.abs() <= NEAR && turns < 6,
                "{at}: {turns} turns"
            );
        }
    }

    #[test]
    fn a_tap_that_turned_him_partway_grows_and_one_that_did_nothing_doesnt() {
        let water = Slow {
            tap: 25.0,
            ..Slow::default()
        };
        let (taps, off) = turned(water, 150.0);
        assert_eq!(taps, [80, 160, 320]);
        assert!(off <= LOOSE, "{off} off");
        let deaf = Slow {
            tap: 180.0,
            deaf: 2,
            ..Slow::default()
        };
        let (taps, off) = turned(deaf, 60.0);
        assert_eq!(taps, [80; 3]);
        assert!(off <= LOOSE, "{off} off");
    }
}

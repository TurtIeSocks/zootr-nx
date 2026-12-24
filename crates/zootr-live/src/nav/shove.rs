//! One push of the stick and the verdict on it: how far it took Link, and
//! what stopped him. The `move` command's answer.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use anyhow::{Result, ensure};
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::drive::{Drive, SPEED};
use super::here;
use super::scene::{BorderKind, Entry, scene};
use crate::dev::Dev;
use crate::live::Memory;
use crate::play::Input;
use zootr_derive::nav::Level;
use zootr_game::checks::xyz;

/// A height changed by more than this is a drop or a climb, in m.
pub(super) const LEVEL: f32 = 0.5;
/// `move`: a push that covers this share of the distance is free, and
/// under `SLOWED` is blocked.
const FREE: f32 = 0.8;
const SLOWED: f32 = 0.3;
/// Walls this many hours apart or more (90 degrees, so more than 60)
/// corner Link.
const CORNER: u8 = 3;
/// How near a wall is to be one of those that corner Link, in m.
const CLOSE: f32 = 1.0;
/// How far around Link to look for what a push met, in m.
pub const LOOK: f32 = 3.0;
/// The longest push `move` holds the stick, in s.
pub const LONGEST: f32 = 20.0;
/// How long a `move` takes at most: the map's mesh read, then the push.
pub const BUDGET: Duration = Duration::from_secs(40);

/// What a push did, judged from where Link stood before and after.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "verdict", content = "by", rename_all = "snake_case")]
pub enum Contact {
    /// Moved at least 80% of the distance.
    Free,
    /// 30% to 80%: a slope, or sliding along a wall.
    Slowed,
    /// Under 30%.
    Blocked,
    /// His height fell by this many m.
    Dropped(f32),
    /// His height rose by this many m.
    Climbed(f32),
    /// Blocked, with walls close at two hours `CORNER` (90 degrees) apart
    /// or more.
    Cornered,
    /// A loading zone took Link to another map, so where he stands isn't
    /// on this map's mesh.
    LeftMap,
    /// He fell out of the map and the game put him back ([`voided`]).
    VoidedOut,
}

impl Contact {
    /// Its word, without how far.
    pub fn word(self) -> &'static str {
        match self {
            Contact::Free => "free",
            Contact::Slowed => "slowed",
            Contact::Blocked => "blocked",
            Contact::Dropped(_) => "dropped",
            Contact::Climbed(_) => "climbed",
            Contact::Cornered => "cornered",
            Contact::LeftMap => "left map",
            Contact::VoidedOut => "voided out",
        }
    }

    /// Whether it kept Link where he was, or put him back.
    pub fn stopped(self) -> bool {
        matches!(
            self,
            Contact::Blocked | Contact::Cornered | Contact::VoidedOut
        )
    }
}

impl fmt::Display for Contact {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.word())?;
        match self {
            Contact::Dropped(m) | Contact::Climbed(m) => write!(f, " {m:.1} m"),
            _ => Ok(()),
        }
    }
}

/// A jump this far, in m, with no map change can be a void out.
const VOID: f32 = 10.0;

/// Whether a push meant to cover `expected` m that took Link from
/// `before` to `after` in one map was a void out: the game put him back
/// at a safe spot after he fell out of the map (the Shadow Temple's
/// 29.7 m pits read as arrived). He ended over [`VOID`] m further than
/// the push takes him. A flat walk longer than [`VOID`] is no void out
/// (`move` from the Shadow Temple's entry read as one twice, live), and
/// a put-back nearer than that isn't told from a walk.
pub fn voided(before: [f32; 3], after: [f32; 3], expected: f32) -> bool {
    flat(before, after) > expected + VOID
}

/// How far apart two clock hours are, in hours.
fn apart(a: u8, b: u8) -> u8 {
    let d = a.abs_diff(b) % 12;
    d.min(12 - d)
}

/// Whether Link rose or fell, and by how much.
pub(super) fn rise(before: [f32; 3], after: [f32; 3]) -> f32 {
    after[1] - before[1]
}

/// What a push meant to cover `expected` m did. `walls` are the hours of
/// the walls close to where Link stopped.
pub fn contact(before: [f32; 3], after: [f32; 3], expected: f32, walls: &[u8]) -> Contact {
    let rise = rise(before, after);
    if rise.abs() > LEVEL {
        return if rise < 0.0 {
            Contact::Dropped(-rise)
        } else {
            Contact::Climbed(rise)
        };
    }
    let moved = flat(before, after);
    if moved >= FREE * expected {
        Contact::Free
    } else if moved >= SLOWED * expected {
        Contact::Slowed
    } else if (walls.iter()).any(|&a| walls.iter().any(|&b| apart(a, b) >= CORNER)) {
        Contact::Cornered
    } else {
        Contact::Blocked
    }
}

/// One push toward an hour: where Link stood before and after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shove {
    pub hour: u8,
    pub secs: f32,
    /// His yaw before, which the hour is read from.
    pub yaw: f32,
    pub before: [f32; 3],
    pub after: [f32; 3],
    /// Whether the push took him through a loading zone.
    pub left: bool,
}

/// `move`'s answer: the verdict on a push, and where it left Link.
#[derive(Debug, Serialize)]
pub struct Moved {
    pub hour: u8,
    pub secs: f32,
    /// What the push should cover, in m.
    pub expected: f32,
    /// What it covered, in m.
    pub moved: f32,
    #[serde(flatten)]
    pub contact: Contact,
    pub link: [f32; 3],
    pub on_mesh: bool,
    /// For a block, what is there, nearest first.
    pub there: Option<Entry>,
}

/// The verdict on `push` in `level`.
pub fn judge(level: &Level, push: &Shove) -> Moved {
    let expected = SPEED * push.secs;
    // Hours from his facing before the push, the frame the push was in.
    let around = scene(
        &level.map,
        &level.mesh,
        &level.placed,
        push.after,
        push.yaw,
        LOOK,
    );
    let walls: Vec<u8> = (around.entries.iter())
        .filter(|e| e.border == Some(BorderKind::Wall) && e.distance <= CLOSE)
        .map(|e| e.hour)
        .collect();
    let contact = match push.left {
        true => Contact::LeftMap,
        false if voided(push.before, push.after, expected) => Contact::VoidedOut,
        false => contact(push.before, push.after, expected, &walls),
    };
    let blocked = matches!(contact, Contact::Blocked | Contact::Cornered);
    let there = (around.entries.into_iter()).find(|e| blocked && apart(e.hour, push.hour) <= 1);
    Moved {
        hour: push.hour,
        secs: push.secs,
        expected,
        moved: flat(push.before, push.after),
        contact,
        link: push.after,
        on_mesh: around.on_mesh && !push.left && contact != Contact::VoidedOut,
        there,
    }
}

impl fmt::Display for Moved {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "{}:00 for {:.1} s: {}, moved {:.1} of {:.1} m",
            self.hour, self.secs, self.contact, self.moved, self.expected
        )?;
        let mesh = if self.on_mesh { "on" } else { "off" };
        write!(f, ", now at {}, {mesh} the mesh", xyz(self.link))?;
        match &self.there {
            Some(there) => write!(f, "\nthere: {there}"),
            None => Ok(()),
        }
    }
}

/// What `level` holds ahead of Link at `link` facing `yaw`, within
/// [`LOOK`] and an hour of straight ahead, nearest first: what a walk
/// that stalled met.
pub fn ahead(level: &Level, link: [f32; 3], yaw: f32) -> Option<Entry> {
    let around = scene(&level.map, &level.mesh, &level.placed, link, yaw, LOOK);
    (around.entries.into_iter()).find(|e| apart(e.hour, 12) <= 1)
}

/// `hour` when it's a clock hour from Link's facing, 1 to 12.
pub fn hour(hour: u8) -> Result<u8> {
    ensure!(
        (1..=12).contains(&hour),
        "{hour} isn't a clock hour, 1 to 12"
    );
    Ok(hour)
}

/// `n` when it's above zero.
pub fn positive(n: f32) -> Result<f32> {
    ensure!(n > 0.0, "{n} isn't above zero");
    Ok(n)
}

/// `secs` when it's a push `move` holds: above zero, at most [`LONGEST`].
pub fn push_secs(secs: f32) -> Result<f32> {
    ensure!(
        positive(secs)? <= LONGEST,
        "{secs} s is longer than a push holds, {LONGEST} s"
    );
    Ok(secs)
}

/// `move`: one push toward `hour` in the running game for `secs`, judged.
pub fn moved<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
    hour: u8,
    secs: f32,
) -> Result<Moved> {
    let (hour, secs) = (self::hour(hour)?, push_secs(secs)?);
    let level = here::level(dev, romfs, game)?;
    let push = Drive::new(dev, input).shove(hour, secs)?;
    Ok(judge(&level, &push))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::sim;
    use zootr_derive::nav::fixture::{mesh, quad};
    use zootr_game::known::MapName;
    use zootr_game::placed::{Placement, Pose};

    const ORIGIN: [f32; 3] = [0.0; 3];

    #[test]
    fn each_contact_has_its_verdict() {
        let at = |x: f32, y: f32| [x, y, 0.0];
        // Expecting 5 m.
        let cases = [
            (at(4.5, 0.0), &[][..], Contact::Free),
            (at(2.0, 0.0), &[], Contact::Slowed),
            (at(1.0, 0.0), &[], Contact::Blocked),
            (at(0.0, 0.0), &[12], Contact::Blocked),
            (at(4.5, -1.25), &[], Contact::Dropped(1.25)),
            (at(0.2, 0.75), &[], Contact::Climbed(0.75)),
            // 0.5 m is level.
            (at(4.5, 0.5), &[], Contact::Free),
            // Walls 90 degrees apart, then 180, and across 12.
            (at(0.0, 0.0), &[12, 3], Contact::Cornered),
            (at(0.0, 0.0), &[9, 3], Contact::Cornered),
            (at(0.0, 0.0), &[11, 2], Contact::Cornered),
            // 60 degrees apart is not more than 60.
            (at(0.0, 0.0), &[12, 2], Contact::Blocked),
            (at(0.0, 0.0), &[11, 1], Contact::Blocked),
            // A push that got somewhere isn't cornered.
            (at(2.0, 0.0), &[12, 3], Contact::Slowed),
        ];
        for (after, walls, want) in cases {
            assert_eq!(
                contact(ORIGIN, after, 5.0, walls),
                want,
                "{after:?} {walls:?}"
            );
        }
    }

    /// A 4 m square room with a tree just past its east wall, and Link at
    /// `at` having pushed toward 12:00 while facing +X.
    fn judged(at: [f32; 3]) -> Moved {
        let level = Level::new(
            &MapName::of("FakeTest"),
            mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]),
            vec![Placement {
                name: "Tree_FakeKokiri".into(),
                hash: Some(3),
                label: None,
                pose: Pose {
                    at: [4.5, 0.0, at[2]],
                    rotate: ORIGIN,
                    scale: [1.0; 3],
                },
                presence: None,
            }],
        );
        let push = Shove {
            hour: 12,
            secs: 1.0,
            yaw: std::f32::consts::FRAC_PI_2,
            before: [at[0] - 0.1, 0.0, at[2]],
            after: at,
            left: false,
        };
        judge(&level, &push)
    }

    #[test]
    fn a_push_through_a_loading_zone_left_the_map() {
        let (eyes, mut hands) = sim::start(ORIGIN, 0.0);
        eyes.0.borrow_mut().after_push = Some(Box::new(|w| w.map = "Other".into()));
        let push = sim::drive(&eyes, &mut hands).shove(12, 1.0).unwrap();
        let level = Level::new(
            &MapName::of("FakeTest"),
            mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]),
            vec![],
        );
        let moved = judge(&level, &push);
        assert_eq!(moved.contact, Contact::LeftMap);
        assert!(moved.there.is_none() && !moved.on_mesh);
    }

    #[test]
    fn a_blocked_push_names_what_is_there() {
        let moved = judged([3.6, 0.0, 2.0]);
        assert_eq!(moved.contact, Contact::Blocked);
        assert!(moved.on_mesh);
        let there = moved.there.clone().expect("a wall ahead");
        assert_eq!((there.what.as_str(), there.hour), ("wall", 12));
        assert_eq!(there.name.as_deref(), Some("Tree_FakeKokiri"));
        let said = moved.to_string();
        assert!(
            said.starts_with("12:00 for 1.0 s: blocked, moved 0.1 of 5.0 m"),
            "{said}"
        );
        assert!(said.ends_with("there: 12:00  wall 0.4 m (tree)"), "{said}");
    }

    #[test]
    fn what_is_ahead_is_the_nearest_within_an_hour_of_his_facing() {
        let level = Level::new(
            &MapName::of("FakeTest"),
            mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]),
            vec![],
        );
        let east = std::f32::consts::FRAC_PI_2;
        let wall = ahead(&level, [3.6, 0.0, 2.0], east).expect("the east wall");
        assert_eq!((wall.what.as_str(), wall.hour), ("wall", 12));
        // Facing west from there, the east wall is behind him.
        assert!(ahead(&level, [3.6, 0.0, 2.0], -east).is_none());
    }

    #[test]
    fn a_push_into_a_corner_is_cornered() {
        let moved = judged([3.6, 0.0, 3.6]);
        assert_eq!(moved.contact, Contact::Cornered);
        assert!(moved.there.is_some());
        let json = serde_json::to_string(&moved).unwrap();
        assert!(json.contains(r#""verdict":"cornered""#), "{json}");
    }

    #[test]
    fn a_free_push_names_nothing() {
        let level = Level::new(
            &MapName::of("FakeTest"),
            mesh(&[quad(0.0, 0.0, 20.0, 4.0, 0.0)]),
            vec![],
        );
        let push = Shove {
            hour: 12,
            secs: 1.0,
            yaw: std::f32::consts::FRAC_PI_2,
            before: [1.0, 0.0, 2.0],
            after: [6.0, 0.0, 2.0],
            left: false,
        };
        let moved = judge(&level, &push);
        assert_eq!((moved.contact, &moved.there), (Contact::Free, &None));
        let json = serde_json::to_string(&moved).unwrap();
        assert!(json.contains(r#""verdict":"free""#), "{json}");
    }

    /// A jump far past the push is a void out; a long walk, a long fall
    /// straight down and a near put-back aren't.
    #[test]
    fn a_far_jump_with_no_map_change_voided_out() {
        let at = |x: f32, y: f32| [x, y, 0.0];
        assert!(voided(ORIGIN, at(20.0, 0.0), 5.0));
        assert!(!voided(ORIGIN, at(16.2, 0.04), 15.0), "a long flat walk");
        assert!(!voided(ORIGIN, at(2.0, -14.0), 5.0), "a fall");
        assert!(!voided(ORIGIN, at(3.0, 12.0), 5.0), "too near");
        let level = Level::new(
            &MapName::of("FakeTest"),
            mesh(&[quad(0.0, 0.0, 40.0, 4.0, 0.0)]),
            vec![],
        );
        let push = Shove {
            hour: 12,
            secs: 1.0,
            yaw: 0.0,
            before: [1.0, 0.0, 2.0],
            after: [30.0, 0.0, 2.0],
            left: false,
        };
        let moved = judge(&level, &push);
        assert_eq!(moved.contact, Contact::VoidedOut);
        assert!(moved.to_string().contains("voided out"), "{moved}");
    }

    #[test]
    fn dropped_and_climbed_say_how_far() {
        assert_eq!(Contact::Dropped(1.25).to_string(), "dropped 1.2 m");
        assert_eq!(Contact::Climbed(0.75).to_string(), "climbed 0.8 m");
        let json = serde_json::to_string(&Contact::Dropped(1.5)).unwrap();
        assert_eq!(json, r#"{"verdict":"dropped","by":1.5}"#);
    }

    #[test]
    fn a_move_takes_a_clock_hour_and_a_time_above_zero() {
        assert_eq!(hour(12).unwrap(), 12);
        assert_eq!(hour(1).unwrap(), 1);
        for bad in [0, 13] {
            let err = hour(bad).unwrap_err().to_string();
            assert_eq!(err, format!("{bad} isn't a clock hour, 1 to 12"));
        }
        assert_eq!(positive(0.5).unwrap(), 0.5);
        for bad in [0.0, -1.0, f32::NAN] {
            assert!(positive(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_push_is_held_above_zero_and_no_longer_than_the_longest() {
        assert_eq!(push_secs(1.5).unwrap(), 1.5);
        assert_eq!(push_secs(LONGEST).unwrap(), LONGEST);
        for bad in [0.0, LONGEST + 0.1, f32::INFINITY, f32::NAN] {
            assert!(push_secs(bad).is_err(), "{bad}");
        }
    }
}

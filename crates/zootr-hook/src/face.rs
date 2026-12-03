//! Facing Link a way after a warp. The warp mail carries a yaw; from then
//! on Link's update reads which way he faces and writes the turn still to
//! go to his physics record's yaw rate, which the game applies once, scaled
//! by the frame's time. Reading the facing back each frame cancels that
//! scale, so the turn lands on any frame rate. See `game/face.rs` and
//! `docs/research/link-facing.md`.

use core::f32::consts::{FRAC_PI_2, PI, TAU};

/// Updates a turn may take before it stops where it got.
pub const FRAMES: u32 = 15;
/// How near the yaw counts as facing it: 2°.
pub const CLOSE: f32 = 2.0 * PI / 180.0;
/// The rate written for a yaw difference: half of it in a frame at 60
/// fps. A write turns Link by the rate times the frame's time, so the same
/// rate turns him 2x as far at 30 fps and 2.5x on the Mac's profile
/// (research/link-facing.md). Writing the whole difference would swing
/// him past it and back for ever from 30 fps down. Half settles within
/// [`FRAMES`] from 20 fps up (in one frame at 30).
pub const RATE: f32 = 30.0;

/// A turn under way, as the hook keeps it between Link's updates: the
/// yaw in the mailbox, beside the updates left, and the actor in the list.
/// All zeros is none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    /// The Link it turns, by the low half of his address, which is all the
    /// list has room for. Another one, a map later, drops it.
    pub actor: u32,
    /// The yaw to face, 0 facing `+z`.
    pub yaw: f32,
    /// Updates left.
    pub left: u32,
}

impl Turn {
    /// A turn of `actor` to `yaw`, or none for a yaw that's NaN or past a
    /// turn either way.
    pub fn to(actor: usize, yaw: f32) -> Turn {
        let actor = actor as u32;
        match actor != 0 && yaw.is_finite() && yaw.abs() <= TAU {
            true => Turn {
                actor,
                yaw,
                left: FRAMES,
            },
            false => Turn::default(),
        }
    }
}

/// `a`, within a turn of ±π either way, brought to ±π: the difference of
/// two yaws.
pub fn wrap(a: f32) -> f32 {
    if a > PI {
        a - TAU
    } else if a < -PI {
        a + TAU
    } else {
        a
    }
}

/// The angle of `(x, y)` from `+x`, as `f32::atan2`, within 1e-4: the hook
/// has no maths library.
pub fn atan2(y: f32, x: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0.0 && ay == 0.0 {
        return 0.0;
    }
    let steep = ay > ax;
    let z = if steep { ax / ay } else { ay / ax };
    let z2 = z * z;
    let mut a = z
        * (0.999_866
            + z2 * (-0.330_299_5 + z2 * (0.180_141 + z2 * (-0.085_133 + z2 * 0.020_835_1))));
    if steep {
        a = FRAC_PI_2 - a;
    }
    if x < 0.0 {
        a = PI - a;
    }
    if y < 0.0 { -a } else { a }
}

/// This update's rate for `turn`, with `actor` updating and facing `yaw`:
/// the turn left, wrapped, times [`RATE`]. `None`, and the turn dropped,
/// for another actor, once he faces within [`CLOSE`], or after [`FRAMES`]
/// updates.
pub fn step(turn: &mut Turn, actor: usize, yaw: f32) -> Option<f32> {
    if turn.actor == 0 {
        return None;
    }
    let left = wrap(turn.yaw - yaw);
    if turn.actor != actor as u32 || turn.left == 0 || left.abs() <= CLOSE {
        *turn = Turn::default();
        return None;
    }
    turn.left -= 1;
    Some(left * RATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: usize = 0x1000;

    #[test]
    fn a_yaw_difference_wraps_to_the_short_way_round() {
        assert_eq!(wrap(0.5), 0.5);
        assert!((wrap(PI + 0.5) - (0.5 - PI)).abs() < 1e-5);
        assert!((wrap(-PI - 0.5) - (PI - 0.5)).abs() < 1e-5);
        // Facing just left of behind, a target just right turns the short
        // way, through behind.
        let left = wrap(3.0 - (-3.0));
        assert!((left - (6.0 - TAU)).abs() < 1e-5, "{left}");
        assert!(wrap(3.0 * PI - 0.01).abs() <= PI);
    }

    #[test]
    fn atan2_agrees_with_std_all_round() {
        for i in 0..720 {
            let a = i as f32 * TAU / 720.0 - PI;
            for r in [0.01, 1.0, 50.0] {
                let (y, x) = (a.sin() * r, a.cos() * r);
                let (got, want) = (atan2(y, x), y.atan2(x));
                assert!(wrap(got - want).abs() < 1e-4, "{a}: {got} vs {want}");
            }
        }
        assert_eq!(atan2(0.0, 0.0), 0.0);
    }

    #[test]
    fn a_turn_writes_whats_left_until_he_faces_it() {
        let mut turn = Turn::to(LINK, 1.0);
        let rate = step(&mut turn, LINK, 0.25).unwrap();
        assert!((rate - 0.75 * RATE).abs() < 1e-3, "{rate}");
        // The other way round, past behind.
        let rate = step(&mut turn, LINK, -2.5).unwrap();
        assert!((rate - (3.5 - TAU) * RATE).abs() < 1e-3, "{rate}");
        // Within 2°: done, and nothing more.
        assert_eq!(step(&mut turn, LINK, 1.0 - 0.03), None);
        assert_eq!(turn, Turn::default());
        assert_eq!(step(&mut turn, LINK, 0.0), None);
    }

    #[test]
    fn a_turn_stops_after_its_frames_or_with_another_link() {
        let mut turn = Turn::to(LINK, 1.0);
        for _ in 0..FRAMES {
            assert!(step(&mut turn, LINK, 0.0).is_some());
        }
        assert_eq!(step(&mut turn, LINK, 0.0), None);
        assert_eq!(turn, Turn::default());
        let mut turn = Turn::to(LINK, 1.0);
        assert_eq!(step(&mut turn, LINK + 8, 0.0), None);
        assert_eq!(step(&mut turn, LINK, 0.0), None, "dropped for good");
    }

    #[test]
    fn no_yaw_is_no_turn() {
        assert_eq!(Turn::to(LINK, f32::NAN), Turn::default());
        assert_eq!(Turn::to(LINK, f32::INFINITY), Turn::default());
        assert_eq!(Turn::to(LINK, 100.0), Turn::default());
        assert_eq!(Turn::to(0x1_0000_0000, 1.0), Turn::default());
        // Past π, it turns the short way all the same.
        let mut turn = Turn::to(LINK, 4.0);
        let rate = step(&mut turn, LINK, 0.0).unwrap();
        assert!((rate - (4.0 - TAU) * RATE).abs() < 1e-3, "{rate}");
    }

    /// Link turns by the rate times the frame's time: `gain` is that time
    /// in 60ths of a second (1 at 60 fps, 2 at 30, 2.5 on the Mac, 3 at 20).
    #[test]
    fn a_turn_settles_within_its_frames_at_any_frame_rate() {
        for gain in [0.8, 1.0, 2.0, 2.5, 3.0] {
            let mut yaw = 0.0;
            let mut turn = Turn::to(LINK, 3.1);
            while let Some(rate) = step(&mut turn, LINK, yaw) {
                yaw = wrap(yaw + rate / 60.0 * gain);
            }
            assert!(
                wrap(3.1 - yaw).abs() <= CLOSE,
                "gain {gain}: stopped at {yaw}"
            );
        }
    }
}

//! `dev act`: one of Link's movement tricks, played as its control steps
//! while his position is read every frame, then where it took him: how
//! far, which way by clock hour from where he faced before it, how high
//! and how low.
//!
//! The remake's inputs (other machine, 2026-12-01, Gerudo Training
//! Ground's lobby): with ZL held to lock his facing, the stick back and X
//! flips him 2.5 m back, rising 0.4 m, and the stick to a side and X hops
//! him 2.6 m that way. A, with ZL and the stick back, flips him the same,
//! but A beside a thing uses it, so X it is. A while running rolls him. X
//! with ZL and the stick forward jumps him 3.3 m ahead.

use std::fmt;
use std::time::Duration;

use anyhow::Result;
use ounce_formats::vec3::flat;
use serde::{Deserialize, Serialize};

use super::Dev;
use crate::live::Memory;
use crate::nav::trace::{self, Step, Traced};
use crate::play::Input;
use zootr_derive::nav::{clockwise, hour};

/// How long to keep reading after the last step, in s: long enough to land.
const SETTLE: f32 = 1.2;
/// How long an [`act`] takes at most: its steps, a few tenths each, then
/// [`SETTLE`].
pub const BUDGET: Duration = Duration::from_secs(10);

/// A movement trick.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[schemars(
    description = "A movement trick: a backflip, a sidehop either way, a roll, a jump attack, or a sword slash."
)]
pub enum Move {
    Backflip,
    SidehopLeft,
    SidehopRight,
    Roll,
    JumpAttack,
    /// A sword swing, at a target when given one.
    Slash,
}

impl Move {
    /// Its word, as a tool names it.
    pub fn word(self) -> &'static str {
        match self {
            Move::Backflip => "backflip",
            Move::SidehopLeft => "sidehop-left",
            Move::SidehopRight => "sidehop-right",
            Move::Roll => "roll",
            Move::JumpAttack => "jump-attack",
            Move::Slash => "slash",
        }
    }

    /// Its control steps: a lock (ZL held), then the stick and the button
    /// together, ZL held on through the landing.
    pub fn steps(self) -> Vec<Step> {
        let hold = |b: &str, s| Step::Hold(b.into(), s);
        let locked = |stick: &str| {
            vec![
                hold("ZL", 0.3),
                hold(&format!("ZL+{stick}+X"), 0.3),
                hold("ZL", 0.6),
            ]
        };
        match self {
            Move::Backflip => locked("LDown"),
            Move::SidehopLeft => locked("LLeft"),
            Move::SidehopRight => locked("LRight"),
            // A run first: A standing still uses what's ahead.
            Move::Roll => vec![hold("LUp", 0.4), hold("LUp+A", 0.2), Step::Wait(0.6)],
            // A jump ahead, and the sword (Y) swung in the air.
            Move::JumpAttack => vec![
                hold("ZL", 0.3),
                hold("ZL+LUp+X", 0.12),
                hold("ZL+Y", 0.2),
                hold("ZL", 0.6),
            ],
            Move::Slash => super::fight::steps(),
        }
    }

    /// Whether it takes Link somewhere: a slash swings where he stands.
    pub fn travels(self) -> bool {
        self != Move::Slash
    }

    /// The clock hour it should take Link toward, from his facing.
    pub fn hour(self) -> u8 {
        match self {
            Move::Backflip => 6,
            Move::SidehopLeft => 9,
            Move::SidehopRight => 3,
            Move::Roll | Move::JumpAttack | Move::Slash => 12,
        }
    }
}

/// What a trick did to Link.
#[derive(Debug, Serialize)]
pub struct Acted {
    pub r#move: Move,
    /// Which way he went, by clock hour from his facing before it, and
    /// whether that's the trick's own. No hour for a move that doesn't
    /// travel, which can't go the wrong way.
    pub hour: Option<u8>,
    pub went_right: bool,
    #[serde(flatten)]
    pub trace: Traced,
}

impl fmt::Display for Acted {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let t = &self.trace;
        let Some(hour) = self.hour else {
            return write!(f, "{:?}: pressed {}", self.r#move, t.steps.join(", "));
        };
        let way = match self.went_right {
            true => "",
            false => " (not the trick's way)",
        };
        writeln!(
            f,
            "{:?}: {:.2} m toward {hour}:00{way}",
            self.r#move, t.flat
        )?;
        write!(
            f,
            "start {:.2?} end {:.2?}\nrise {:.2} m, fall {:.2} m",
            t.start, t.end, t.rise, t.fall
        )
    }
}

/// Which way Link went from `start` to `end`, by clock hour from `yaw`,
/// and whether it's the trick's own hour, an hour either side allowed.
/// A trick that barely moved him went nowhere.
pub fn judged(m: Move, yaw: f32, start: [f32; 3], end: [f32; 3]) -> (u8, bool) {
    let at = hour(clockwise(yaw, start, end));
    let apart = (i16::from(at) - i16::from(m.hour())).rem_euclid(12);
    let moved = flat(start, end) >= 0.5;
    (at, moved && (apart <= 1 || apart == 11))
}

/// Play `m` and say where it took Link.
pub fn act<M: Memory, I: Input>(dev: &Dev<M>, input: &mut I, m: Move) -> Result<Acted> {
    let yaw = dev.yaw()?;
    let trace = trace::trace(dev, input, &m.steps(), SETTLE, None)?;
    let (hour, went_right) = match m.travels() {
        true => judged(m, yaw, trace.start, trace.end),
        false => (0, true),
    };
    Ok(Acted {
        r#move: m,
        hour: m.travels().then_some(hour),
        went_right,
        trace,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_reads_as_the_command_line_writes_it() {
        zootr_game::world::same_words::<Move>();
    }

    #[test]
    fn a_flip_and_the_hops_are_a_locked_stick_and_x() {
        let lines: Vec<_> = (Move::Backflip.steps().iter())
            .map(Step::to_string)
            .collect();
        assert_eq!(lines, ["ZL~0.3", "ZL+LDown+X~0.3", "ZL~0.6"]);
        let left = Move::SidehopLeft.steps()[1].to_string();
        assert_eq!(left, "ZL+LLeft+X~0.3");
        // Every step is a control line the game takes.
        for m in [
            Move::Backflip,
            Move::SidehopLeft,
            Move::SidehopRight,
            Move::Roll,
            Move::JumpAttack,
        ] {
            for step in m.steps() {
                assert_eq!(Step::parse(&step.to_string()).unwrap(), step);
            }
        }
    }

    #[test]
    fn a_trick_is_judged_by_the_hour_it_took_link() {
        // Facing +Z (yaw 0), as live in the lobby: the backflip went 2.5 m
        // back.
        let start = [-1.7, 99.25, -6.0];
        let back = [-1.9, 99.25, -8.7];
        assert_eq!(judged(Move::Backflip, 0.0, start, back), (6, true));
        assert!(!judged(Move::SidehopLeft, 0.0, start, back).1);
        assert!(!judged(Move::Backflip, 0.0, start, [-1.7, 99.25, -6.2]).1);
    }
}

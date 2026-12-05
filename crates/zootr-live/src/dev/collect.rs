//! `dev collect`: take a pickup (a silver rupee, a token, a freestanding
//! item) by touching it, as a player does, and say from evidence that it
//! went: its live actor gone, and the flags and counts that changed.
//!
//! A run through it comes first, from a few m off on Link's side of it;
//! then a jump through it, for one floating above his head; then, warped
//! onto it, A, for one that waits to be picked up.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use super::Dev;
use super::evidence::{self, Watch};
use crate::gamedata::GameData;
use crate::live::Memory;
use crate::live::actors::Hidden;
use crate::nav::drive::{Drive, Sense};
use crate::nav::trace::{self, Step};
use crate::play::Input;

/// How far from the pickup each try starts, in m.
const BACK: f32 = 2.5;

/// How long to keep reading after a try, in s.
const SETTLE: f32 = 0.8;

/// One way of taking a pickup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Try {
    RunThrough,
    JumpThrough,
    PressA,
}

impl Try {
    const ALL: [Try; 3] = [Try::RunThrough, Try::JumpThrough, Try::PressA];

    /// Its control steps, Link already facing the pickup.
    fn steps(self) -> Vec<Step> {
        let hold = |b: &str, s| Step::Hold(b.into(), s);
        match self {
            Try::RunThrough => vec![hold("LUp", 1.0)],
            // X with no lock jumps him, and the run carries him through.
            Try::JumpThrough => vec![hold("LUp", 0.3), hold("LUp+X", 0.3), hold("LUp", 0.5)],
            Try::PressA => vec![hold("A", 0.2)],
        }
    }
}

/// Where a try starts: [`BACK`] m from `target` toward `link`, flat, at the
/// target's height. Straight behind +Z when he stands on it.
pub fn start(target: [f32; 3], link: [f32; 3]) -> [f32; 3] {
    let (dx, dz) = (link[0] - target[0], link[2] - target[2]);
    let len = dx.hypot(dz);
    let (dx, dz) = match len > 0.1 {
        true => (dx / len, dz / len),
        false => (0.0, 1.0),
    };
    [target[0] + dx * BACK, target[1], target[2] + dz * BACK]
}

/// What collecting did.
#[derive(Debug, Serialize)]
pub struct Collected {
    pub hash: u64,
    pub name: String,
    pub at: [f32; 3],
    /// The tries made, in order. When it went, it went during the last.
    pub tries: Vec<Try>,
    pub gone: bool,
    pub flags: Vec<String>,
    pub changed: Vec<String>,
    /// The frame saved, by a caller that asked for one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot: Option<PathBuf>,
}

impl fmt::Display for Collected {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [x, y, z] = self.at;
        let how = match (self.gone, self.tries.last()) {
            (true, Some(last)) => format!("gone after {last:?}"),
            _ => "still there".to_string(),
        };
        write!(
            f,
            "{} {} at {x:.1},{y:.1},{z:.1}: {how}",
            self.name, self.hash
        )?;
        write!(f, "\ntried {:?}", self.tries)?;
        for line in &self.flags {
            write!(f, "\nflag {line}")?;
        }
        for line in &self.changed {
            write!(f, "\nchanged {line}")?;
        }
        if let Some(shot) = &self.shot {
            write!(f, "\nframe: {}", shot.display())?;
        }
        Ok(())
    }
}

/// How many times A is pressed to close a get's text before giving up.
const PAGES: usize = 12;

/// How long after each press before the next look.
const PAGE: Duration = Duration::from_millis(600);

/// What dismissing text did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Dismissed {
    pub presses: usize,
    /// Whether the game was in play again by the last look.
    pub quiet: bool,
}

impl fmt::Display for Dismissed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let state = match self.quiet {
            true => "quiet",
            false => "still busy",
        };
        let presses = match self.presses {
            1 => "press",
            _ => "presses",
        };
        write!(f, "{state} after {} {presses} of A", self.presses)
    }
}

/// Press A while an event (a get's fanfare and text) plays, until it ends
/// or [`PAGES`] presses go by.
pub fn dismiss<S: Sense, I: Input>(game: &S, input: &mut I) -> Result<Dismissed> {
    dismissing(game, input, PAGE)
}

fn dismissing<S: Sense, I: Input>(game: &S, input: &mut I, page: Duration) -> Result<Dismissed> {
    for presses in 0..=PAGES {
        if !game.busy()? {
            return Ok(Dismissed {
                presses,
                quiet: true,
            });
        }
        if presses == PAGES {
            break;
        }
        input.press("A")?;
        std::thread::sleep(page);
    }
    Ok(Dismissed {
        presses: PAGES,
        quiet: false,
    })
}

/// While an event plays (a get's window), give `opened` its turn, then
/// [`dismiss`] it. `None` when none played, or a map loads: a load is
/// nothing to close, and A pressed through it lands in play beyond.
pub fn close<S: Sense, I: Input>(
    game: &S,
    input: &mut I,
    opened: &mut impl FnMut(&mut I) -> Result<()>,
) -> Result<Option<Dismissed>> {
    closing(game, input, opened, PAGE)
}

fn closing<S: Sense, I: Input>(
    game: &S,
    input: &mut I,
    opened: &mut impl FnMut(&mut I) -> Result<()>,
    page: Duration,
) -> Result<Option<Dismissed>> {
    let state = game.state()?;
    if !state.event || state.loading {
        return Ok(None);
    }
    opened(input)?;
    dismissing(game, input, page).map(Some)
}

/// Collect the pickup whose placement hash is `hash`, trying each way in
/// turn until its live actor is gone.
pub fn collect<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    hash: u64,
) -> Result<Collected> {
    Ok(collect_with(dev, gd, input, hash, |_| Ok(()))?.0)
}

/// [`collect`], giving `opened` its turn while a try's get plays, before
/// it closes, with what the last close took.
pub fn collect_with<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    hash: u64,
    mut opened: impl FnMut(&mut I) -> Result<()>,
) -> Result<(Collected, Option<Dismissed>)> {
    let pickup = evidence::live(dev, hash)?
        .with_context(|| format!("{hash} has no live actor: taken already, or not loaded"))?;
    ensure!(
        pickup.hidden == Hidden::Shown,
        "{hash} is hidden ({:?}): the game shows it only once its room asks",
        pickup.hidden
    );
    let at = pickup.pos;
    let from = start(at, dev.link()?);
    let mut watch = Watch::start(dev, gd)?;
    let mut tries = vec![];
    let mut gone = false;
    let mut closed = None;
    for t in Try::ALL {
        match t {
            Try::PressA => dev.warp(at)?,
            _ => dev.warp(from)?,
        };
        Drive::new(dev, input).face(at)?;
        trace::trace(dev, input, &t.steps(), SETTLE, None)?;
        tries.push(t);
        // A get holds the pickup over Link's head until its text closes.
        closed = close(dev, input, &mut opened)?.or(closed);
        if evidence::live(dev, hash)?.is_none() {
            gone = true;
            break;
        }
    }
    let changes = watch.changes()?;
    let (flags, changed) = evidence::split(&changes);
    let collected = Collected {
        hash,
        name: pickup.name,
        at,
        tries,
        gone,
        flags,
        changed,
        shot: None,
    };
    Ok((collected, closed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::sim;

    #[test]
    fn a_try_starts_a_few_m_off_on_links_side_at_the_pickups_height() {
        let target = [0.0, 5.0, 0.0];
        assert_eq!(start(target, [10.0, 0.0, 0.0]), [BACK, 5.0, 0.0]);
        assert_eq!(start(target, [0.0, 5.0, 0.0]), [0.0, 5.0, BACK]);
    }

    #[test]
    fn a_run_comes_first_then_a_jump_then_a() {
        assert_eq!(Try::ALL[0].steps(), [Step::Hold("LUp".into(), 1.0)]);
        assert!(
            Try::ALL[1]
                .steps()
                .iter()
                .any(|s| s.to_string().contains("+X"))
        );
        assert_eq!(Try::ALL[2].steps(), [Step::Hold("A".into(), 0.2)]);
    }

    /// A game in an event that ends after `after` presses of A, or never.
    fn text(after: Option<usize>) -> (sim::Eyes, sim::Hands) {
        let (eyes, hands) = sim::start([0.0; 3], 0.0);
        let mut world = eyes.0.borrow_mut();
        world.event = after != Some(0);
        world.after_press = Some(Box::new(move |w: &mut sim::World| {
            w.event = Some(w.presses.len()) != after;
        }));
        drop(world);
        (eyes, hands)
    }

    fn dismissed(after: Option<usize>) -> (Dismissed, Vec<String>) {
        let (eyes, mut hands) = text(after);
        let done = dismissing(&eyes, &mut hands, Duration::ZERO).unwrap();
        (done, eyes.0.borrow().presses.clone())
    }

    #[test]
    fn a_quiet_game_needs_no_presses() {
        let (done, presses) = dismissed(Some(0));
        assert_eq!(
            done,
            Dismissed {
                presses: 0,
                quiet: true
            }
        );
        assert!(presses.is_empty());
        assert_eq!(done.to_string(), "quiet after 0 presses of A");
    }

    #[test]
    fn one_press_is_one_press() {
        let (done, _) = dismissed(Some(1));
        assert_eq!(done.to_string(), "quiet after 1 press of A");
    }

    #[test]
    fn text_closed_by_the_third_press_is_quiet_after_three() {
        let (done, presses) = dismissed(Some(3));
        assert_eq!(
            done,
            Dismissed {
                presses: 3,
                quiet: true
            }
        );
        assert_eq!(presses, ["A"; 3]);
    }

    #[test]
    fn the_caller_gets_its_turn_before_the_close() {
        let (eyes, mut hands) = text(Some(2));
        let mut turns = vec![];
        let mut opened = |hands: &mut sim::Hands| {
            turns.push(hands.0.borrow().presses.len());
            Ok(())
        };
        let closed = closing(&eyes, &mut hands, &mut opened, Duration::ZERO).unwrap();
        assert_eq!(turns, [0], "once, before any A");
        assert_eq!(
            closed,
            Some(Dismissed {
                presses: 2,
                quiet: true
            })
        );
    }

    #[test]
    fn nothing_open_takes_no_turn_and_no_press() {
        let (eyes, mut hands) = text(Some(0));
        let mut turns = 0;
        let mut opened = |_: &mut sim::Hands| {
            turns += 1;
            Ok(())
        };
        let closed = closing(&eyes, &mut hands, &mut opened, Duration::ZERO).unwrap();
        assert_eq!((closed, turns), (None, 0));
        assert!(eyes.0.borrow().presses.is_empty());
    }

    #[test]
    fn a_load_is_not_something_to_close() {
        for event in [false, true] {
            let (eyes, mut hands) = sim::start([0.0; 3], 0.0);
            let mut world = eyes.0.borrow_mut();
            (world.loading, world.event) = (true, event);
            drop(world);
            let mut turns = 0;
            let mut opened = |_: &mut sim::Hands| {
                turns += 1;
                Ok(())
            };
            let closed = closing(&eyes, &mut hands, &mut opened, Duration::ZERO).unwrap();
            assert_eq!((closed, turns), (None, 0), "event {event}");
            assert!(eyes.0.borrow().presses.is_empty());
        }
    }

    #[test]
    fn text_that_never_closes_stops_after_twelve_presses() {
        let (done, presses) = dismissed(None);
        assert_eq!(
            done,
            Dismissed {
                presses: PAGES,
                quiet: false
            }
        );
        assert_eq!(presses.len(), 12);
        assert_eq!(done.to_string(), "still busy after 12 presses of A");
    }
}

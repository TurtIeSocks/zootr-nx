//! `dev collect`: take a pickup (a silver rupee, a token, a freestanding
//! item) by touching it, as a player does, and say from evidence that it
//! went: its live actor gone, and the flags and counts that changed.
//!
//! A run through it comes first, from a few m off on Link's side of it;
//! then a jump through it, for one floating above his head; then, warped
//! onto it, A, for one that waits to be picked up.

use std::fmt;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use super::Dev;
use super::evidence::{self, Watch};
use crate::gamedata::GameData;
use crate::live::Memory;
use crate::live::actors::Hidden;
use crate::nav::drive::Drive;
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
        Ok(())
    }
}

/// How many times A is pressed to close a get's text before giving up.
const PAGES: usize = 12;

/// Press A while an event (a get's fanfare and text) plays, until it ends.
fn through_text<M: Memory, I: Input>(dev: &Dev<M>, input: &mut I) -> Result<()> {
    for _ in 0..PAGES {
        if !dev.busy()? {
            return Ok(());
        }
        input.press("A")?;
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    Ok(())
}

/// Collect the pickup whose placement hash is `hash`, trying each way in
/// turn until its live actor is gone.
pub fn collect<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    hash: u64,
) -> Result<Collected> {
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
    for t in Try::ALL {
        match t {
            Try::PressA => dev.warp(at)?,
            _ => dev.warp(from)?,
        };
        Drive::new(dev, input).face(at)?;
        trace::trace(dev, input, &t.steps(), SETTLE, None)?;
        tries.push(t);
        // A get holds the pickup over Link's head until its text closes.
        through_text(dev, input)?;
        if evidence::live(dev, hash)?.is_none() {
            gone = true;
            break;
        }
    }
    let changes = watch.changes()?;
    let flags: Vec<_> = evidence::flags(&changes).into_iter().cloned().collect();
    let others: Vec<_> = (changes.iter())
        .filter(|c| c.turned_on().is_none())
        .cloned()
        .collect();
    Ok(Collected {
        hash,
        name: pickup.name,
        at,
        tries,
        gone,
        flags: evidence::lines(&flags),
        changed: evidence::lines(&others),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

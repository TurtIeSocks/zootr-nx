//! The gauntlet's judge, with no model: A through every line and the
//! first choice of every box (maintainer, 2026-11-25: no model in the
//! gauntlet). A spot its turns don't get through is pressed on as any is,
//! and fails as a stall or as nothing.

use anyhow::Result;

use crate::sweep::judge::{Answer, Judge, Look};

/// A presses.
#[derive(Default)]
pub struct Scripted;

impl Judge for Scripted {
    fn look(&mut self, _: &Look) -> Result<Answer> {
        Ok(Answer::Press {
            button: "A".into(),
            why: "scripted".into(),
        })
    }
}

//! Landing a pond fish that holds a check.

use std::time::Instant;

use anyhow::{Result, bail};

use super::Sweeper;
use crate::live;
use crate::nav::fish::{self, Fished};
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::verdict::Evidence;
use oot_api::{MiniGameFishing, Step};
use zootr_ids::steps;

/// The fishing's quest is at this step while Link has the rod.
const FISHING: Step = MiniGameFishing::Step01;
/// The sweep holds its turn for the whole round.
const HELD: fn() -> bool = || false;

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Rent the rod, so its fee never reads as what a fish gave.
    pub(super) fn rent(&mut self) -> Result<()> {
        self.calm()?;
        fish::rent(self.dev, &mut *self.input, self.romfs, &HELD)
    }

    /// Give the rod back if Link has it out, so the game saves again.
    pub(super) fn hand_back(&mut self) -> Result<()> {
        let (quest, out) = steps::named(FISHING);
        let step = live::hash(&steps::saved(quest))?;
        if self.dev.game().get(self.gd, step)? != out {
            return Ok(());
        }
        self.calm()?;
        fish::hand_back(self.dev, &mut *self.input, self.romfs, &HELD)
    }

    /// Fish until any fish that holds a check is landed: which one bites
    /// isn't Link's to choose.
    pub(super) fn fish(&mut self, evidence: &mut Evidence) -> Result<()> {
        let end = Instant::now() + fish::BUDGET;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let input = &mut *self.input;
            let fished = fish::fish(self.dev, input, self.romfs, None, true, left, &HELD)?;
            evidence.notes.push(fished.to_string());
            match fished {
                Fished::Landed { hash: Some(_), .. } => return Ok(()),
                // A plain bass: put back for another cast.
                Fished::Landed { hash: None, .. } => {}
                _ => bail!("{fished}"),
            }
        }
    }
}

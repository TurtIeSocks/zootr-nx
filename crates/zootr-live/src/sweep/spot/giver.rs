//! Where a giver stands when Link talks to them, off their placement.

use anyhow::{Context, Result};
use ounce_formats::vec3::dist;

use super::Sweeper;
use crate::dev::evidence;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::{Halt, Planned, Trigger};
use zootr_derive::nav::Level;
use zootr_game::placed::Placement;

/// How far from their placement a giver stands before Link looks for them
/// there, in m.
const STRAYED: f32 = 3.0;

/// A halted giver as the placement Link talks to: his own, standing at
/// `at`, where his gift puts him, rather than where his track starts.
pub(super) fn stopped_at(level: &Level, halt: &Halt, at: [f32; 3]) -> Result<Placement> {
    let mut him = (level.placed.iter())
        .find(|p| p.name == halt.actor)
        .with_context(|| format!("{} isn't placed in {}", halt.actor, level.map))?
        .clone();
    him.pose.at = at;
    Ok(him)
}

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// `placed`, a giver `p` talks to, where the hour has them now, when
    /// that's off their placement: Richard's owner spends her evenings 29 m
    /// from it. What the talk asks is set again first: her map clears that
    /// Richard follows Link as it loads.
    pub(super) fn strayed(&self, p: &Planned, placed: &Placement) -> Result<Option<Placement>> {
        if !matches!(p.trigger, Trigger::Talk { counter: false, .. }) {
            return Ok(None);
        }
        self.hold(p.trigger.ready())?;
        let live = evidence::scene(self.dev)?;
        let them = live.iter().find(|a| a.name == placed.name.as_str());
        Ok(them
            .filter(|a| dist(a.pos, placed.pose.at) > STRAYED)
            .map(|a| {
                let mut there = placed.clone();
                there.pose.at = a.pos;
                there
            }))
    }
}

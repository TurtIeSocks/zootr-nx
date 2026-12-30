//! Knocking down a holder out of a sword's reach with a shot: a beehive.

use anyhow::{Result, bail};

use super::Sweeper;
use crate::dev::aim::aim;
use crate::nav::here;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::Planned;
use crate::sweep::verdict::Evidence;
use crate::sweep::wield;

/// How far to the side of the holder Link stands to shoot it, in m: under
/// it the camera can't look up far enough.
const ASIDE: f32 = 4.0;

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Shoot `p`'s holder, hung at `face`, down with what [`Self::arm`] put
    /// on ZR, from each side in turn until one hits, and say where its drop
    /// lands: the floor under it, else where he shot from.
    pub(super) fn shoot(
        &mut self,
        p: &Planned,
        face: [f32; 3],
        name: &str,
        evidence: &mut Evidence,
    ) -> Result<[f32; 3]> {
        let level = here::level(self.dev, self.romfs)?;
        let graph = level.graph();
        for stand in wield::around(&graph, face, ASIDE) {
            self.calmly(|dev| dev.warp(stand))?;
            let target = p.spot.hash.into();
            let shot = aim(
                self.dev,
                self.gd,
                &mut *self.input,
                self.romfs,
                &target,
                None,
            )?;
            self.shot(p, name, "shot", evidence);
            evidence.notes.push(shot.to_string());
            if shot.there == Some(false) {
                // No floor Link walks may lie right under it.
                let under = graph.floor_under(face, wield::DROP, |_| true);
                return Ok(under.map_or(stand, |f| f.at));
            }
        }
        bail!("no shot knocked it down")
    }
}

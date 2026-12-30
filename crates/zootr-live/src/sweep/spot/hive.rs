//! Knocking down a holder out of a sword's reach with a shot: a beehive.

use anyhow::{Result, bail};

use super::Sweeper;
use crate::dev::aim::{Weapon, aim};
use crate::nav::here;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::{Blow, Planned, Trigger};
use crate::sweep::verdict::Evidence;
use zootr_derive::nav::graph::Graph;

/// How far to the side of the holder Link stands to shoot it, in m: under
/// it the camera can't look up far enough.
const ASIDE: f32 = 4.0;
/// How far under the holder the floor he shoots from may lie, in m.
const DROP: f32 = 12.0;

/// Where Link can shoot at `on` from: the floor [`ASIDE`] of it, eight ways
/// round.
fn stands(graph: &Graph, on: [f32; 3]) -> Vec<[f32; 3]> {
    (0..8)
        .map(|i| (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos())
        .map(|(x, z)| [on[0] + x * ASIDE, on[1], on[2] + z * ASIDE])
        .filter_map(|at| Some(graph.floor_under(at, DROP, |_| true)?.at))
        .collect()
}

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Put what brings `p`'s holder down in Link's hands, when it takes more
    /// than his sword.
    pub(super) fn arm(&mut self, p: &Planned) -> Result<()> {
        let Trigger::Open {
            beat: Some(Blow::Shot),
            ..
        } = p.trigger
        else {
            return Ok(());
        };
        let weapon = match self.dev.state()?.child {
            // A seed does a hive no harm.
            true => Weapon::Boomerang,
            false => Weapon::Bow,
        };
        self.equip(weapon.item())
    }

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
        for stand in stands(&graph, face) {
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
                let under = graph.floor_under(face, DROP, |_| true);
                return Ok(under.map_or(stand, |f| f.at));
            }
        }
        bail!("no shot knocked it down")
    }
}

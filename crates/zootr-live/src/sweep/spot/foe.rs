//! Beating an enemy that holds a check, for its drop.

use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::dist;

use super::{BEAT, Sweeper};
use crate::dev::{Quarry, Sought, poll};
use crate::nav::drive::Drive;
use crate::nav::here;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::{Blow, Planned};
use crate::sweep::verdict::Evidence;
use crate::sweep::wield;
use zootr_derive::nav as graphs;
use zootr_edits::spots::Spot;
use zootr_logic::holders::pickups;

/// How far from Link the enemy may be, in m.
const WITHIN: f32 = 60.0;
/// How long it gets to show: its room still streams in as Link lands.
const SHOWS: Duration = Duration::from_secs(10);
/// How long it gets to die. A ReDead lies 20 to 27 s before it's gone.
const DIES: Duration = Duration::from_secs(60);
/// How far from where it died its drop may lie, in m, when the seed has no
/// stand-in to know it by: a Skulltula's falls down its wall.
const FELL: f32 = 20.0;
/// How far over Link an enemy may be for his sword to reach it, in m.
const OVERHEAD: f32 = 1.5;

/// How far from where its holder died `spot`'s drop is looked for. The
/// seed's own stand-in is known by its name, so it may lie anywhere near:
/// one that would fall off an edge is put on the floor nearest it.
pub(super) fn reach(spot: &Spot) -> f32 {
    match spot.taken.is_empty() {
        true => FELL,
        false => WITHIN,
    }
}

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Beat `p`'s holder, placed at `face`, `by` Link's sword or its Life,
    /// from `at` beside it. Returns where it was last seen.
    pub(super) fn fight(
        &mut self,
        p: &Planned,
        by: Blow,
        (at, face): ([f32; 3], [f32; 3]),
        name: &str,
        evidence: &mut Evidence,
    ) -> Result<[f32; 3]> {
        let level = here::level(self.dev, self.romfs)?;
        let graph = level.graph();
        let holder = (level.placed.iter())
            .find(|h| h.hash == Some(p.spot.hash))
            .with_context(|| format!("nothing in {} has its hash", level.map))?;
        let stand = graphs::stand(&graph, holder, at, WITHIN);
        let stand = graph.above(stand).unwrap_or(stand);
        self.calmly(|dev| dev.warp(stand))?;
        // Walking in can start a mini-boss's entrance.
        self.finish("A", None)?;
        let quarry = Quarry::Placement(p.spot.hash);
        let sought = self.dev.sought(self.romfs, &quarry)?;
        let flies = pickups::FLYING_POTS.places(&p.spot.holder);
        let mut seen = None;
        poll(SHOWS, BEAT / 4, || {
            seen = self.dev.quarry(&sought, WITHIN)?.map(|foe| foe.pos);
            // No longer than its drop takes to show: a Wallmaster carries
            // off a Link who stands waiting (other machine, 2026-12-29).
            Ok(seen.is_some() || (flies && self.lies(&p.spot, face, reach(&p.spot))?.is_some()))
        })?;
        let Some(seen) = seen else {
            // It flew at Link as he landed, and broke on him.
            ensure!(flies, "{} isn't out near {face:?}", p.spot.holder);
            return Ok(face);
        };
        self.shot(p, name, "foe", evidence);
        let cut = match by == Blow::Sword {
            true => self.cut(&sought, seen, evidence)?,
            false => None,
        };
        let fell = match cut {
            Some(fell) => fell,
            // A flying pot breaks on Link by itself.
            None if self.dev.quarry(&sought, WITHIN)?.is_none() => seen,
            None => self.slain(&quarry)?,
        };
        // A mini-boss's defeat plays before its drop can be taken.
        self.finish("A", None)?;
        Ok(fell)
    }

    /// Run the enemy's own death, and say where it died.
    fn slain(&mut self, quarry: &Quarry) -> Result<[f32; 3]> {
        let slain = self.dev.slay(self.romfs, quarry, WITHIN, DIES)?.0;
        let first = slain.first().context("nothing was beaten")?;
        ensure!(slain.iter().all(|s| s.fate.beaten()), "{first}");
        Ok(first.at)
    }

    /// Cut the enemy down with Link's sword, its Life brought to one hit,
    /// and say where it was last seen: `None` for one the sword didn't
    /// beat, which `evidence` notes.
    fn cut(
        &mut self,
        sought: &Sought,
        mut last: [f32; 3],
        evidence: &mut Evidence,
    ) -> Result<Option<[f32; 3]>> {
        let start = Instant::now();
        let mut swings = 0;
        while start.elapsed() < DIES {
            if self.dev.state()?.event {
                self.finish("A", None)?;
            }
            let Some(foe) = self.dev.quarry(sought, WITHIN)? else {
                evidence
                    .notes
                    .push(format!("it fell after {swings} swings"));
                return Ok(Some(last));
            };
            last = foe.pos;
            // Down already, and on its way out of the table.
            if self.dev.weaken(&foe)? == Some(0) {
                sleep(BEAT / 2);
                continue;
            }
            let link = self.dev.link()?;
            if foe.pos[1] - link[1] > OVERHEAD {
                break;
            }
            if dist(link, foe.pos) > wield::REACH {
                let beside = wield::beside(foe.pos, link);
                self.calmly(|dev| dev.warp(beside))?;
            }
            Drive::new(self.dev, &mut *self.input).face(foe.pos)?;
            self.input.press("Y")?;
            swings += 1;
            sleep(BEAT / 2);
        }
        evidence.notes.push(format!(
            "the sword didn't beat it in {swings} swings, so its Life went to 0"
        ));
        Ok(None)
    }
}

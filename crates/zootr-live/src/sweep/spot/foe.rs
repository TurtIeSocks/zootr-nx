//! Beating an enemy that holds a check, for its drop.

use std::iter::once;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::{dist, flat};

use super::{BEAT, Sweeper};
use crate::dev::{Quarry, Sought, poll};
use crate::nav::drive::Drive;
use crate::nav::here;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::{Blow, Planned, stand};
use crate::sweep::verdict::Evidence;
use crate::sweep::wield;
use zootr_derive::nav as graphs;
use zootr_derive::nav::graph::Graph;
use zootr_derive::nav::kinds::{self, Act};
use zootr_edits::spots::Spot;
use zootr_game::placed::Placement;
use zootr_game::warp::{self, Side};
use zootr_logic::holders::pickups;

/// How far from Link the enemy may be, in m.
const WITHIN: f32 = 60.0;
/// How long it gets to show: its room still streams in as Link lands.
const SHOWS: Duration = Duration::from_secs(10);
/// How long it gets to die. A ReDead lies 20 to 27 s before it's gone.
const DIES: Duration = Duration::from_secs(60);
/// How far off Link stands to be seen by a flying pot, in m, how long it gets
/// to come at him, and how far it has moved once it does.
const ROUSES: f32 = 3.0;
const WAKES: Duration = Duration::from_secs(3);
const STIRS: f32 = 0.3;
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

/// How far from its hiding place a hidden enemy is placed, in m.
const HIDES: f32 = 0.6;

/// The tree or box of `placed` that `foe` hides in, which it leaves only
/// when Link rolls into it, and how far off he starts. A Gold Skulltula in a
/// tree never woke for its Life at 0 (other machine, 2026-12-30). A camera's
/// `AreaBox` is a zone and no box.
fn hide<'p>(placed: &'p [Placement], foe: &Placement) -> Option<(&'p Placement, f32)> {
    placed.iter().find_map(|h| {
        let stand = match kinds::kind_of(&h.name)?.act? {
            Act::Shake { stand, .. } => stand,
            Act::Break { stand, by } if by == kinds::ROLL && h.name.starts_with("Obj_") => stand,
            _ => return None,
        };
        (flat(h.pose.at, foe.pose.at) < HIDES).then_some((h, stand))
    })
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
        let stand = stand::at(p.spot.hash).unwrap_or(graph.above(stand).unwrap_or(stand));
        self.calmly(|dev| dev.warp(stand))?;
        // Walking in can start a mini-boss's entrance.
        self.finish("A", None)?;
        if let Some((hide, stand)) = hide(&level.placed, holder) {
            let from = warp::landing_at(&hide.pose, Side::Front, stand);
            let from = graphs::landing(&graph, hide, from, Side::Front);
            self.calmly(|dev| dev.warp(from))?;
            let shot = self.frame(p, name, "flushed");
            let used = Drive::new(self.dev, &mut *self.input).touch(&graph, hide, shot)?;
            evidence.shots.extend(used.shot);
        }
        let quarry = Quarry::Placement(p.spot.hash);
        let sought = self.dev.sought(self.romfs, &quarry)?;
        let flies = pickups::FLYING_POTS.places(&p.spot.holder);
        let drop = |s: &Self| s.lies(&p.spot, face, reach(&p.spot));
        let mut seen = None;
        poll(SHOWS, BEAT / 4, || {
            seen = self.dev.quarry(&sought, WITHIN)?.map(|foe| foe.pos);
            // No longer than its drop takes to show: a Wallmaster carries
            // off a Link who stands waiting (other machine, 2026-12-29).
            Ok(seen.is_some() || (flies && drop(self)?.is_some()))
        })?;
        let Some(seen) = seen else {
            // It flew at Link as he landed, and broke on him.
            ensure!(flies, "{} isn't out near {face:?}", p.spot.holder);
            return Ok(face);
        };
        self.shot(p, name, "foe", evidence);
        if flies && self.rouse(p, &graph, &sought, seen)? {
            self.finish("A", None)?;
            return Ok(seen);
        }
        let cut = match by == Blow::Sword {
            // Too far off to wake for its Life at 0. Beaten, it stays in the
            // table.
            _ if stand::hooked(p.spot.hash) => {
                let fell = |s: &Self, _: &_| poll(SHOWS, BEAT / 4, || Ok(drop(s)?.is_some()));
                self.hook(seen, evidence, fell)?.then_some(seen)
            }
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

    /// Take Link round `p`'s flying pot at `at` until it comes at him, those
    /// spots first that see it, and say whether it did. It breaks on him, or
    /// on what it hits. It wakes once it sees him: one behind a pillar slept
    /// through sword and Life at 0 alike (Spirit Temple's lobby, other
    /// machine, 2026-12-30).
    fn rouse(&mut self, p: &Planned, graph: &Graph, sought: &Sought, at: [f32; 3]) -> Result<bool> {
        // One that holds an item given in steps is a copy a step, and those
        // asleep outlast the one that broke.
        let out = self.dev.quarries(sought, WITHIN)?.len();
        let broke = |s: &Self| {
            Ok(s.dev.state()?.event
                || s.lies(&p.spot, at, reach(&p.spot))?.is_some()
                || s.dev.quarries(sought, WITHIN)?.len() < out)
        };
        let mut round = wield::around(graph, at, ROUSES);
        round.sort_by_key(|&stand| !graph.sees(stand, at));
        for stand in once(None).chain(round.into_iter().map(Some)) {
            if let Some(stand) = stand {
                self.calmly(|dev| dev.warp(stand))?;
            }
            let woke = poll(WAKES, BEAT / 4, || {
                let foes = self.dev.quarries(sought, WITHIN)?;
                Ok(foes.iter().any(|foe| dist(foe.pos, at) > STIRS) || broke(self)?)
            })?;
            if woke {
                poll(SHOWS, BEAT / 4, || broke(self))?;
                return Ok(true);
            }
        }
        Ok(false)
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

#[cfg(test)]
mod tests {
    use zootr_derive::nav::fixture::placed;
    use zootr_game::known::actor;

    use super::*;

    #[test]
    fn a_skulltula_hides_in_the_tree_it_is_placed_in() {
        let [Some(tree), Some(foe)] =
            [actor::OBJ_TREE_A_01, actor::ENEMY_SKULLTULA_GOLD].map(|a| a.find())
        else {
            return;
        };
        let foe = placed(foe, Some(1), [0.0, 7.7, 0.0]);
        let near = placed(tree, Some(2), [0.0; 3]);
        let far = placed(tree, Some(3), [3.0, 0.0, 0.0]);
        let level = [foe.clone(), far, near];
        assert_eq!(hide(&level, &foe).map(|(h, _)| h.hash), Some(Some(2)));
        assert!(hide(&level[..2], &foe).is_none());
    }
}

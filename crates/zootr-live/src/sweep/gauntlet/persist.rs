//! The gauntlet's persist pass (#551): whether a check stays got once the
//! game reloads. Each `holders` cell is got, then the game quits and
//! Continues twice: first with no save since the get, as a game over
//! reloads, then after [`autosave::EVENT`] has saved it.

use std::collections::BTreeSet;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Result, bail};
use serde_json::json;

use super::grid::{self, Cell, ITEMS};
use super::report::{self, Outcome, row};
use super::{Gauntlet, Go, pins, plando};
use crate::autosave;
use crate::dev::{Dev, Place};
use crate::gamedata::GameData;
use crate::live;
use crate::play::Input;
use crate::settings::Settings;
use crate::sweep::judge::Judge;
use crate::sweep::night::{self, CALM, LOOK, Live, Night, Round, append};
use crate::sweep::plan::{Planned, Trigger};
use crate::sweep::verdict::Verdict;
use crate::tracker::{Flag, Tracker};

/// How a cell's check is reloaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// No save since the get: a game over's reload.
    Reload,
    /// After a save.
    Save,
}

impl Variant {
    fn name(self) -> &'static str {
        match self {
            Variant::Reload => "reload",
            Variant::Save => "save",
        }
    }
}

/// How a reload came out: `got`, the check's flag after it, and
/// `gave_again`, whether using the holder again gave its item. A check lost
/// on a reload with no save is its own outcome, not a fail, until #551
/// says what should happen.
pub fn judge(variant: Variant, got: bool, gave_again: bool) -> Outcome {
    match (variant, got, gave_again) {
        (_, _, true) => Outcome::Fail("gave again".into()),
        (_, true, false) => Outcome::Pass,
        (Variant::Reload, false, _) => Outcome::Lost("lost on reload".into()),
        (Variant::Save, false, _) => Outcome::Fail("lost after a save".into()),
    }
}

/// How long a save may take to reach the disk.
const SAVE_WAIT: Duration = Duration::from_secs(20);

/// How far persist's seed sits from the grid's and the loads'.
pub(super) const PERSIST_SEEDS: u64 = 2000;

/// When a save under `dir` last changed, `None` with none.
fn newest(dir: &Path) -> Result<Option<SystemTime>> {
    let mut most = None;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let time = match path.is_dir() {
            true => newest(&path)?,
            false => (path.file_name().is_some_and(|n| n == "progress.sav"))
                .then(|| path.metadata().and_then(|m| m.modified()))
                .transpose()?,
        };
        most = most.max(time);
    }
    Ok(most)
}

/// Whether `flag`, a check's own, reads set.
fn got(dev: &Dev, gd: &GameData, flag: Flag) -> Result<bool> {
    Ok(match flag {
        Flag::Bool(hash) => super::effects::got(&dev.game().get(gd, hash)?),
        Flag::Key(key) => {
            live::key_value(dev.game(), dev.global(), key)?.is_some_and(|(_, v)| v != 0)
        }
    })
}

impl<I: Input, J: Judge> Night<'_, I, J> {
    /// Save the game through [`autosave::EVENT`], pressing A through any
    /// event that holds it off, and wait for the save to land.
    fn save(&mut self, live: &Live) -> Result<()> {
        let Some(dir) = live.save.as_deref() else {
            bail!("the game's save folder isn't known");
        };
        let before = newest(dir)?;
        // A menu or shop screen can take the event without saving: back out
        // of it and ask once more.
        for _ in 0..2 {
            let start = Instant::now();
            while let Err(e) = live.dev.start(autosave::EVENT) {
                if start.elapsed() > CALM {
                    return Err(e);
                }
                self.input.press("A")?;
                sleep(LOOK);
            }
            let start = Instant::now();
            while start.elapsed() < SAVE_WAIT {
                if newest(dir)? > before {
                    return Ok(());
                }
                sleep(LOOK / 4);
            }
            for _ in 0..3 {
                self.input.press("B")?;
                sleep(LOOK);
            }
        }
        bail!(
            "{} didn't save within {SAVE_WAIT:?}, twice",
            autosave::EVENT
        )
    }

    /// The persist pass on `seed`: each of `cells` got, reloaded with no
    /// save, got again if lost, then saved and reloaded and used again.
    pub(super) fn persist_round(
        &mut self,
        g: &Gauntlet,
        seed: u64,
        cells: &[Cell],
        (settings, places): (&Settings, &BTreeSet<Place>),
    ) -> Result<Go> {
        let rows = self.results();
        eprintln!("persist: seed {seed}, {} cells", cells.len());
        if self.turn_lost(g)? {
            return Ok(Go::Stop);
        }
        self.stop();
        let extras = plando(&pins(cells));
        let planned = night::pool(self.romfs, self.target, seed, (settings, &extras), places)?;
        let spots: Vec<_> = planned.iter().map(|p| p.spot.clone()).collect();
        let tracker = Tracker::new(self.gd, &spots)?;
        let shots = self.dir.join(format!("persist-{seed}"));
        std::fs::create_dir_all(&shots)?;
        let at = Round {
            round: 0,
            seed,
            mix: "gauntlet",
            places,
            shots: &shots,
            rows: &rows,
        };
        let known = self.known();
        let mut live = self.start()?;
        self.save(&live)?;
        for c in cells {
            if self.turn_lost(g)? {
                return Ok(Go::Stop);
            }
            let name = c.name();
            let unplanned =
                |why: String| json!({"gauntlet": row::UNPLANNED, "cell": name, "why": why});
            let Some(spot) = planned.iter().find(|p| p.spot.hash == c.holder) else {
                let why = format!("the seed plans no spot at holder {}", c.holder);
                append(&rows, &unplanned(why))?;
                continue;
            };
            let Some(flag) = tracker.flag(c.holder) else {
                let why = format!("no flag says holder {} was checked", c.holder);
                append(&rows, &unplanned(why))?;
                continue;
            };
            let cell = Persisted {
                first: night::at_known(spot, &known),
                trap: ITEMS[c.item_kind].name == grid::ICE_TRAP,
                name,
                flag,
            };
            let clean = match self.persist_cell(&mut live, &at, &cell) {
                Ok(clean) => clean,
                Err(e) => {
                    cell.record(&at, None, &Outcome::Harness(format!("{e:#}")))?;
                    false
                }
            };
            if !clean {
                live = self.start()?;
                self.save(&live)?;
            }
        }
        Ok(Go::On)
    }

    /// Persist `cell` on `live`'s game: its get, the reload with no save,
    /// then the saved reload and its holder used again, unless its trigger
    /// plays the event itself. Whether the game is still fit for the next
    /// cell.
    fn persist_cell(&mut self, live: &mut Live, at: &Round, cell: &Persisted) -> Result<bool> {
        let verdict = self.used(live, at, cell, "get")?;
        match cell.outcome(&verdict) {
            Outcome::Pass => {}
            // Nothing was got, so nothing reloads.
            o @ (Outcome::NoTrigger(_) | Outcome::Refused(_)) => {
                cell.record(at, None, &o)?;
                return Ok(true);
            }
            o => {
                cell.record(at, None, &Outcome::Harness(format!("the get: {}", o.why())))?;
                return Ok(!verdict.broke() && !night::stuck(&verdict));
            }
        }
        *live = self.resume(live)?;
        let kept = got(&live.dev, self.gd, cell.flag)?;
        let reload = Variant::Reload;
        cell.record(at, Some(reload), &judge(reload, kept, false))?;
        if !kept {
            let again = self.used(live, at, cell, "get again")?;
            let outcome = cell.outcome(&again);
            if outcome != Outcome::Pass {
                bail!("the get again: {}", outcome.why());
            }
        }
        self.save(live)?;
        *live = self.resume(live)?;
        let kept = got(&live.dev, self.gd, cell.flag)?;
        let gave = match cell.first.trigger {
            // Playing the event skips the holder's own check (a Great
            // Fairy's appeared flag), so it gives whatever the save holds.
            Trigger::Play { .. } => false,
            _ => match self.used(live, at, cell, "use again")? {
                Verdict::Nothing => false,
                Verdict::Pass | Verdict::WrongItem(_) | Verdict::Substituted(_) => true,
                other => bail!("the use again: {}", cell.outcome(&other).why()),
            },
        };
        cell.record(at, Some(Variant::Save), &judge(Variant::Save, kept, gave))?;
        Ok(true)
    }

    /// Sweep `cell`'s holder once, the row tagged `why`.
    fn used(&mut self, live: &Live, at: &Round, cell: &Persisted, why: &str) -> Result<Verdict> {
        let tag = json!({"gauntlet": row::PERSIST_USE, "cell": cell.name, "use": why});
        let name = format!("{} ({why})", cell.name);
        self.spot(&live.dev, at, &cell.first, &name, &tag)
    }
}

/// A `holders` cell the persist pass reloads.
struct Persisted {
    name: String,
    /// Its spot, from the side earlier nights reached it.
    first: Planned,
    /// Its check's own flag.
    flag: Flag,
    /// It holds an ice trap.
    trap: bool,
}

impl Persisted {
    fn outcome(&self, v: &Verdict) -> Outcome {
        report::outcome(&serde_json::to_value(v).unwrap_or_default(), self.trap)
    }

    /// Its row for `variant`, or for the cell when none was reached.
    fn record(&self, at: &Round, variant: Option<Variant>, outcome: &Outcome) -> Result<()> {
        let name = match variant {
            Some(v) => format!("{} ({})", self.name, v.name()),
            None => self.name.clone(),
        };
        append(
            at.rows,
            &json!({"gauntlet": row::PERSIST, "name": name, "outcome": outcome}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reload_keeps_passes_and_a_loss_is_its_own_outcome_or_a_fail() {
        assert_eq!(judge(Variant::Reload, true, false), Outcome::Pass);
        assert_eq!(judge(Variant::Save, true, false), Outcome::Pass);
        assert_eq!(
            judge(Variant::Reload, false, false),
            Outcome::Lost("lost on reload".into())
        );
        assert_eq!(
            judge(Variant::Save, false, false),
            Outcome::Fail("lost after a save".into())
        );
        for (variant, got) in [(Variant::Save, true), (Variant::Save, false)] {
            assert_eq!(
                judge(variant, got, true),
                Outcome::Fail("gave again".into())
            );
        }
    }

    #[test]
    fn the_newest_save_is_the_latest_progress_file() {
        let dir = scratch::dir("zootr-test-persist-newest");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(newest(&dir).unwrap(), None);
        std::fs::create_dir_all(dir.join("slot_00")).unwrap();
        std::fs::write(dir.join("slot_00/caption.sav"), b"x").unwrap();
        assert_eq!(newest(&dir).unwrap(), None, "only progress saves count");
        std::fs::write(dir.join("slot_00/progress.sav"), b"x").unwrap();
        assert!(newest(&dir).unwrap().is_some());
    }
}

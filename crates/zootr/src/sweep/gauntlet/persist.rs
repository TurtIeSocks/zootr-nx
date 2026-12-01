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
        let start = Instant::now();
        while let Err(e) = live.dev.play(autosave::EVENT) {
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
        bail!("{} didn't save within {SAVE_WAIT:?}", autosave::EVENT)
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
                append(
                    &rows,
                    &unplanned(format!("the seed plans no spot at holder {}", c.holder)),
                )?;
                continue;
            };
            let Some(flag) = tracker.flag(c.holder) else {
                append(
                    &rows,
                    &unplanned(format!("no flag says holder {} was checked", c.holder)),
                )?;
                continue;
            };
            let first = night::at_known(spot, &known);
            let used = |night: &mut Self, live: &Live, why: &str| {
                let tag = json!({"gauntlet": row::PERSIST_USE, "cell": name, "use": why});
                night.spot(&live.dev, &at, &first, &format!("{name} ({why})"), &tag)
            };
            let passed = |v: &Verdict| {
                let trap = ITEMS[c.item_kind].name == grid::ICE_TRAP;
                report::outcome(&serde_json::to_value(v).unwrap_or_default(), trap)
            };
            let record = |variant: Variant, outcome: &Outcome| {
                let name = format!("{name} ({})", variant.name());
                append(
                    &rows,
                    &json!({"gauntlet": row::PERSIST, "name": name, "outcome": outcome}),
                )
            };
            let verdict = used(self, &live, "get")?;
            let outcome = passed(&verdict);
            if outcome != Outcome::Pass {
                // Nothing to reload: both variants take the get's outcome.
                for v in [Variant::Reload, Variant::Save] {
                    record(v, &outcome)?;
                }
                if verdict.broke() || night::stuck(&verdict) {
                    live = self.start()?;
                    self.save(&live)?;
                }
                continue;
            }
            live = self.resume(&live)?;
            let kept = got(&live.dev, self.gd, flag)?;
            record(Variant::Reload, &judge(Variant::Reload, kept, false))?;
            if !kept {
                let again = used(self, &live, "get again")?;
                let outcome = passed(&again);
                if outcome != Outcome::Pass {
                    record(
                        Variant::Save,
                        &Outcome::Harness(format!("the get again: {outcome:?}")),
                    )?;
                    live = self.start()?;
                    self.save(&live)?;
                    continue;
                }
            }
            self.save(&live)?;
            live = self.resume(&live)?;
            let kept = got(&live.dev, self.gd, flag)?;
            let again = used(self, &live, "use again")?;
            let gave = passed(&again) == Outcome::Pass;
            record(Variant::Save, &judge(Variant::Save, kept, gave))?;
            if again.broke() || night::stuck(&again) {
                live = self.start()?;
                self.save(&live)?;
            }
        }
        Ok(Go::On)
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

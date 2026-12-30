//! `zootr gauntlet night`: the full grid over as many nights as it takes.
//! The cells that failed last go first, then the holder kinds never tried,
//! then the cells tried longest ago. What was tried is kept in one file
//! beside the runs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use super::cast::Cast;
use super::effects::Checks;
use super::grid::{self, Cell, HOLDERS};
use super::report::Outcome;
use super::{Gauntlet, refusals, settings, split};
use crate::dev;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::night::{BACK_OFF, Ended, Night, each_round};
use crate::sweep::plan::Planned;
use zootr_ids::settings::Settings;

/// How long ago a cell was tried on another night: a run started again the
/// same night leaves out what the night has tried.
const TONIGHT: SignedDuration = SignedDuration::from_hours(12);

/// When a night ends, and what the nights before it tried.
#[derive(Debug)]
pub struct Nightly {
    pub until: Timestamp,
    /// The nights' [`History`], one file for all of them.
    pub history: PathBuf,
}

/// A cell's last try.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Tried {
    at: Timestamp,
    seed: u64,
    /// The holder that stood for its kind.
    holder: u64,
    outcome: Outcome,
}

/// Each cell's last try, by its name.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
struct History(BTreeMap<String, Tried>);

impl History {
    /// The history in `file`, an empty one when there's no file yet.
    fn load(file: &Path) -> Result<Self> {
        match std::fs::read(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            text => serde_json::from_slice(&text?)
                .with_context(|| format!("{} isn't a history", file.display())),
        }
    }

    /// Keep it in `file`, whole or not at all.
    fn save(&self, file: &Path) -> Result<()> {
        let new = file.with_extension("new");
        std::fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        Ok(std::fs::rename(new, file)?)
    }

    fn of(&self, c: &Cell) -> Option<&Tried> {
        self.0.get(&c.name())
    }

    /// Whether `c`'s last try failed, by the game or by the harness.
    fn failed(&self, c: &Cell) -> bool {
        self.of(c).is_some_and(|t| t.outcome.failed())
    }

    /// The holder kinds something was triggered at.
    fn kinds(&self, cells: &[Cell]) -> BTreeSet<usize> {
        let triggered =
            |c: &&Cell| (self.of(c)).is_some_and(|t| !matches!(t.outcome, Outcome::NoTrigger(_)));
        (cells.iter().filter(triggered))
            .map(|c| c.holder_kind)
            .collect()
    }

    /// The `cells` the night at `now` hasn't tried yet, in its order.
    fn due(&self, cells: &[Cell], now: Timestamp) -> Vec<Cell> {
        let kinds = self.kinds(cells);
        let mut due: Vec<Cell> = (cells.iter().copied())
            .filter(|c| {
                self.of(c)
                    .is_none_or(|t| now.duration_since(t.at) > TONIGHT)
            })
            .collect();
        due.sort_by_key(|c| {
            let rank = match (self.failed(c), kinds.contains(&c.holder_kind)) {
                (true, _) => 0,
                (_, false) => 1,
                _ => 2,
            };
            (rank, self.of(c).map(|t| t.at), grid::turn(c))
        });
        due
    }
}

/// The next round of `due`: its first cell of each holder kind, as one
/// check stands for a kind in a seed and holds one item.
fn next(due: &[Cell]) -> Vec<Cell> {
    let mut kinds = BTreeSet::new();
    (due.iter().copied())
        .filter(|c| kinds.insert(c.holder_kind))
        .collect()
}

/// What every round of a night takes.
struct Base<'a> {
    g: &'a Gauntlet,
    nightly: &'a Nightly,
    seed: u64,
    cells: Vec<Cell>,
    settings: Settings,
    places: BTreeSet<dev::Place>,
    /// Every check a seed with these settings has.
    planned: Vec<Planned>,
    effects: Vec<Checks>,
}

impl Base<'_> {
    fn is_over(&self) -> bool {
        Timestamp::now() >= self.nightly.until
    }
}

impl<I: Input, J: Judge> Night<'_, I, J> {
    /// Run `g`'s cells until `nightly` ends or each was tried, and write the
    /// report. Steps aside for whoever waits for the game, then goes on.
    /// Returns the exit code [`super::report::render`] gives.
    pub fn nightly(&mut self, g: &Gauntlet, nightly: &Nightly) -> Result<i32> {
        self.opened()?;
        let mut history = History::load(&nightly.history)?;
        let (settings, places) = (settings()?, dev::places(self.romfs)?);
        let seed = g.first_seed();
        let base = Base {
            g,
            nightly,
            seed,
            cells: grid::filtered(g.run.cells(), &g.holders, &g.items)?,
            planned: Cast::choices(self.romfs, &settings, &places, seed)?,
            effects: Checks::all(self.gd, self.romfs)?,
            settings,
            places,
        };
        if let Some(y) = &self.yielding {
            y.start();
        }
        let ran = each_round(0, None, BACK_OFF, |r| {
            let ended = self.night_round(&base, r, &mut history);
            if let Err(e) = &ended {
                self.errored(r, e)?;
            }
            ended
        });
        self.stop();
        if let Some(y) = &self.yielding {
            y.done();
        }
        if let Err(e) = ran {
            eprintln!("{e:#}");
        }
        self.reported(g, seed)
    }

    /// Round `r`: the first cells due, each recorded in `history` as it's
    /// tried. One that fails goes once more in a new game.
    fn night_round(&mut self, base: &Base, r: usize, history: &mut History) -> Result<Ended> {
        let due = history.due(&base.cells, Timestamp::now());
        if base.is_over() || due.is_empty() {
            return Ok(Ended::Over);
        }
        let seed = base.seed.wrapping_add(r as u64);
        let cells = next(&due);
        // The check a row names tells a kind that broke from a bad spot.
        let named: Vec<String> = (cells.iter().filter(|c| history.failed(c)))
            .map(|c| HOLDERS[c.holder_kind].name.to_owned())
            .collect();
        let cells = Cast::picked(&base.planned, seed, &named).deal(cells);
        let mut tried = |c: &Cell, outcome: Outcome| {
            let (at, holder) = (Timestamp::now(), c.holder);
            let tried = Tried {
                at,
                seed,
                holder,
                outcome,
            };
            history.0.insert(c.name(), tried);
            history.save(&base.nightly.history)
        };
        let refused = refusals(self.romfs, &base.settings, &cells)?;
        let (placed, refused) = split(&cells, &refused);
        let laid = self.lay(
            base.g,
            (r, seed),
            (&placed, &refused),
            &base.settings,
            &base.places,
        )?;
        let Some(laid) = laid else {
            return Ok(Ended::Over);
        };
        for (c, why) in refused {
            tried(c, Outcome::Refused(why.clone()))?;
        }
        let mut live = self.start()?;
        for c in &placed {
            if self.turn_lost(base.g)? || base.is_over() {
                return Ok(Ended::Over);
            }
            if self.stepped_aside() {
                return Ok(Ended::Swept);
            }
            let with = (&laid, &base.effects[..], &base.places);
            let mut outcome = self.cell(base.g, &mut live, with, c, false)?;
            if outcome.failed() {
                live = self.start()?;
                outcome = outcome.again(self.cell(base.g, &mut live, with, c, true)?);
            }
            tried(c, outcome)?;
        }
        Ok(Ended::Swept)
    }

    /// Give the game to whoever waits for it, and wait for it again.
    /// Whether anyone did: another seed may be installed since.
    fn stepped_aside(&mut self) -> bool {
        if !self.yielding.as_ref().is_some_and(|y| y.asked()) {
            return false;
        }
        eprintln!("stepping aside");
        self.stop();
        if let Some(y) = &self.yielding {
            y.done();
            y.start();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::grid::{ITEMS, Run};
    use super::*;

    fn at(hours: i64) -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1000 + hours)
    }

    fn history(tries: &[(Cell, i64, Outcome)]) -> History {
        let tried = |(c, hours, outcome): &(Cell, i64, Outcome)| {
            let tried = Tried {
                at: at(*hours),
                seed: 1,
                holder: c.holder,
                outcome: outcome.clone(),
            };
            (c.name(), tried)
        };
        History(tries.iter().map(tried).collect())
    }

    #[test]
    fn a_night_takes_failures_then_new_kinds_then_the_oldest() {
        let full = Run::Full.cells();
        // Three holder kinds, two item kinds each.
        let cell = |h: usize, i: usize| full[h * ITEMS.len() + i];
        let cells: Vec<Cell> = (0..3).flat_map(|h| [cell(h, 0), cell(h, 1)]).collect();
        let fail = Outcome::Fail("fake".into());
        let h = history(&[
            (cell(0, 0), -48, Outcome::Pass),
            (cell(0, 1), -72, Outcome::Pass),
            (cell(1, 0), -24, fail),
            (cell(2, 0), -24, Outcome::NoTrigger("fake".into())),
        ]);
        let due = h.due(&cells, at(0));
        assert_eq!(due[0], cell(1, 0), "the failure");
        assert!(due[1..3].iter().all(|c| c.holder_kind == 2), "never tried");
        assert_eq!(due[3..], [cell(1, 1), cell(0, 1), cell(0, 0)]);
        let round = next(&due);
        assert_eq!(round.len(), 3, "a cell a holder kind");
        assert_eq!(round[0], cell(1, 0));
    }

    #[test]
    fn a_cell_goes_once_a_night_even_when_it_failed() {
        let cells = Run::Holders.cells();
        let h = history(&[
            (cells[0], -1, Outcome::Fail("fake".into())),
            (cells[1], -2, Outcome::Pass),
        ]);
        assert_eq!(h.due(&cells, at(0)).len(), cells.len() - 2);
        assert_eq!(h.due(&cells, at(24))[0], cells[0]);
    }

    #[test]
    fn a_history_reads_back_and_a_missing_one_is_empty() {
        let dir = scratch::dir("gauntlet-history");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("history.json");
        assert_eq!(History::load(&file).unwrap(), History::default());
        let h = history(&[(Run::Holders.cells()[0], 0, Outcome::Harness("fake".into()))]);
        h.save(&file).unwrap();
        assert_eq!(History::load(&file).unwrap(), h);
        std::fs::write(&file, "{").unwrap();
        assert!(History::load(&file).is_err());
    }
}

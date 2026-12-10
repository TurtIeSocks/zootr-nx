//! A run's save changed or moved while a swap target's folder holds it:
//! a reroll's wipe, a move to another target. Each settles every loan
//! naming the run first, so no folder keeps a save from before.

use std::path::Path;

use anyhow::{Result, bail};

use super::super::loans::{Loan, Loans};
use super::super::{Runs, find, now};
use super::{NO_RUN, swapped};
use crate::config::{Config, Target};
use crate::history::History;
use crate::kept;

impl Runs {
    /// Runs `change` on run `id`'s own save with nothing of it left only
    /// in a swap target's folder: every folder on loan to the run, its
    /// target's or one it has moved from, is copied back first, and made
    /// the changed save after, so no game plays the save from before. The
    /// caller refuses while the game runs.
    pub(in crate::playthroughs) fn rewrite_save(
        &mut self,
        config: &Config,
        id: &str,
        change: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        let mut lent = Vec::new();
        for (target, folder) in self.lent(config, id)? {
            let mut loans = self.loans(config, target)?;
            let Some(loan) = (loans.get(&target.name).cloned()).filter(|l| l.run == id) else {
                continue;
            };
            if loan.filled {
                self.give_back(&target.name, folder, &mut loans, true)?;
            } else {
                self.set_aside(target, folder)?;
            }
            // Unfilled before the change: cut off from here on, the folder
            // is set aside and filled again, never copied back.
            loans.set(&target.name, Loan::new(id, folder, 0, false));
            loans.save()?;
            lent.push((target, folder));
        }
        change(self)?;
        for (target, folder) in lent {
            let mut loans = self.loans(config, target)?;
            self.fill(id, folder, &kept::restore)?;
            loans.set(&target.name, Loan::new(id, folder, now(), true));
            loans.save()?;
        }
        Ok(())
    }

    /// Readies run `id` to move off its target: refused while a game
    /// holding its save runs, and every folder on loan to it copied back,
    /// so its own save is its newest wherever it plays next, then lent to
    /// no run ([`NO_RUN`]). A loan dropped instead would let the folder be
    /// adopted by another run ([`Runs::adopted`]).
    pub(in crate::playthroughs) fn leave(
        &mut self,
        config: &Config,
        id: &str,
        running: impl Fn(&Target) -> bool,
    ) -> Result<()> {
        let run = self.get(id)?.clone();
        if let Some(target) = self.on_loan(config, &run, running)? {
            bail!("{} is playing on {target}: close the game first", run.name);
        }
        for (target, folder) in self.lent(config, id)? {
            let mut loans = self.loans(config, target)?;
            if (loans.get(&target.name)).is_some_and(|l| l.run == id && l.filled) {
                self.give_back(&target.name, folder, &mut loans, true)?;
            }
            loans.set(&target.name, Loan::new(NO_RUN, folder, now(), true));
            loans.save()?;
        }
        Ok(())
    }

    /// Readies swap target `target`'s folder for a save no run owns, as the
    /// dev harness restores one: the run it holds given its save back, then
    /// the folder lent to no run, so no run takes that save as its own.
    pub fn vacate(&mut self, config: &Config, target: &Target, history: &History) -> Result<()> {
        let Some(folder) = swapped(target) else {
            return Ok(());
        };
        let mut loans = self.claimed(config, target, history)?;
        if (loans.get(&target.name)).is_some_and(|l| l.filled && self.get(&l.run).is_ok()) {
            self.give_back(&target.name, folder, &mut loans, true)?;
        }
        loans.set(&target.name, Loan::new(NO_RUN, folder, now(), true));
        loans.save()
    }

    /// The swap targets whose loan names run `id`, with their folders.
    fn lent<'c>(&self, config: &'c Config, id: &str) -> Result<Vec<(&'c Target, &'c Path)>> {
        let loans = Loans::read(&self.dir)?;
        let targets = (loans.naming(id)).filter_map(|name| find(config, name).ok());
        Ok(targets.filter_map(|t| Some((t, swapped(t)?))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{lend, loan, new, read, save, setup, slot};
    use crate::history::History;

    #[test]
    fn a_reroll_on_loan_wipes_the_newest_save_and_the_folder_with_it() {
        let dir = scratch::dir("zootr-swap-reroll");
        let (config, mut runs, folder) = setup(&dir);
        let mut history = History::load_from(dir.join("history")).unwrap();
        let (a, b) = (
            new(&mut runs, &config, "FakeTarget"),
            new(&mut runs, &config, "FakeTarget"),
        );
        lend(&mut runs, &config, &a).unwrap();
        runs.launched(&a).unwrap();
        slot(&folder, "a played");
        let report = crate::history::tests::report(2);
        let seed = (history.add(
            Default::default(),
            Default::default(),
            Default::default(),
            report,
        ))
        .id;
        runs.rerolled(&config, &a, seed, &mut history).unwrap();
        let newest = &runs.snapshots(&a).unwrap()[0];
        let wiped = runs.snapshot_dir(&a, &newest.name).unwrap();
        assert_eq!(read(&wiped).as_deref(), Some("a played"), "the newest");
        assert_eq!(read(&folder), None, "the game's folder is wiped too");
        let options = std::fs::read_to_string(folder.join("option.sav")).unwrap();
        assert_eq!(options, "options", "and keeps the options");
        let held = loan(&runs, "FakeTarget").unwrap();
        assert!(held.run == a && held.filled, "a still holds it");
        slot(&folder, "a on its new seed");
        lend(&mut runs, &config, &b).unwrap();
        let kept = read(&save(&runs, &a));
        assert_eq!(kept.as_deref(), Some("a on its new seed"));
    }

    #[test]
    fn a_vacated_folder_gives_its_run_back_its_save_and_no_run_takes_the_next() {
        let dir = scratch::dir("zootr-swap-vacate");
        let (config, mut runs, folder) = setup(&dir);
        let (a, b) = (
            new(&mut runs, &config, "FakeTarget"),
            new(&mut runs, &config, "FakeTarget"),
        );
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        runs.vacate(&config, &config.targets[0], &History::default())
            .unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        slot(&folder, "the harness's");
        lend(&mut runs, &config, &b).unwrap();
        lend(&mut runs, &config, &a).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("a played"));
        assert_eq!(read(&save(&runs, &b)), None, "b's fresh save");
    }
}

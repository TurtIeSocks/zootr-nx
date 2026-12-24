//! A loan whose folder its target no longer plays from: the target's
//! save folder changed, or the target went or stopped swapping. Its save
//! goes back to its run from the folder the loan names.

use std::path::Path;

use anyhow::{Result, anyhow};

use super::super::Runs;
use super::super::loans::{Loan, Loans};
use super::{busy, swapped};
use crate::config::{Config, Target};

impl Runs {
    /// Ends `target`'s loan, its save given back to its run from the
    /// folder the loan names first: a filled loan, of a run there is, of a
    /// folder still there. Kept when that fails.
    pub(super) fn stranded(&mut self, target: &str, loans: &mut Loans) -> Result<()> {
        let Some(loan) = loans.get(target).cloned() else {
            return Ok(());
        };
        if let Some(was) = self.owed(&loan)
            && !gone(was)
        {
            self.give_back(target, was, loans, true)?;
        }
        loans.remove(target);
        loans.save()
    }

    /// Gives run `id`'s save back from every folder its target no longer
    /// plays from, so its newest is where [`Runs::save_now`] looks, before
    /// it changes or moves. The caller refuses while the game runs.
    pub(in crate::playthroughs) fn unstrand(&mut self, config: &Config, id: &str) -> Result<()> {
        let mut loans = Loans::read(&self.dir)?;
        let lent: Vec<String> = loans.naming(id).map(str::to_owned).collect();
        for name in lent {
            match config.named(&name) {
                Ok(target) => loans = self.loans(config, target)?,
                Err(_) => self.stranded(&name, &mut loans)?,
            }
        }
        Ok(())
    }

    /// The folder `loan` names, when it holds the save of a run there is.
    fn owed<'l>(&self, loan: &'l Loan) -> Option<&'l Path> {
        let folder = loan.folder.as_deref()?;
        (loan.filled && self.get(&loan.run).is_ok()).then_some(folder)
    }

    /// The app-start check on the loans of targets gone or no longer
    /// swapping ([`Runs::stranded`]). Each is tried, and the first failure
    /// is given. A folder that isn't there may be on a drive that isn't
    /// either, so its loan stays, until its run is played without it. So
    /// does one whose target's game runs: it's still writing the folder.
    pub(super) fn strays(
        &mut self,
        config: &Config,
        running: &impl Fn(&Target) -> bool,
    ) -> Result<()> {
        let mut loans = Loans::read(&self.dir)?;
        let left: Vec<String> = (loans.all())
            .filter(|(name, _)| match config.named(name) {
                Ok(target) => swapped(target).is_none() && busy(config, target, running).is_none(),
                Err(_) => true,
            })
            .map(|(name, _)| name.to_owned())
            .collect();
        let mut failed = None;
        for name in left {
            let loan = loans.get(&name).expect("one of the loans");
            if self.newer(&loan.run) {
                failed.get_or_insert(anyhow!("a newer build lent {name}'s save folder"));
                continue;
            }
            if let Some(was) = self.owed(loan).filter(|was| gone(was)) {
                log::warn!("{name}'s save folder isn't there: {}", was.display());
                continue;
            }
            if let Err(e) = self.stranded(&name, &mut loans) {
                failed.get_or_insert(e.context(format!("giving back {name}'s save")));
            }
        }
        failed.map_or(Ok(()), Err)
    }
}

/// Whether `folder` isn't there. One that can't be asked about is, so
/// reading it says why.
fn gone(folder: &Path) -> bool {
    matches!(folder.try_exists(), Ok(false))
}

#[cfg(test)]
mod tests {
    use super::super::super::Runs;
    use super::super::super::loans::{Loan, Loans};
    use super::super::tests::{idle, lend, loan, new, read, save, setup, slot, unowned};
    use crate::config::Config;
    use crate::config::tests::target;
    use crate::history::History;

    #[test]
    fn a_target_whose_folder_changed_gives_the_old_folders_save_back() {
        let dir = scratch::dir("zootr-swap-folder-changed");
        let (mut config, mut runs, folder) = setup(&dir);
        let (a, b) = (
            new(&mut runs, &config, "FakeTarget"),
            new(&mut runs, &config, "FakeTarget"),
        );
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        let moved = dir.join("game-moved");
        slot(&moved, "a stranger's");
        config.targets[0].save_dir = Some(moved.clone());
        assert_eq!(runs.save_now(&config, &a).unwrap(), save(&runs, &a));
        lend(&mut runs, &config, &b).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert!(unowned(&runs).contains(&Some("a stranger's".into())));
        assert_eq!(read(&moved), None, "b's fresh save");
        assert_eq!(runs.save_now(&config, &a).unwrap(), save(&runs, &a));
    }

    #[test]
    fn a_gone_targets_save_goes_back_to_its_run_at_the_start() {
        let dir = scratch::dir("zootr-swap-target-gone");
        let (mut config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        config.targets.clear();
        let history = History::default();
        Runs::reconcile(&mut runs, &config, &history, idle).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
    }

    #[test]
    fn a_target_moved_onto_a_lent_folder_takes_its_loan_not_a_second() {
        let dir = scratch::dir("zootr-swap-folder-shared-late");
        let (mut config, mut runs, folder) = setup(&dir);
        let twin = dir.join("twin");
        config.targets.push(target("FakeTwin", twin.to_str()));
        let a = new(&mut runs, &config, "FakeTarget");
        let b = new(&mut runs, &config, "FakeTwin");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        lend(&mut runs, &config, &b).unwrap();
        slot(&twin, "b played");
        config.targets[1].save_dir = Some(folder.clone());
        lend(&mut runs, &config, &b).unwrap();
        assert_eq!(read(&save(&runs, &b)).as_deref(), Some("b played"));
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert!(
            unowned(&runs).iter().all(|u| u.is_none()),
            "nothing set aside"
        );
        assert_eq!(read(&folder).as_deref(), Some("b played"));
        assert_eq!(loan(&runs, "FakeTarget"), None, "one loan");
        slot(&folder, "b more");
        lend(&mut runs, &config, &a).unwrap();
        assert_eq!(read(&save(&runs, &b)).as_deref(), Some("b more"));
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(read(&folder).as_deref(), Some("a played"));
    }

    /// Left on loan, the old folder's save would go over what the run plays
    /// next, at the app's next start.
    #[test]
    fn a_target_that_takes_a_save_path_now_gives_the_folders_save_back_first() {
        let dir = scratch::dir("zootr-swap-takes-save-now");
        let (mut config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        config.targets[0].env = vec!["SAVES={save}".into()];
        let own = lend(&mut runs, &config, &a).unwrap().unwrap();
        assert_eq!(read(&own).as_deref(), Some("a played"));
        assert_eq!(loan(&runs, "FakeTarget"), None);
        slot(&own, "a more");
        (runs.reconcile(&config, &History::default(), idle)).unwrap();
        assert_eq!(read(&own).as_deref(), Some("a more"));
    }

    /// A drive not plugged in: the save is still there the next time.
    #[test]
    fn a_folder_out_of_reach_stays_on_loan() {
        let dir = scratch::dir("zootr-swap-out-of-reach");
        let (mut config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        config.targets.clear();
        let away = dir.join("away");
        std::fs::rename(&folder, &away).unwrap();
        let history = History::default();
        runs.reconcile(&config, &history, idle).unwrap();
        assert!(loan(&runs, "FakeTarget").is_some());
        // One that is no run's save has nothing to wait for.
        let mut loans = Loans::read(&runs.dir).unwrap();
        let unfilled = Loan::new(&a, &folder, 0, false);
        loans.set("FakeUnfilled", unfilled);
        loans.save().unwrap();
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(loan(&runs, "FakeUnfilled"), None);
        std::fs::rename(&away, &folder).unwrap();
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(loan(&runs, "FakeTarget"), None);
    }

    #[test]
    fn a_folder_lent_to_a_newer_builds_run_is_left_to_it() {
        let dir = scratch::dir("zootr-swap-newer-run");
        let (mut config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        let b = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        runs.runs.retain(|r| r.id != a);
        runs.foreign
            .push(serde_json::json!({ "id": a, "new": true }));
        assert!(lend(&mut runs, &config, &b).is_err());
        assert_eq!(read(&folder).as_deref(), Some("a played"));
        config.targets.clear();
        assert!((runs.reconcile(&config, &History::default(), idle)).is_err());
        assert_eq!(loan(&runs, "FakeTarget").unwrap().run, a);
    }

    /// The game's folder, played since, held run `a`'s newest save when its
    /// target stopped swapping.
    fn stopped(dir: &std::path::Path) -> (Config, Runs, String) {
        let (mut config, mut runs, folder) = setup(dir);
        let a = new(&mut runs, &config, "FakeTarget");
        slot(&save(&runs, &a), "a before");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        config.targets[0].env = vec!["SAVES={save}".into()];
        (config, runs, a)
    }

    #[test]
    fn a_game_that_quits_after_its_target_stopped_swapping_gives_its_save_back() {
        let dir = scratch::dir("zootr-swap-stray-quit");
        let (config, mut runs, a) = stopped(&dir);
        runs.returned(&config, &a, |_| true).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a before"));
        runs.returned(&config, &a, idle).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(loan(&runs, "FakeTarget"), None);
    }

    /// Else the start's check would copy the old folder over the save the
    /// run played on its new target.
    #[test]
    fn a_run_that_moves_takes_its_save_from_a_target_that_stopped_swapping() {
        let dir = scratch::dir("zootr-swap-stray-move");
        let (config, mut runs, a) = stopped(&dir);
        runs.leave(&config, &a, idle).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(loan(&runs, "FakeTarget"), None);
    }

    #[test]
    fn a_restore_keeps_the_save_a_target_that_stopped_swapping_held() {
        let dir = scratch::dir("zootr-swap-stray-restore");
        let (config, mut runs, a) = stopped(&dir);
        let before = runs.snapshots(&a).unwrap()[0].name.clone();
        runs.restore(&config, &a, &before, idle).unwrap();
        let newest = &runs.snapshots(&a).unwrap()[0];
        let kept = runs.snapshot_dir(&a, &newest.name).unwrap();
        assert_eq!(read(&kept).as_deref(), Some("a played"), "the newest");
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a before"));
        runs.reconcile(&config, &History::default(), idle).unwrap();
        let after = read(&save(&runs, &a));
        assert_eq!(after.as_deref(), Some("a before"), "the restored one");
    }

    /// The game is still writing the folder it was started on.
    #[test]
    fn a_target_that_stopped_swapping_keeps_its_loan_while_its_game_runs() {
        let dir = scratch::dir("zootr-swap-stray-running");
        let (mut config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        slot(&save(&runs, &a), "a before");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a mid-save");
        config.targets[0].env = vec!["SAVES={save}".into()];
        let history = History::default();
        runs.reconcile(&config, &history, |_| true).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a before"));
        assert!(loan(&runs, "FakeTarget").is_some());
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a mid-save"));
        assert_eq!(loan(&runs, "FakeTarget"), None);
    }
}

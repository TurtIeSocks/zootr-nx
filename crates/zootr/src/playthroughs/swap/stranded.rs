//! A loan whose folder its target no longer plays from: the target's
//! save folder changed, or the target went or stopped swapping. Its save
//! goes back to its run from the folder the loan names.

use anyhow::Result;

use super::super::loans::Loans;
use super::super::{Runs, find};
use super::swapped;
use crate::config::Config;

impl Runs {
    /// Ends `target`'s loan, its save given back to its run from the
    /// folder the loan names first: a filled loan, of a run there is, of a
    /// folder still there.
    pub(super) fn stranded(&mut self, target: &str, loans: &mut Loans) -> Result<()> {
        let Some(loan) = loans.get(target).cloned() else {
            return Ok(());
        };
        if let Some(was) = loan.folder.as_deref()
            && loan.filled
            && self.get(&loan.run).is_ok()
            && was.is_dir()
        {
            self.give_back(target, was, loans, true)?;
        }
        loans.remove(target);
        loans.save()
    }

    /// The app-start check on the loans of targets gone or no longer
    /// swapping ([`Runs::stranded`]). Each is tried, and the first failure
    /// is given.
    pub(super) fn strays(&mut self, config: &Config) -> Result<()> {
        let mut loans = Loans::read(&self.dir)?;
        let gone: Vec<String> = (loans.all())
            .filter(|(name, _)| find(config, name).ok().and_then(swapped).is_none())
            .map(|(name, _)| name.to_owned())
            .collect();
        let mut failed = None;
        for name in gone {
            if let Err(e) = self.stranded(&name, &mut loans) {
                failed.get_or_insert(e.context(format!("giving back {name}'s save")));
            }
        }
        failed.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::Runs;
    use super::super::tests::{idle, lend, loan, new, read, save, setup, slot, unowned};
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
}

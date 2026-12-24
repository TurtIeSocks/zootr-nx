//! A swap target's folder no loan names: the run whose save it holds
//! takes it, when the folder shows it.

use std::path::Path;

use super::super::loans::Loan;
use super::super::migrate::holds;
use super::super::{Playthrough, Runs, State, now};
use crate::config::Target;
use crate::history::History;
use zootr_game::savefile;
use zootr_seed::generate::STAMP;

impl Runs {
    /// The loan of swap target `target`'s folder when none names it: the run
    /// whose save that folder is, as the migration made the installed
    /// seed's; else a started run on it whose seed its mod holds, copied
    /// back at once since its own copy may be older, when the folder was
    /// saved on that seed ([`saved_since_install`]). Else none, so the next
    /// swap sets the folder aside.
    pub(super) fn adopted_loan(&self, target: &Target, history: &History) -> Option<Loan> {
        let folder = target.save_dir.as_deref()?;
        if let Some(run) = self.runs.iter().find(|r| self.save_dir(r) == folder) {
            return Some(Loan::new(&run.id, folder, now(), true));
        }
        let held = |r: &&Playthrough| {
            r.target == target.name
                && r.state() == State::Started
                && (r.seed_id())
                    .and_then(|seed| history.get(seed).ok())
                    .is_some_and(|entry| holds(target, entry))
        };
        let run = self.runs.iter().filter(held).max_by_key(|r| r.played)?;
        if !saved_since_install(target, folder) {
            log::info!(
                "{}'s save folder wasn't saved on {}'s seed: not taken as its save",
                target.name,
                run.name
            );
            return None;
        }
        Some(Loan::new(&run.id, folder, 0, true))
    }
}

/// Whether `folder`'s newest slot was written since `target`'s mod took
/// its seed, when its stamp was written. A save holds no seed of its own,
/// so an older one is another seed's or the vanilla game's. False with no
/// slot or no stamp.
fn saved_since_install(target: &Target, folder: &Path) -> bool {
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let Some(installed) = modified(&target.mod_dir.join(STAMP)) else {
        return false;
    };
    let newest = savefile::newest(folder).ok().flatten();
    newest
        .and_then(|p| modified(&p))
        .is_some_and(|at| at >= installed)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    use super::super::tests::{idle, lend, loan, new, read, save, setup, slot, unowned};
    use crate::config::Config;
    use crate::history::History;
    use crate::playthroughs::Runs;
    use zootr_seed::generate::STAMP;

    /// A mod in `<dir>/mod` holding seed 42, installed now, and a run on
    /// the target started on it.
    fn installed(dir: &Path, config: &mut Config, runs: &mut Runs) -> (History, String) {
        let mod_dir = dir.join("mod");
        std::fs::create_dir_all(&mod_dir).unwrap();
        std::fs::write(mod_dir.join(zootr_seed::generate::SPOILER), "seed 42\n").unwrap();
        std::fs::write(mod_dir.join(STAMP), "fake build\n/fake/romfs\nseed 42").unwrap();
        config.targets[0].mod_dir = mod_dir;
        let mut history = History::default();
        let report = zootr_seed::generate::fixture::report(42);
        let seed = (history.add(
            Default::default(),
            Default::default(),
            Default::default(),
            report,
        ))
        .id;
        let r = new(runs, config, "FakeTarget");
        let run = runs.get_mut(&r).unwrap();
        (run.seed, run.started) = (Some(seed.to_string()), Some(1));
        (history, r)
    }

    /// Dates `folder`'s slot a day back.
    fn older(folder: &Path) {
        let file = std::fs::File::options()
            .write(true)
            .open(folder.join("slot_00/progress.sav"))
            .unwrap();
        let day = Duration::from_secs(24 * 60 * 60);
        file.set_modified(SystemTime::now() - day).unwrap();
    }

    #[test]
    fn a_started_run_whose_seed_the_mod_holds_is_the_folders_loan() {
        let dir = scratch::dir("zootr-swap-adopt");
        let (mut config, mut runs, folder) = setup(&dir);
        let (history, r) = installed(&dir, &mut config, &mut runs);
        let ready = new(&mut runs, &config, "FakeTarget");
        runs.get_mut(&ready).unwrap().seed = runs.get(&r).unwrap().seed.clone();
        runs.get_mut(&r).unwrap().started = None;
        slot(&folder, "r played");
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(loan(&runs, "FakeTarget"), None, "not started");
        runs.get_mut(&r).unwrap().started = Some(1);
        slot(&save(&runs, &r), "r before");
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(loan(&runs, "FakeTarget").unwrap().run, r);
        assert_eq!(read(&save(&runs, &r)).as_deref(), Some("r played"));
        let snapshot = &runs.snapshots(&r).unwrap()[0];
        assert_eq!(snapshot.why, "return");
        let aside = runs.snapshot_dir(&r, &snapshot.name).unwrap();
        assert_eq!(read(&aside).as_deref(), Some("r before"), "snapshotted");
    }

    #[test]
    fn a_folder_saved_before_the_seed_went_in_is_set_aside_not_adopted() {
        let dir = scratch::dir("zootr-swap-adopt-older");
        let (mut config, mut runs, folder) = setup(&dir);
        let (history, r) = installed(&dir, &mut config, &mut runs);
        slot(&save(&runs, &r), "r played");
        slot(&folder, "vanilla");
        older(&folder);
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(loan(&runs, "FakeTarget"), None);
        assert_eq!(read(&save(&runs, &r)).as_deref(), Some("r played"));
        lend(&mut runs, &config, &r).unwrap();
        assert_eq!(unowned(&runs), [Some("vanilla".into())]);
        assert_eq!(read(&folder).as_deref(), Some("r played"));
    }

    #[test]
    fn a_folder_with_no_slot_or_a_mod_with_no_stamp_is_not_adopted() {
        let dir = scratch::dir("zootr-swap-adopt-unsure");
        let (mut config, mut runs, folder) = setup(&dir);
        let (history, r) = installed(&dir, &mut config, &mut runs);
        slot(&save(&runs, &r), "r played");
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(loan(&runs, "FakeTarget"), None, "only the options");
        assert_eq!(read(&save(&runs, &r)).as_deref(), Some("r played"));
        std::fs::remove_file(config.targets[0].mod_dir.join(STAMP)).unwrap();
        slot(&folder, "unknown");
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(loan(&runs, "FakeTarget"), None, "no install time");
        assert_eq!(read(&save(&runs, &r)).as_deref(), Some("r played"));
    }
}

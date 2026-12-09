//! The swap: a target that can't be told where its save is plays from its
//! own folder, so a run's save is mirrored in before its launch and copied
//! back after.
//!
//! Every step that overwrites a save first copies it to its run, or
//! aside to `.unowned` when no run holds it, and a copy back is made
//! beside the run's copy and swapped in whole ([`kept::replace`]). A
//! loan names its run unfilled while a save goes in, so a folder cut off
//! part-way is set aside and filled again, never copied back.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::loans::{Loan, Loans};
use super::migrate::holds;
use super::{Playthrough, Runs, State, find, now};
use crate::config::{Config, Target};
use crate::history::History;
use crate::kept;

/// Where a folder's save no run holds goes, in the runs' folder.
const UNOWNED: &str = ".unowned";

/// The run a loan names once its run moved to another target: none, as
/// for a deleted run. The next swap sets the folder aside and the app's
/// start leaves it, so it is never copied over the run's newer save.
const NO_RUN: &str = "";

/// Makes one save folder another's ([`kept::restore`]).
type Mirror<'a> = &'a dyn Fn(&Path, &Path) -> Result<()>;

impl Runs {
    /// Readies run `id`'s save for a launch on its target: on a target that
    /// takes a save path ([`Target::takes_save`]) the folder for `{save}`,
    /// the shader cache linked beside it; on another, none, once the run's
    /// save is in the target's own folder. Refused while a game using that
    /// folder runs, and on a target with nowhere for the save.
    pub fn lend(
        &mut self,
        config: &Config,
        history: &History,
        id: &str,
        running: impl Fn(&Target) -> bool,
    ) -> Result<Option<PathBuf>> {
        self.lend_with(config, history, id, running, &kept::restore)
    }

    fn lend_with(
        &mut self,
        config: &Config,
        history: &History,
        id: &str,
        running: impl Fn(&Target) -> bool,
        mirror: Mirror,
    ) -> Result<Option<PathBuf>> {
        let run = self.get(id)?.clone();
        let target = find(config, &run.target)?;
        if let Some(busy) = busy(config, target, &running) {
            bail!("Close the game first: {} is running", busy.name);
        }
        if target.takes_save() {
            let save = self.save_dir(&run);
            kept::heal(&save)?;
            std::fs::create_dir_all(&save).with_context(|| format!("making {}", save.display()))?;
            kept::share_cache(target, &save)?;
            return Ok(Some(save));
        }
        let Some(folder) = target.save_dir.clone() else {
            bail!(
                "{} has no save folder, and no env line names {{save}}: give it one, so a run's save can go in",
                target.name
            );
        };
        self.swap_in(config, target, &folder, history, id, mirror)?;
        Ok(None)
    }

    /// Run `id` launched: started the first time, played now, one launch
    /// more.
    pub fn launched(&mut self, id: &str) -> Result<&Playthrough> {
        let at = now();
        let run = self.get_mut(id)?;
        run.started.get_or_insert(at);
        run.played = Some(at);
        run.launches += 1;
        Ok(run)
    }

    /// Run `id`'s game quit: played now, and its save copied back from its
    /// target's folder when the folder holds it.
    pub fn returned(
        &mut self,
        config: &Config,
        id: &str,
        running: impl Fn(&Target) -> bool,
    ) -> Result<()> {
        self.get_mut(id)?.played = Some(now());
        let target = find(config, &self.get(id)?.target)?;
        let Some(folder) = swapped(target) else {
            return Ok(());
        };
        if busy(config, target, &running).is_some() {
            return Ok(());
        }
        let mut loans = self.loans(config, target)?;
        match loans.get(&target.name) {
            Some(loan) if loan.run == id && loan.filled => {
                self.give_back(target, folder, &mut loans, false).map(drop)
            }
            _ => Ok(()),
        }
    }

    /// The app-start check, for every swap target whose game isn't
    /// running: a folder no loan names takes the run it holds
    /// ([`Runs::adopted`]), one written since its last copy back is copied
    /// back, and one cut off part-way is set aside and filled again. Each
    /// target is tried, and the first failure is given.
    pub fn reconcile(
        &mut self,
        config: &Config,
        history: &History,
        running: impl Fn(&Target) -> bool,
    ) -> Result<()> {
        let mut seen = Vec::new();
        let mut failed = None;
        for target in &config.targets {
            let Some(folder) = swapped(target) else {
                continue;
            };
            if seen.contains(&folder) || busy(config, target, &running).is_some() {
                continue;
            }
            seen.push(folder);
            if let Err(e) = self.settle(config, target, folder, history, &kept::restore) {
                let e = e.context(format!("checking {}'s save folder", target.name));
                log::warn!("{e:#}");
                failed.get_or_insert(e);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// Runs `change` on run `id`'s own save with nothing of it left only
    /// in a swap target's folder: every folder on loan to the run, its
    /// target's or one it has moved from, is copied back first, and made
    /// the changed save after, so no game plays the save from before. The
    /// caller refuses while the game runs.
    pub(super) fn rewrite_save(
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
                self.give_back(target, folder, &mut loans, true)?;
            } else {
                self.set_aside(target, folder)?;
            }
            // Unfilled before the change: cut off from here on, the folder
            // is set aside and filled again, never copied back.
            loans.set(&target.name, Loan::new(id, 0, false));
            loans.save()?;
            lent.push((target, folder));
        }
        change(self)?;
        for (target, folder) in lent {
            let mut loans = self.loans(config, target)?;
            self.fill(id, folder, &kept::restore)?;
            loans.set(&target.name, Loan::new(id, now(), true));
            loans.save()?;
        }
        Ok(())
    }

    /// Readies run `id` to move off its target: refused while a game
    /// holding its save runs, and every folder on loan to it copied back,
    /// so its own save is its newest wherever it plays next, then lent to
    /// no run ([`NO_RUN`]). A loan dropped instead would let the folder be
    /// adopted by another run ([`Runs::adopted`]).
    pub(super) fn leave(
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
                self.give_back(target, folder, &mut loans, true)?;
            }
            loans.set(&target.name, Loan::new(NO_RUN, now(), true));
            loans.save()?;
        }
        Ok(())
    }

    /// The swap targets whose loan names run `id`, with their folders.
    fn lent<'c>(&self, config: &'c Config, id: &str) -> Result<Vec<(&'c Target, &'c Path)>> {
        let loans = Loans::read(&self.dir)?;
        let targets = (loans.naming(id)).filter_map(|name| find(config, name).ok());
        Ok(targets.filter_map(|t| Some((t, swapped(t)?))).collect())
    }

    /// Where run `id`'s save is now: its target's folder while a loan
    /// there names it, filled, else its own.
    pub fn save_now(&self, config: &Config, id: &str) -> Result<PathBuf> {
        let run = self.get(id)?;
        let lent = find(config, &run.target).ok().and_then(|target| {
            let folder = swapped(target)?;
            let loans = Loans::read(&self.dir).ok()?;
            let sharing = (config.targets.iter()).filter(|t| t.save_dir == target.save_dir);
            let mut held = sharing.filter_map(|t| loans.get(&t.name));
            held.any(|l| l.run == run.id && l.filled)
                .then(|| folder.to_owned())
        });
        Ok(lent.unwrap_or_else(|| self.save_dir(run)))
    }

    /// The target whose running game holds run `run`'s save: one whose
    /// folder a loan names it in.
    pub(super) fn on_loan(
        &self,
        config: &Config,
        run: &Playthrough,
        running: impl Fn(&Target) -> bool,
    ) -> Result<Option<String>> {
        let loans = Loans::read(&self.dir)?;
        let lent = (loans.naming(&run.id)).filter_map(|name| find(config, name).ok());
        for target in lent {
            if let Some(busy) = busy(config, target, &running) {
                return Ok(Some(busy.name.clone()));
            }
        }
        Ok(None)
    }

    /// Puts run `id`'s save in `target`'s folder: what the folder held goes
    /// back to its run first, or aside, and a failure part-way puts it
    /// back ([`put_back`]).
    fn swap_in(
        &mut self,
        config: &Config,
        target: &Target,
        folder: &Path,
        history: &History,
        id: &str,
        mirror: Mirror,
    ) -> Result<()> {
        let mut loans = self.loans(config, target)?;
        if loans.get(&target.name).is_none()
            && let Some(loan) = self.adopted(target, history)
        {
            loans.set(&target.name, loan);
            loans.save()?;
        }
        let held = loans.get(&target.name).cloned();
        if held.as_ref().is_some_and(|l| l.run == id && l.filled) {
            return Ok(());
        }
        self.own(id, &mut loans)?;
        let back = match &held {
            Some(loan) if loan.filled && self.get(&loan.run).is_ok() => {
                Some(self.give_back(target, folder, &mut loans, true)?)
            }
            _ => self.set_aside(target, folder)?,
        };
        let before = loans.get(&target.name).cloned();
        loans.set(&target.name, Loan::new(id, 0, false));
        loans.save()?;
        let filled = self.fill(id, folder, mirror);
        match filled {
            Ok(()) => {
                loans.set(&target.name, Loan::new(id, now(), true));
                loans.save()
            }
            Err(e) => Err(put_back(
                target, folder, back, before, &mut loans, mirror, e,
            )),
        }
    }

    /// Mirrors run `id`'s own save into `folder`.
    fn fill(&self, id: &str, folder: &Path, mirror: Mirror) -> Result<()> {
        let run = self.get(id)?;
        let save = self.save_dir(run);
        kept::heal(&save)?;
        std::fs::create_dir_all(&save).with_context(|| format!("making {}", save.display()))?;
        mirror(&save, folder)
            .with_context(|| format!("copying {}'s save into {}", run.name, folder.display()))
    }

    /// The app-start check on one swap target ([`Runs::reconcile`]).
    fn settle(
        &mut self,
        config: &Config,
        target: &Target,
        folder: &Path,
        history: &History,
        mirror: Mirror,
    ) -> Result<()> {
        let mut loans = self.loans(config, target)?;
        if loans.get(&target.name).is_none()
            && let Some(loan) = self.adopted(target, history)
        {
            loans.set(&target.name, loan);
            loans.save()?;
        }
        let Some(loan) = loans.get(&target.name).cloned() else {
            return Ok(());
        };
        if self.get(&loan.run).is_err() {
            // A run deleted since: the next swap sets its save aside.
            return Ok(());
        }
        if loan.filled {
            return self.give_back(target, folder, &mut loans, false).map(drop);
        }
        self.set_aside(target, folder)?;
        self.fill(&loan.run, folder, mirror)?;
        loans.set(
            &target.name,
            Loan {
                copied: now(),
                filled: true,
                ..loan
            },
        );
        loans.save()
    }

    /// The loans, `target` holding the one of a target sharing its folder.
    /// Refused when a newer build wrote its loan.
    fn loans(&self, config: &Config, target: &Target) -> Result<Loans> {
        let mut loans = Loans::read(&self.dir)?;
        if loans.foreign(&target.name) {
            bail!(
                "a newer build lent {}'s save folder: launch it from that build",
                target.name
            );
        }
        let sharing = (config.targets.iter())
            .filter(|t| t.name != target.name && t.save_dir.is_some())
            .filter(|t| t.save_dir == target.save_dir)
            .map(|t| t.name.as_str());
        if loans.take_over(&target.name, sharing) {
            loans.save()?;
        }
        Ok(loans)
    }

    /// The loan of swap target `target`'s folder when none names it: the run
    /// whose save that folder is, as the migration made the installed
    /// seed's; else a started run on it whose seed its mod holds, copied
    /// back at once since its own copy may be older.
    fn adopted(&self, target: &Target, history: &History) -> Option<Loan> {
        let folder = target.save_dir.as_deref()?;
        if let Some(run) = self.runs.iter().find(|r| self.save_dir(r) == folder) {
            return Some(Loan::new(&run.id, now(), true));
        }
        let held = |r: &&Playthrough| {
            r.target == target.name
                && r.state() == State::Started
                && (r.seed_id())
                    .and_then(|seed| history.get(seed).ok())
                    .is_some_and(|entry| holds(target, entry))
        };
        let run = self.runs.iter().filter(held).max_by_key(|r| r.played)?;
        Some(Loan::new(&run.id, 0, true))
    }

    /// Copies `folder` back to the run `target`'s loan names, when it was
    /// written since the last copy. A run whose save is the folder itself
    /// gets a folder of its own this way once another's goes in
    /// (`leaving`), and until then has nothing to copy. Gives the run's
    /// copy.
    fn give_back(
        &mut self,
        target: &Target,
        folder: &Path,
        loans: &mut Loans,
        leaving: bool,
    ) -> Result<PathBuf> {
        let loan = (loans.get(&target.name).cloned())
            .with_context(|| format!("{} holds no run's save", target.name))?;
        let run = self.get(&loan.run)?.clone();
        let own = run.save.is_relative();
        if !own && !leaving && self.save_dir(&run) == folder {
            return Ok(folder.to_owned());
        }
        let to = match own {
            true => self.save_dir(&run),
            false => self.folder(&run)?.join(SAVE),
        };
        if own && written(folder).is_none_or(|at| at < loan.copied) {
            return Ok(to);
        }
        let at = now();
        kept::replace(folder, &to).with_context(|| {
            format!("copying {}'s save back from {}", run.name, folder.display())
        })?;
        if !own {
            self.get_mut(&run.id)?.save = own_save(&run.id);
            self.save()?;
        }
        loans.set(&target.name, Loan { copied: at, ..loan });
        loans.save()?;
        Ok(to)
    }

    /// Gives run `id` a save folder of its own when its save is elsewhere
    /// (a target's folder, as migrated), copying that save in.
    fn own(&mut self, id: &str, loans: &mut Loans) -> Result<()> {
        let run = self.get(id)?.clone();
        if run.save.is_relative() {
            return Ok(());
        }
        let (from, to) = (self.save_dir(&run), self.folder(&run)?.join(SAVE));
        let at = now();
        kept::replace(&from, &to)
            .with_context(|| format!("copying {}'s save from {}", run.name, from.display()))?;
        self.get_mut(id)?.save = own_save(id);
        self.save()?;
        loans.copied(id, at);
        loans.save()
    }

    /// Copies `folder`'s save, which no run holds, to `.unowned`. Gives
    /// where, or none when the folder holds no save.
    fn set_aside(&self, target: &Target, folder: &Path) -> Result<Option<PathBuf>> {
        if !holds_save(folder) {
            return Ok(None);
        }
        let name: String = (target.name.chars())
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let (dir, at) = (self.dir.join(UNOWNED), now());
        let to = (0..)
            .map(|n| match n {
                0 => dir.join(format!("{name}-{at}")),
                n => dir.join(format!("{name}-{at}-{n}")),
            })
            .find(|p| !p.exists())
            .expect("some name is free");
        std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
        kept::replace(folder, &to)
            .with_context(|| format!("setting {}'s save aside", folder.display()))?;
        log::info!(
            "{}'s save folder held no run's save: kept in {}",
            target.name,
            to.display()
        );
        Ok(Some(to))
    }
}

/// A run's own save folder, in its folder.
const SAVE: &str = "save";

fn own_save(id: &str) -> PathBuf {
    Path::new(id).join(SAVE)
}

/// The folder a swap target plays from. None for a target that takes a
/// save path, or has no folder.
fn swapped(target: &Target) -> Option<&Path> {
    (!target.takes_save())
        .then_some(target.save_dir.as_deref())
        .flatten()
}

/// The running game, `target`'s or one sharing its save folder.
pub(super) fn busy<'a>(
    config: &'a Config,
    target: &'a Target,
    running: &impl Fn(&Target) -> bool,
) -> Option<&'a Target> {
    let sharing = (config.targets.iter())
        .filter(|t| t.name != target.name && t.save_dir.is_some() && t.save_dir == target.save_dir);
    std::iter::once(target).chain(sharing).find(|t| running(t))
}

/// After a failed fill: the folder made what it held again from `back`,
/// the loan `before` restored, and `failed` given. When there's nothing to
/// put back, or that fails too, the loan stays unfilled, so the folder is
/// set aside and filled again before anything copies it back.
fn put_back(
    target: &Target,
    folder: &Path,
    back: Option<PathBuf>,
    before: Option<Loan>,
    loans: &mut Loans,
    mirror: Mirror,
    failed: anyhow::Error,
) -> anyhow::Error {
    let Some(back) = back else {
        return failed;
    };
    let restored = mirror(&back, folder).and_then(|()| {
        match before {
            Some(loan) => loans.set(&target.name, loan),
            None => loans.remove(&target.name),
        }
        loans.save()
    });
    match restored {
        Ok(()) => failed,
        Err(e) => failed.context(format!(
            "putting {}'s save back failed too ({e:#}): it's filled again at the next launch",
            target.name
        )),
    }
}

/// Whether `folder` holds a save: a slot or a `.sav` file.
fn holds_save(folder: &Path) -> bool {
    let Ok(dir) = std::fs::read_dir(folder) else {
        return false;
    };
    dir.flatten().any(|e| {
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        kept::is_save(&e.file_name().to_string_lossy(), is_dir)
    })
}

/// When save folder `folder` last changed, in Unix seconds: the folder,
/// its `.sav` files and its slots with all they hold. A time that can't be
/// read counts as now and later. None when it isn't there.
fn written(folder: &Path) -> Option<u64> {
    let secs = |meta: &std::fs::Metadata| {
        (meta.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(u64::MAX, |d| d.as_secs())
    };
    let mut newest = secs(&std::fs::metadata(folder).ok()?);
    let mut left: Vec<PathBuf> = (std::fs::read_dir(folder).ok()?.flatten())
        .filter(|e| {
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            kept::is_save(&e.file_name().to_string_lossy(), is_dir)
        })
        .map(|e| e.path())
        .collect();
    while let Some(path) = left.pop() {
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        newest = newest.max(secs(&meta));
        if meta.is_dir()
            && let Ok(dir) = std::fs::read_dir(&path)
        {
            left.extend(dir.flatten().map(|e| e.path()));
        }
    }
    Some(newest)
}

#[cfg(test)]
pub(super) mod tests {
    use std::path::{Path, PathBuf};

    use anyhow::bail;

    use super::super::loans::{Loan, Loans};
    use super::super::seed::WIPED;
    use super::super::{Kind, Runs, State};
    use crate::config::tests::target;
    use crate::config::{Config, Target};
    use crate::history::History;
    use crate::kept;

    /// A swap target `FakeTarget` whose folder is `<dir>/game`, holding
    /// the options, and no runs yet, kept in `<dir>/playthroughs`.
    fn setup(dir: &Path) -> (Config, Runs, PathBuf) {
        let folder = dir.join("game");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("option.sav"), "options").unwrap();
        let config = Config {
            targets: vec![target("FakeTarget", folder.to_str())],
            ..Default::default()
        };
        (config, Runs::empty(&dir.join("playthroughs")), folder)
    }

    fn new(runs: &mut Runs, config: &Config, on: &str) -> String {
        (runs.create(config, on, "", "", Kind::Standard))
            .unwrap()
            .id
            .clone()
    }

    pub(in crate::playthroughs) fn slot(at: &Path, text: &str) {
        std::fs::create_dir_all(at.join("slot_00")).unwrap();
        std::fs::write(at.join("slot_00/progress.sav"), text).unwrap();
    }

    pub(in crate::playthroughs) fn read(at: &Path) -> Option<String> {
        std::fs::read_to_string(at.join("slot_00/progress.sav")).ok()
    }

    fn idle(_: &Target) -> bool {
        false
    }

    fn lend(runs: &mut Runs, config: &Config, id: &str) -> anyhow::Result<Option<PathBuf>> {
        runs.lend(config, &History::default(), id, idle)
    }

    fn save(runs: &Runs, id: &str) -> PathBuf {
        runs.save_dir(runs.get(id).unwrap())
    }

    fn loan(runs: &Runs, on: &str) -> Option<Loan> {
        Loans::read(&runs.dir).unwrap().get(on).cloned()
    }

    /// The saves set aside in `.unowned`, by their slot's text.
    fn unowned(runs: &Runs) -> Vec<Option<String>> {
        let Ok(dir) = std::fs::read_dir(runs.dir.join(super::UNOWNED)) else {
            return vec![];
        };
        let mut all: Vec<_> = (dir.flatten())
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| read(&e.path()))
            .collect();
        all.sort();
        all
    }

    #[test]
    fn a_runs_save_is_the_targets_folder_while_on_loan() {
        let dir = scratch::dir("zootr-swap-save-now");
        let (config, mut runs, folder) = setup(&dir);
        let (a, b) = (
            new(&mut runs, &config, "FakeTarget"),
            new(&mut runs, &config, "FakeTarget"),
        );
        assert_eq!(runs.save_now(&config, &a).unwrap(), save(&runs, &a));
        lend(&mut runs, &config, &a).unwrap();
        assert_eq!(runs.save_now(&config, &a).unwrap(), folder);
        assert_eq!(runs.save_now(&config, &b).unwrap(), save(&runs, &b));
        lend(&mut runs, &config, &b).unwrap();
        assert_eq!(runs.save_now(&config, &a).unwrap(), save(&runs, &a));
        assert_eq!(runs.save_now(&config, &b).unwrap(), folder);
        assert!(runs.save_now(&config, "0").is_err());
    }

    #[test]
    fn two_runs_take_turns_in_one_folder() {
        let dir = scratch::dir("zootr-swap-turns");
        let (config, mut runs, folder) = setup(&dir);
        let (a, b) = (
            new(&mut runs, &config, "FakeTarget"),
            new(&mut runs, &config, "FakeTarget"),
        );
        assert_eq!(lend(&mut runs, &config, &a).unwrap(), None);
        assert_eq!(unowned(&runs), [None], "the folder's options went aside");
        let first = runs.launched(&a).unwrap().clone();
        assert_eq!(
            (first.state(), first.started),
            (State::Started, first.played)
        );
        slot(&folder, "a played");
        lend(&mut runs, &config, &b).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(read(&folder), None, "b's new file");
        let options = std::fs::read_to_string(folder.join("option.sav")).unwrap();
        assert_eq!(options, "options", "b carried them");
        let held = loan(&runs, "FakeTarget").unwrap();
        assert!(held.run == b && held.filled);
        slot(&folder, "b played");
        lend(&mut runs, &config, &b).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("b played"), "b holds it");
        runs.returned(&config, &b, idle).unwrap();
        assert_eq!(read(&save(&runs, &b)).as_deref(), Some("b played"));
        assert!(runs.get(&b).unwrap().played.is_some());
        lend(&mut runs, &config, &a).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("a played"));
        assert_eq!(read(&save(&runs, &b)).as_deref(), Some("b played"));
        assert_eq!(first.launches, 1);
        let again = runs.launched(&a).unwrap();
        assert_eq!(again.started, first.started, "started once");
        assert_eq!(again.launches, 2, "each launch counts");
    }

    #[test]
    fn the_first_swap_sets_a_save_no_run_holds_aside() {
        let dir = scratch::dir("zootr-swap-unowned");
        let (config, mut runs, folder) = setup(&dir);
        slot(&folder, "vanilla");
        let a = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        assert_eq!(unowned(&runs), [Some("vanilla".into())]);
        assert_eq!(read(&folder), None);
    }

    #[test]
    fn the_migrated_run_holds_the_folder_until_another_run_swaps_in() {
        let dir = scratch::dir("zootr-swap-migrated");
        let (config, mut runs, folder) = setup(&dir);
        slot(&folder, "m played");
        let m = new(&mut runs, &config, "FakeTarget");
        let run = runs.get_mut(&m).unwrap();
        (run.save, run.started) = (folder.clone(), Some(1));
        let a = new(&mut runs, &config, "FakeTarget");
        runs.reconcile(&config, &History::default(), idle).unwrap();
        assert_eq!(loan(&runs, "FakeTarget").unwrap().run, m);
        assert_eq!(read(&folder).as_deref(), Some("m played"));
        assert_eq!(runs.get(&m).unwrap().save, folder, "nothing copied");
        runs.returned(&config, &m, idle).unwrap();
        assert_eq!(runs.get(&m).unwrap().save, folder, "nothing copied");
        assert!(unowned(&runs).is_empty());
        lend(&mut runs, &config, &a).unwrap();
        assert!(
            runs.get(&m).unwrap().save.is_relative(),
            "its own folder now"
        );
        assert_eq!(read(&save(&runs, &m)).as_deref(), Some("m played"));
        let saved = Runs::load_from(&runs.dir).unwrap();
        assert_eq!(saved.get(&m).unwrap().save, runs.get(&m).unwrap().save);
        assert_eq!(read(&folder), None);
        assert!(unowned(&runs).is_empty(), "nothing set aside");
        lend(&mut runs, &config, &m).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("m played"));
    }

    #[test]
    fn a_started_run_whose_seed_the_mod_holds_is_the_folders_loan() {
        let dir = scratch::dir("zootr-swap-adopt");
        let (mut config, mut runs, folder) = setup(&dir);
        let mod_dir = dir.join("mod");
        std::fs::create_dir_all(&mod_dir).unwrap();
        std::fs::write(mod_dir.join(crate::generate::SPOILER), "seed 42\n").unwrap();
        config.targets[0].mod_dir = mod_dir;
        let mut history = History::default();
        let report = crate::history::tests::report(42);
        let seed = (history.add(
            Default::default(),
            Default::default(),
            Default::default(),
            report,
        ))
        .id;
        let ready = new(&mut runs, &config, "FakeTarget");
        runs.get_mut(&ready).unwrap().seed = Some(seed.to_string());
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(loan(&runs, "FakeTarget"), None, "not started");
        let r = new(&mut runs, &config, "FakeTarget");
        let run = runs.get_mut(&r).unwrap();
        (run.seed, run.started) = (Some(seed.to_string()), Some(1));
        slot(&save(&runs, &r), "r before");
        slot(&folder, "r played");
        runs.reconcile(&config, &history, idle).unwrap();
        assert_eq!(loan(&runs, "FakeTarget").unwrap().run, r);
        assert_eq!(read(&save(&runs, &r)).as_deref(), Some("r played"));
        let aside = save(&runs, &r).with_file_name(".save.old");
        assert_eq!(read(&aside).as_deref(), Some("r before"), "kept aside");
    }

    #[test]
    #[cfg(unix)]
    fn a_failed_copy_back_leaves_both_saves_and_the_loan() {
        let dir = scratch::dir("zootr-swap-copy-fails");
        let (config, mut runs, folder) = setup(&dir);
        let (a, b) = (
            new(&mut runs, &config, "FakeTarget"),
            new(&mut runs, &config, "FakeTarget"),
        );
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        lend(&mut runs, &config, &b).unwrap();
        slot(&folder, "b first");
        runs.returned(&config, &b, idle).unwrap();
        slot(&folder, "b second");
        let broken = folder.join("broken.sav");
        std::os::unix::fs::symlink(dir.join("gone"), &broken).unwrap();
        let err = format!("{:#}", lend(&mut runs, &config, &a).unwrap_err());
        assert!(err.contains("broken.sav"), "{err}");
        assert_eq!(read(&save(&runs, &b)).as_deref(), Some("b first"));
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(read(&folder).as_deref(), Some("b second"));
        let held = loan(&runs, "FakeTarget").unwrap();
        assert!(held.run == b && held.filled);
        std::fs::remove_file(&broken).unwrap();
        lend(&mut runs, &config, &a).unwrap();
        assert_eq!(read(&save(&runs, &b)).as_deref(), Some("b second"));
        assert_eq!(read(&folder).as_deref(), Some("a played"));
    }

    /// Lends run `id` with a mirror that fails part-way: always, or only
    /// for the save of `only`.
    fn lend_failing(runs: &mut Runs, config: &Config, id: &str, only: Option<&Path>) -> String {
        let mirror = |from: &Path, to: &Path| {
            if only.is_some_and(|only| only != from) {
                return kept::restore(from, to);
            }
            slot(to, "half");
            bail!("FakeFailure")
        };
        let lent = runs.lend_with(config, &History::default(), id, idle, &mirror);
        format!("{:#}", lent.unwrap_err())
    }

    #[test]
    fn a_failed_mirror_puts_the_folder_back_and_keeps_the_loan() {
        let dir = scratch::dir("zootr-swap-mirror-fails");
        let (config, mut runs, folder) = setup(&dir);
        let (a, b) = (
            new(&mut runs, &config, "FakeTarget"),
            new(&mut runs, &config, "FakeTarget"),
        );
        slot(&save(&runs, &b), "b own");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        let b_save = save(&runs, &b);
        let err = lend_failing(&mut runs, &config, &b, Some(&b_save));
        assert!(err.contains("FakeFailure"), "{err}");
        assert_eq!(read(&folder).as_deref(), Some("a played"), "put back");
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(read(&b_save).as_deref(), Some("b own"));
        let held = loan(&runs, "FakeTarget").unwrap();
        assert!(held.run == a && held.filled, "{held:?}");
    }

    #[test]
    fn a_mirror_that_cant_be_put_back_is_filled_again_at_the_app_start() {
        let dir = scratch::dir("zootr-swap-put-back-fails");
        let (config, mut runs, folder) = setup(&dir);
        let (a, b) = (
            new(&mut runs, &config, "FakeTarget"),
            new(&mut runs, &config, "FakeTarget"),
        );
        slot(&save(&runs, &b), "b own");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        let err = lend_failing(&mut runs, &config, &b, None);
        assert!(err.contains("FakeFailure") && err.contains("too"), "{err}");
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(read(&save(&runs, &b)).as_deref(), Some("b own"));
        let held = loan(&runs, "FakeTarget").unwrap();
        assert!(held.run == b && !held.filled, "{held:?}");
        runs.returned(&config, &b, idle).unwrap();
        assert_eq!(
            read(&save(&runs, &b)).as_deref(),
            Some("b own"),
            "never copied back"
        );
        runs.reconcile(&config, &History::default(), idle).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("b own"));
        assert!(loan(&runs, "FakeTarget").unwrap().filled);
        assert!(
            unowned(&runs).contains(&Some("half".into())),
            "the mix went aside"
        );
    }

    #[test]
    fn an_app_killed_mid_copy_back_is_healed_at_the_start() {
        let dir = scratch::dir("zootr-swap-killed-copy");
        let (config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a first");
        runs.returned(&config, &a, idle).unwrap();
        slot(&folder, "a second");
        // Killed between moving the old copy aside and the new one in.
        let own = save(&runs, &a);
        let (old, part) = (
            own.with_file_name(".save.old"),
            own.with_file_name(".save.part"),
        );
        std::fs::remove_dir_all(&old).ok();
        std::fs::rename(&own, &old).unwrap();
        slot(&part, "partial");
        runs.reconcile(&config, &History::default(), idle).unwrap();
        assert_eq!(read(&own).as_deref(), Some("a second"));
        assert_eq!(read(&old).as_deref(), Some("a first"));
        assert!(!part.exists());
    }

    #[test]
    fn an_app_killed_mid_mirror_fills_the_folder_again_at_the_start() {
        let dir = scratch::dir("zootr-swap-killed-mirror");
        let (config, mut runs, folder) = setup(&dir);
        let b = new(&mut runs, &config, "FakeTarget");
        slot(&save(&runs, &b), "b own");
        let mut loans = Loans::read(&runs.dir).unwrap();
        loans.set("FakeTarget", Loan::new(&b, 0, false));
        loans.save().unwrap();
        slot(&folder, "half");
        runs.reconcile(&config, &History::default(), idle).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("b own"));
        assert_eq!(read(&save(&runs, &b)).as_deref(), Some("b own"));
        assert!(loan(&runs, "FakeTarget").unwrap().filled);
        assert_eq!(unowned(&runs), [Some("half".into())]);
    }

    #[test]
    fn the_app_start_copies_back_a_newer_folder_unless_the_game_runs() {
        let dir = scratch::dir("zootr-swap-start");
        let (config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        runs.reconcile(&config, &History::default(), |_| true)
            .unwrap();
        assert_eq!(read(&save(&runs, &a)), None, "the game runs");
        runs.reconcile(&config, &History::default(), idle).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
    }

    #[test]
    fn a_target_that_takes_a_save_launches_on_the_runs_own_folder() {
        let dir = scratch::dir("zootr-swap-takes");
        let host = dir.join("host");
        std::fs::create_dir_all(host.join("save")).unwrap();
        std::fs::write(host.join("pso_user.tsv"), "shaders").unwrap();
        let config = Config {
            targets: vec![Target {
                env: vec!["SAVES={save}".into()],
                ..target("FakeTarget", host.join("save").to_str())
            }],
            ..Default::default()
        };
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let a = new(&mut runs, &config, "FakeTarget");
        let lent = lend(&mut runs, &config, &a).unwrap();
        assert_eq!(lent, Some(save(&runs, &a)));
        let cache = save(&runs, &a).with_file_name("pso_user.tsv");
        assert_eq!(std::fs::read_to_string(cache).unwrap(), "shaders");
        assert_eq!(loan(&runs, "FakeTarget"), None, "no swap");
    }

    #[test]
    fn a_launch_is_refused_while_the_game_runs_or_with_nowhere_for_the_save() {
        let dir = scratch::dir("zootr-swap-refused");
        let (mut config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        slot(&folder, "the game's");
        let lent = runs.lend(&config, &History::default(), &a, |_| true);
        assert!(lent.unwrap_err().to_string().contains("Close the game"));
        config.targets[0].save_dir = None;
        assert!(lend(&mut runs, &config, &a).is_err());
        assert_eq!(read(&folder).as_deref(), Some("the game's"));
        assert_eq!(loan(&runs, "FakeTarget"), None);
    }

    #[test]
    fn two_targets_sharing_a_folder_share_its_loan() {
        let dir = scratch::dir("zootr-swap-shared");
        let (mut config, mut runs, folder) = setup(&dir);
        config.targets.push(target("FakeTwin", folder.to_str()));
        let a = new(&mut runs, &config, "FakeTarget");
        let b = new(&mut runs, &config, "FakeTwin");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        lend(&mut runs, &config, &b).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(loan(&runs, "FakeTwin").unwrap().run, b);
        assert_eq!(loan(&runs, "FakeTarget"), None);
        let twin_runs = |t: &Target| t.name == "FakeTwin";
        let lent = runs.lend(&config, &History::default(), &a, twin_runs);
        assert!(lent.is_err(), "its folder is in use");
    }

    #[test]
    fn a_run_on_loan_to_a_running_game_cant_be_deleted() {
        let dir = scratch::dir("zootr-swap-delete");
        let (config, mut runs, _) = setup(&dir);
        let mut history = History::load_from(dir.join("history")).unwrap();
        let a = new(&mut runs, &config, "FakeTarget");
        lend(&mut runs, &config, &a).unwrap();
        let err = runs
            .delete(&config, &a, &mut history, |_| true)
            .unwrap_err();
        assert!(err.to_string().contains("FakeTarget"), "{err}");
        runs.delete(&config, &a, &mut history, idle).unwrap();
        assert!(runs.get(&a).is_err());
    }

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
        let wiped = runs.folder(runs.get(&a).unwrap()).unwrap().join(WIPED);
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
}

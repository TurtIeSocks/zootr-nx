//! Snapshots: copies of a run's save folder, taken before every step that
//! could lose it (a launch, a reinstall, a seed change, a restore), in
//! `<run id>/snapshots/<unix seconds>-<why>/`. A snapshot that can't be
//! made stops the step it guards. The last [`KEEP_LAST`] stay, and the
//! newest of each of the last [`KEEP_DAYS`] days.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use jiff::tz::TimeZone;
use serde::Serialize;
use zootr_game::gamedata::GameData;
use zootr_game::savefile;

use super::slots::{shown_in, slots_in};
use super::swap::busy;
use super::{Config, Playthrough, Runs, Target, now, progress, store};
use crate::history::History;
use crate::kept;

/// The snapshots' folder, in a run's folder.
pub(super) const SNAPSHOTS: &str = "snapshots";

/// The copy a run's save folder kept aside on its last copy back, in the
/// run's folder, before snapshots.
const OLD: &str = ".save.old";

/// The save the last reroll wiped, in the run's folder, before snapshots.
const WIPED: &str = "save-wiped";

/// How many snapshots always stay: the newest ones.
const KEEP_LAST: usize = 10;

/// How many days back the newest snapshot of each day stays, today
/// included.
const KEEP_DAYS: i64 = 7;

/// What a snapshot was taken before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Launch,
    Reinstall,
    /// A seed change, which wipes the save.
    Seed,
    Restore,
    /// A copy back from a target's folder over the run's own save.
    Return,
    /// The copy the last copy back left aside, from before snapshots.
    Old,
    /// The save the last reroll wiped, from before snapshots.
    Wiped,
}

impl Why {
    /// The word its folder's name holds.
    fn word(self) -> &'static str {
        match self {
            Why::Launch => "launch",
            Why::Reinstall => "reinstall",
            Why::Seed => "seed",
            Why::Restore => "restore",
            Why::Return => "return",
            Why::Old => "old",
            Why::Wiped => "wiped",
        }
    }
}

/// One snapshot of a run's save.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "SaveSnapshot")]
pub struct Snapshot {
    /// Its folder's name, which names it to restore.
    pub name: String,
    /// When it was taken, in Unix seconds.
    pub at: u64,
    /// What it was taken before: `launch`, `reinstall`, `seed`,
    /// `restore`, `return`, or `old` and `wiped` for the copies kept
    /// before snapshots.
    pub why: String,
    /// The furthest slot's play time in seconds.
    pub played: Option<u32>,
    /// Checks found in the slot progress shows, which only the app can
    /// read. None here.
    pub found: Option<u32>,
}

impl Runs {
    /// Run `run`'s snapshots folder.
    fn snapshots_dir(&self, run: &Playthrough) -> Result<PathBuf> {
        Ok(self.folder(run)?.join(SNAPSHOTS))
    }

    /// Snapshots run `id`'s save where it is now ([`Runs::save_now`]),
    /// then prunes the old ones. Gives the new snapshot's name: none when
    /// the save holds no slot, or is the newest snapshot already. An error
    /// when the copy fails, which must stop the step it guards.
    pub fn snapshot(&self, config: &Config, id: &str, why: Why) -> Result<Option<String>> {
        let taken = self.snapshot_unpruned(config, id, why)?;
        self.prune_snapshots(id);
        Ok(taken)
    }

    /// [`Runs::snapshot`] without the pruning.
    pub(super) fn snapshot_unpruned(
        &self,
        config: &Config,
        id: &str,
        why: Why,
    ) -> Result<Option<String>> {
        let run = self.get(id)?;
        self.snapshot_of(run, &self.save_now(config, id)?, why)
    }

    /// Snapshots the save folder `from` as run `run`'s, unpruned, the
    /// copies from before snapshots taken in first ([`migrate`]).
    pub(super) fn snapshot_of(
        &self,
        run: &Playthrough,
        from: &Path,
        why: Why,
    ) -> Result<Option<String>> {
        let dir = self.snapshots_dir(run)?;
        let taken = migrate(&self.folder(run)?, &dir).and_then(|_| take(&dir, from, why, now()));
        taken.with_context(|| {
            format!(
                "Couldn't snapshot {}'s save, so nothing was changed",
                run.name
            )
        })
    }

    /// Prunes run `id`'s snapshots to those kept ([`kept_of`]), logging a
    /// failure: the snapshot it follows was made.
    pub(super) fn prune_snapshots(&self, id: &str) {
        let pruned = (self.get(id))
            .and_then(|run| self.snapshots_dir(run))
            .and_then(|dir| prune_in(&dir, now(), &TimeZone::system()));
        if let Err(e) = pruned {
            log::warn!("pruning run {id}'s snapshots: {e:#}");
        }
    }

    /// Run `id`'s snapshots, newest first, the copies from before
    /// snapshots taken in first, under the runs' lock: a copy back moves the
    /// save aside by the same name for a moment. Never inside an edit, which
    /// holds that lock.
    pub fn snapshots(&self, id: &str) -> Result<Vec<Snapshot>> {
        let run = self.get(id)?;
        let dir = self.snapshots_dir(run)?;
        let locked = store::hold(&self.dir)?;
        migrate(&self.folder(run)?, &dir)?;
        drop(locked);
        Ok(list_in(&dir))
    }

    /// Makes run `id`'s save its snapshot `name`, the save as it is now
    /// snapshotted first, so a restore can be undone. A save lent to a
    /// target's folder is restored there too: the folder is copied back,
    /// the run's own save restored, then the folder made it again
    /// ([`Runs::rewrite_save`]). Refused while a game using its save runs.
    pub fn restore(
        &mut self,
        config: &Config,
        id: &str,
        name: &str,
        running: impl Fn(&Target) -> bool,
    ) -> Result<()> {
        let run = self.get(id)?.clone();
        let target = config.named(&run.target)?;
        if let Some(busy) = busy(config, target, &running) {
            bail!("Close the game first: {} is running", busy.name);
        }
        if let Some(on) = self.on_loan(config, &run, &running)? {
            bail!("Close the game first: {} is running", on);
        }
        let from = self.snapshot_dir(id, name)?;
        self.unstrand(config, id)?;
        self.snapshot_unpruned(config, id, Why::Restore)?;
        self.rewrite_save(config, id, |runs| {
            let save = runs.save_dir(runs.get(id)?);
            kept::restore(&from, &save)
                .with_context(|| format!("restoring {}'s save from {name}", run.name))
        })?;
        self.prune_snapshots(id);
        Ok(())
    }

    /// Run `id`'s snapshot `name`'s folder, which must be there.
    pub fn snapshot_dir(&self, id: &str, name: &str) -> Result<PathBuf> {
        let run = self.get(id)?;
        let dir = self.snapshots_dir(run)?;
        anyhow::ensure!(
            names_in(&dir).iter().any(|n| n == name),
            "{} has no snapshot {name}",
            run.name
        );
        Ok(dir.join(name))
    }
}

/// A snapshot folder's name read: when, the order of those taken the same
/// second, and why. None for a name no snapshot has, as a copy part-way.
fn entry(name: &str) -> Option<(u64, u32, &str)> {
    let (at, rest) = name.split_once('-')?;
    let at = at.parse().ok()?;
    let (why, n) = match rest.split_once('-') {
        Some((why, n)) => (why, n.parse().ok()?),
        None => (rest, 1),
    };
    let word = !why.is_empty() && why.bytes().all(|b| b.is_ascii_lowercase());
    word.then_some((at, n, why))
}

/// The snapshots in `dir` by name, newest first.
fn names_in(dir: &Path) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut names: Vec<String> = (read.flatten())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter(|name| entry(name).is_some())
        .collect();
    names.sort_by_key(|name| std::cmp::Reverse(entry(name).map(|(at, n, _)| (at, n))));
    names
}

/// The snapshots in `dir`, newest first.
fn list_in(dir: &Path) -> Vec<Snapshot> {
    (names_in(dir).into_iter())
        .filter_map(|name| {
            let (at, _, why) = entry(&name)?;
            let played = (slots_in(&dir.join(&name)).iter())
                .filter_map(|s| s.played)
                .max();
            Some(Snapshot {
                at,
                why: why.to_owned(),
                played,
                found: None,
                name,
            })
        })
        .collect()
}

/// Copies the save folder `from` to a new snapshot in `dir`, taken `at`.
/// None when `from` holds no slot or is the newest snapshot already.
fn take(dir: &Path, from: &Path, why: Why, at: u64) -> Result<Option<String>> {
    if !zootr_game::savefile::slots(from).is_ok_and(|s| !s.is_empty()) {
        return Ok(None);
    }
    if let Some(newest) = names_in(dir).first()
        && same(from, &dir.join(newest))
    {
        return Ok(None);
    }
    std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    let name = fresh(dir, at, why);
    kept::replace(from, &dir.join(&name))?;
    Ok(Some(name))
}

/// A new snapshot's name in `dir`, taken `at`: numbered after the others
/// taken that second, so the newest is always the last.
fn fresh(dir: &Path, at: u64, why: Why) -> String {
    let word = why.word();
    let names = names_in(dir);
    let n = 1
        + (names.iter())
            .filter(|name| entry(name).is_some_and(|(t, _, _)| t == at))
            .count();
    (n..)
        .map(|n| match n {
            1 => format!("{at}-{word}"),
            n => format!("{at}-{word}-{n}"),
        })
        .find(|name| dir.join(name).symlink_metadata().is_err())
        .expect("some name is free")
}

/// Whether the save folders `a` and `b` hold the same save files.
fn same(a: &Path, b: &Path) -> bool {
    match (save_files(a), save_files(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// The save files in the save folder `dir`, by their path in it: its
/// `.sav` files, and every file in its `slot_NN` folders.
fn save_files(dir: &Path) -> std::io::Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut files = BTreeMap::new();
    for entry in kept::save_entries(dir)? {
        let (entry, is_dir) = entry?;
        let name = entry.file_name();
        if !is_dir {
            files.insert(PathBuf::from(&name), std::fs::read(entry.path())?);
            continue;
        }
        for inner in std::fs::read_dir(entry.path())? {
            let inner = inner?;
            let rel = Path::new(&name).join(inner.file_name());
            files.insert(rel, std::fs::read(inner.path())?);
        }
    }
    Ok(files)
}

/// Removes the snapshots in `dir` that aren't kept at `now` in `tz`.
fn prune_in(dir: &Path, now: u64, tz: &TimeZone) -> Result<()> {
    let names = names_in(dir);
    let ats: Vec<u64> = (names.iter())
        .filter_map(|name| entry(name).map(|(at, _, _)| at))
        .collect();
    for (name, keep) in names.iter().zip(kept_of(&ats, now, tz)) {
        if !keep {
            let path = dir.join(name);
            std::fs::remove_dir_all(&path)
                .with_context(|| format!("removing {}", path.display()))?;
        }
    }
    Ok(())
}

/// Which of the snapshots taken `ats`, newest first, stay at `now` in
/// `tz`: the newest [`KEEP_LAST`], and the newest of each day of the last
/// [`KEEP_DAYS`].
fn kept_of(ats: &[u64], now: u64, tz: &TimeZone) -> Vec<bool> {
    let day = |secs: u64| {
        (jiff::Timestamp::from_second(secs as i64).ok())
            .map(|t| t.to_zoned_datetime(tz.clone()).date())
    };
    let first = (day(now)).and_then(|today| {
        today
            .checked_sub(jiff::Span::new().days(KEEP_DAYS - 1))
            .ok()
    });
    let mut seen = BTreeSet::new();
    (ats.iter().enumerate())
        .map(|(i, &at)| {
            let daily = match (day(at), first) {
                (Some(d), Some(first)) => d >= first && seen.insert(d),
                _ => false,
            };
            i < KEEP_LAST || daily
        })
        .collect()
}

/// Moves the copies kept before snapshots in run folder `folder` into the
/// snapshots folder `dir`, once: `.save.old`, the copy the last copy back
/// left aside, unless it's the only copy (a copy cut off part-way, which
/// [`kept::heal`] puts back), and `save-wiped`, the save the last reroll
/// wiped. Each is dated by its newest slot.
fn migrate(folder: &Path, dir: &Path) -> Result<()> {
    let old = folder.join(OLD);
    let moves = [
        (old, Why::Old, folder.join("save").is_dir()),
        (folder.join(WIPED), Why::Wiped, true),
    ];
    for (from, why, safe) in moves {
        if !safe || !from.is_dir() {
            continue;
        }
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        let name = fresh(dir, dated(&from), why);
        zootr_game::durable::rename(&from, &dir.join(&name))
            .with_context(|| format!("moving {} to {name}", from.display()))?;
    }
    Ok(())
}

/// When the save folder `dir` was saved: its newest slot's time, else the
/// folder's own, else now.
fn dated(dir: &Path) -> u64 {
    let newest = zootr_game::savefile::newest(dir).ok().flatten();
    let path = newest.as_deref().unwrap_or(dir);
    zootr_game::clock::modified(path).map_or_else(|_| now(), |d| d.as_secs())
}

impl Runs {
    /// Fills in the checks found in each of `list`, run `id`'s snapshots, up
    /// to the newest taken before a seed change: that one and older are
    /// another seed's.
    pub fn count_found(
        &self,
        gd: &GameData,
        history: &History,
        id: &str,
        list: &mut [Snapshot],
    ) -> Result<()> {
        let run = self.get(id)?;
        let Some(seed) = run.seed_id() else {
            return Ok(());
        };
        let report = history.report(seed)?;
        let marks = &history.get(seed)?.marks;
        for snapshot in list {
            if matches!(snapshot.why.as_str(), "seed" | "wiped") {
                break;
            }
            let dir = self.snapshot_dir(id, &snapshot.name)?;
            let Some(slot) = shown_in(&dir, None) else {
                continue;
            };
            let Ok(save) = savefile::load(&savefile::slot_file(&dir, slot)) else {
                continue;
            };
            let read = progress(gd, &report.spots, marks, &[], &save)?;
            snapshot.found = Some(read.found);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::loans::Loans;
    use super::super::slots::tests::played;
    use super::super::swap::tests::{lend, new, read, save, setup, slot};
    use super::*;

    const DAY: u64 = 86_400;

    /// The snapshots in `dir`, oldest first, by when and their slot's text.
    fn texts(dir: &Path) -> Vec<(u64, Option<String>)> {
        let mut all: Vec<_> = (names_in(dir).iter())
            .map(|name| (entry(name).unwrap().0, read(&dir.join(name))))
            .collect();
        all.reverse();
        all
    }

    #[test]
    fn retention_keeps_the_last_ten_and_the_newest_of_each_of_seven_days() {
        let root = scratch::dir("zootr-snapshots-retention");
        let (save, dir) = (root.join("save"), root.join(SNAPSHOTS));
        // Three a day for twenty days, at 01:00, 09:00 and 17:00.
        let start = 1_000 * DAY;
        let mut at = start;
        for day in 0..20 {
            for hour in [1, 9, 17] {
                at = start + day * DAY + hour * 3_600;
                slot(&save, &format!("{day} {hour}"));
                take(&dir, &save, Why::Launch, at).unwrap().unwrap();
                prune_in(&dir, at, &TimeZone::UTC).unwrap();
            }
        }
        let held: Vec<_> = texts(&dir).into_iter().map(|(_, t)| t.unwrap()).collect();
        let want = [
            // The newest of days 13 to 16, of the last seven.
            "13 17", "14 17", "15 17", "16 17", // The last ten.
            "16 17", "17 1", "17 9", "17 17", "18 1", "18 9", "18 17", "19 1", "19 9", "19 17",
        ];
        let mut want: Vec<_> = want.iter().map(|s| s.to_string()).collect();
        want.dedup();
        assert_eq!(held, want);
        // A week on with nothing new, the ten stay.
        prune_in(&dir, at + 7 * DAY, &TimeZone::UTC).unwrap();
        assert_eq!(texts(&dir).len(), 10);
    }

    #[test]
    fn a_snapshot_skips_a_save_with_no_slot_or_the_same_as_the_newest() {
        let root = scratch::dir("zootr-snapshots-skip");
        let (save, dir) = (root.join("save"), root.join(SNAPSHOTS));
        assert_eq!(take(&dir, &save, Why::Launch, 10).unwrap(), None, "none");
        std::fs::create_dir_all(&save).unwrap();
        std::fs::write(save.join("option.sav"), "options").unwrap();
        assert_eq!(take(&dir, &save, Why::Launch, 10).unwrap(), None, "no slot");
        slot(&save, "first");
        let first = take(&dir, &save, Why::Launch, 10).unwrap();
        assert_eq!(first.as_deref(), Some("10-launch"));
        assert_eq!(take(&dir, &save, Why::Seed, 11).unwrap(), None, "the same");
        slot(&save, "second");
        let second = take(&dir, &save, Why::Seed, 10).unwrap();
        assert_eq!(second.as_deref(), Some("10-seed-2"), "the same second");
        slot(&save, "third");
        let third = take(&dir, &save, Why::Seed, 10).unwrap();
        assert_eq!(third.as_deref(), Some("10-seed-3"));
        assert_eq!(names_in(&dir), ["10-seed-3", "10-seed-2", "10-launch"]);
        let copied = std::fs::read_to_string(dir.join("10-launch/option.sav")).unwrap();
        assert_eq!(copied, "options");
    }

    #[test]
    fn a_snapshot_that_cant_be_copied_is_an_error() {
        let root = scratch::dir("zootr-snapshots-fail");
        let (save, dir) = (root.join("save"), root.join(SNAPSHOTS));
        slot(&save, "played");
        std::fs::write(&dir, "in the way").unwrap();
        assert!(take(&dir, &save, Why::Launch, 10).is_err());
    }

    #[test]
    fn snapshots_list_when_why_and_the_furthest_slots_play_time() {
        let root = scratch::dir("zootr-snapshots-list");
        let (save, dir) = (root.join("save"), root.join(SNAPSHOTS));
        played(&save, 0, 117);
        played(&save, 5, 7_246);
        take(&dir, &save, Why::Reinstall, 20).unwrap();
        played(&save, 0, 7_300);
        take(&dir, &save, Why::Restore, 30).unwrap();
        std::fs::create_dir_all(dir.join(".40-launch.part")).unwrap();
        let list = list_in(&dir);
        let seen: Vec<_> = (list.iter())
            .map(|s| (s.name.as_str(), s.at, s.why.as_str(), s.played))
            .collect();
        assert_eq!(
            seen,
            [
                ("30-restore", 30, "restore", Some(7_300)),
                ("20-reinstall", 20, "reinstall", Some(7_246)),
            ]
        );
    }

    #[test]
    fn the_old_copy_and_the_wiped_save_migrate_in_once() {
        let root = scratch::dir("zootr-snapshots-migrate");
        let dir = root.join(SNAPSHOTS);
        slot(&root.join(OLD), "aside");
        slot(&root.join(WIPED), "wiped");
        migrate(&root, &dir).unwrap();
        assert!(root.join(OLD).is_dir(), "the only copy stays for heal");
        slot(&root.join("save"), "now");
        migrate(&root, &dir).unwrap();
        assert!(!root.join(OLD).exists() && !root.join(WIPED).exists());
        let list = list_in(&dir);
        let mut whys: Vec<_> = list.iter().map(|s| s.why.as_str()).collect();
        whys.sort();
        assert_eq!(whys, ["old", "wiped"]);
        for s in &list {
            let want = if s.why == "old" { "aside" } else { "wiped" };
            assert_eq!(read(&dir.join(&s.name)).as_deref(), Some(want));
            assert!(s.at > 0);
        }
        migrate(&root, &dir).unwrap();
        assert_eq!(list_in(&dir).len(), 2, "once");
    }

    #[test]
    fn a_launch_snapshots_the_save_and_one_that_cant_is_refused() {
        let dir = scratch::dir("zootr-snapshots-launch");
        let (config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        slot(&save(&runs, &a), "a before");
        let snaps = runs.folder(runs.get(&a).unwrap()).unwrap().join(SNAPSHOTS);
        std::fs::write(&snaps, "in the way").unwrap();
        let err = lend(&mut runs, &config, &a).unwrap_err();
        assert!(format!("{err:#}").contains("Couldn't snapshot"), "{err:#}");
        assert_eq!(read(&folder), None, "nothing went in");
        assert!(Loans::read(&runs.dir).unwrap().get("FakeTarget").is_none());
        std::fs::remove_file(&snaps).unwrap();
        lend(&mut runs, &config, &a).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("a before"));
        let list = runs.snapshots(&a).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].why, "launch");
        let taken = runs.snapshot_dir(&a, &list[0].name).unwrap();
        assert_eq!(read(&taken).as_deref(), Some("a before"));
        slot(&folder, "a played");
        runs.returned(&config, &a, |_| false).unwrap();
        assert_eq!(
            runs.snapshots(&a).unwrap().len(),
            1,
            "the launch's holds it"
        );
        lend(&mut runs, &config, &a).unwrap();
        let list = runs.snapshots(&a).unwrap();
        let taken = runs.snapshot_dir(&a, &list[0].name).unwrap();
        assert_eq!(read(&taken).as_deref(), Some("a played"), "where it is now");
        assert!(runs.snapshot_dir(&a, "1-launch/../..").is_err());
    }

    #[test]
    fn a_restore_snapshots_the_save_first_so_it_can_be_undone() {
        let dir = scratch::dir("zootr-snapshots-restore");
        let (config, mut runs, _) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        let own = save(&runs, &a);
        slot(&own, "two hours in");
        runs.snapshot(&config, &a, Why::Launch).unwrap();
        slot(&own, "a fresh file");
        std::fs::create_dir_all(own.join("slot_04")).unwrap();
        std::fs::write(own.join("slot_04/progress.sav"), "new slot").unwrap();
        let back = runs.snapshots(&a).unwrap()[0].name.clone();
        runs.restore(&config, &a, &back, |_| false).unwrap();
        assert_eq!(read(&own).as_deref(), Some("two hours in"));
        assert!(!own.join("slot_04").exists(), "a slot it lacks goes");
        let list = runs.snapshots(&a).unwrap();
        assert_eq!(list[0].why, "restore");
        let undo = runs.snapshot_dir(&a, &list[0].name).unwrap();
        assert_eq!(read(&undo).as_deref(), Some("a fresh file"));
        runs.restore(&config, &a, &list[0].name, |_| false).unwrap();
        assert_eq!(read(&own).as_deref(), Some("a fresh file"), "undone");
        assert!(runs.restore(&config, &a, "1-launch", |_| false).is_err());
        assert!(runs.restore(&config, &a, "../save", |_| false).is_err());
    }

    #[test]
    fn a_restore_is_refused_while_the_game_runs_and_reaches_a_lent_save() {
        let dir = scratch::dir("zootr-snapshots-restore-lent");
        let (config, mut runs, folder) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        slot(&save(&runs, &a), "before");
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "played");
        let back = runs.snapshots(&a).unwrap()[0].name.clone();
        let err = runs.restore(&config, &a, &back, |_| true).unwrap_err();
        assert!(err.to_string().contains("Close the game first"), "{err}");
        assert_eq!(read(&folder).as_deref(), Some("played"), "untouched");
        assert_eq!(runs.snapshots(&a).unwrap().len(), 1, "no snapshot");
        runs.restore(&config, &a, &back, |_| false).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("before"), "where it plays");
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("before"));
        assert_eq!(runs.save_now(&config, &a).unwrap(), folder, "still lent");
        let list = runs.snapshots(&a).unwrap();
        let undo = list.iter().find(|s| s.why == "restore").unwrap();
        let undo = runs.snapshot_dir(&a, &undo.name).unwrap();
        assert_eq!(read(&undo).as_deref(), Some("played"), "the newest kept");
    }

    /// A copy back moves the save aside under the name the copies from
    /// before snapshots have, to put it back if the new one won't go in.
    #[test]
    fn a_listing_leaves_a_save_a_swap_moved_aside() {
        let dir = scratch::dir("zootr-snapshots-swap");
        let (config, mut runs, _) = setup(&dir);
        let a = new(&mut runs, &config, "FakeTarget");
        slot(&save(&runs, &a), "going in");
        let aside = runs.folder(runs.get(&a).unwrap()).unwrap().join(OLD);
        slot(&aside, "moved aside");
        let swapping = store::hold(&runs.dir).unwrap();
        std::thread::scope(|s| {
            let listing = s.spawn(|| runs.snapshots(&a).unwrap());
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(aside.is_dir(), "taken from the swap");
            drop(swapping);
            assert_eq!(listing.join().unwrap().len(), 1, "one left there since");
        });
    }
}

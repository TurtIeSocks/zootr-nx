//! The saves set aside in `.unowned`, from a swap target's folder no run
//! held, each named for its target and when (`<target>-<at>`, then `-<n>`
//! when that name was taken). The app's start prunes the old ones.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::super::{Runs, now};
use super::save_entries;
use crate::config::Target;
use crate::kept;

/// Where a folder's save no run holds goes, in the runs' folder.
pub(in crate::playthroughs) const UNOWNED: &str = ".unowned";

const DAY: u64 = 24 * 60 * 60;

/// How long a set-aside save is kept, in seconds.
const KEEP_FOR: u64 = 30 * DAY;

/// How many of a target's newest set-aside saves are kept at any age.
const KEEP_NEWEST: usize = 5;

impl Runs {
    /// Copies `folder`'s save, which no run holds, to `.unowned`. Gives
    /// where, or none when the folder holds no save.
    pub(super) fn set_aside(&self, target: &Target, folder: &Path) -> Result<Option<PathBuf>> {
        let held = save_entries(folder)?;
        if held.is_none_or(|held| held.is_empty()) {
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

    /// The app-start pruning of `.unowned`: a set-aside save older than
    /// [`KEEP_FOR`] is deleted, unless it is one of its target's
    /// [`KEEP_NEWEST`] newest. Anything not named as [`Runs::set_aside`]
    /// names a save is left. Each is tried, and the first failure is given.
    pub(super) fn prune_unowned(&self) -> Result<()> {
        let Ok(dir) = std::fs::read_dir(self.dir.join(UNOWNED)) else {
            return Ok(());
        };
        let mut by_target: BTreeMap<String, Vec<(u64, u64, PathBuf)>> = BTreeMap::new();
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            if let (true, Some((target, at, n))) = (is_dir, set_aside_as(&name)) {
                let aside = by_target.entry(target.to_owned()).or_default();
                aside.push((at, n, entry.path()));
            }
        }
        let today = now();
        let mut failed = None;
        for mut aside in by_target.into_values() {
            aside.sort_by_key(|(at, n, _)| std::cmp::Reverse((*at, *n)));
            for (at, _, path) in aside.into_iter().skip(KEEP_NEWEST) {
                let age = today.saturating_sub(at);
                if age < KEEP_FOR {
                    continue;
                }
                match std::fs::remove_dir_all(&path) {
                    Ok(()) => log::info!(
                        "deleted {}, set aside {} days ago",
                        path.display(),
                        age / DAY
                    ),
                    Err(e) => drop(failed.get_or_insert(
                        anyhow::Error::from(e).context(format!("deleting {}", path.display())),
                    )),
                }
            }
        }
        failed.map_or(Ok(()), Err)
    }
}

/// The target, time and number a set-aside save's folder name gives: a
/// last number smaller than the one before it is a number, else the time.
fn set_aside_as(name: &str) -> Option<(&str, u64, u64)> {
    let number = |s: &str| {
        (s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u64>().ok())
            .flatten()
    };
    let (rest, last) = name.rsplit_once('-')?;
    let last = number(last)?;
    if let Some((target, at)) = rest.rsplit_once('-')
        && let Some(at) = number(at)
        && last < at
    {
        return Some((target, at, last));
    }
    Some((rest, last, 0))
}

#[cfg(test)]
mod tests {
    use super::super::super::now;
    use super::super::tests::{idle, setup, slot};
    use super::UNOWNED;
    use crate::history::History;

    #[test]
    fn the_app_start_prunes_old_set_aside_saves_past_each_targets_newest_five() {
        let dir = scratch::dir("zootr-swap-prune");
        let (config, mut runs, _) = setup(&dir);
        let aside = runs.dir.join(UNOWNED);
        let today = now();
        let at = |days: u64| today - days * super::DAY;
        // Each set-aside save, and whether the prune keeps it.
        let mut all = vec![];
        for days in [1, 2, 3, 4, 5, 6] {
            all.push((format!("FakeTarget-{}", at(days)), true));
        }
        all.push((format!("FakeTarget-{}-1", at(6)), true));
        for days in [40, 41] {
            all.push((format!("FakeTarget-{}", at(days)), false));
        }
        all.push((format!("Fake-2-{}", at(50)), true));
        for days in [60, 61, 62, 63] {
            all.push((format!("FakeTwin-{}", at(days)), true));
        }
        all.push((format!("FakeTwin-{}-1", at(64)), true));
        all.push((format!("FakeTwin-{}", at(64)), false));
        all.push((format!("FakeTwin-{}", at(65)), false));
        for (name, _) in &all {
            slot(&aside.join(name), name);
        }
        let part = format!(".FakeTarget-{}.part", at(90));
        slot(&aside.join(&part), "part");
        std::fs::write(aside.join("FakeNotes-1"), "a file").unwrap();
        runs.reconcile(&config, &History::default(), idle).unwrap();
        for (name, kept) in &all {
            assert_eq!(aside.join(name).exists(), *kept, "{name}");
        }
        assert!(aside.join(part).exists(), "not a set-aside save");
        assert!(aside.join("FakeNotes-1").exists(), "not a folder");
    }
}

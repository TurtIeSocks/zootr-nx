//! Installs a seed's mod onto the targets, and takes it off. [`place`]
//! builds one seed and puts it where it goes.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, TryLockError};

use anyhow::{Context, Result, bail, ensure};

use crate::config::Target;
use ounce_romfs::copy_mod;
use zootr_game::game::Release;
use zootr_game::progress::{self, Run, Step, Stopped, TookOff};
use zootr_patch::patch;
use zootr_seed::generate::{STAMP, Stamp, keeps};

mod job;
mod place;

pub use job::{Job, Place};
pub use place::{Order, Out, Placed, Put, place, place_warned};

/// Held while a seed is being installed, so two can't overlap.
static INSTALLING: Mutex<()> = Mutex::new(());

/// Install and uninstall refuse to overlap, so every test that installs
/// takes turns.
#[cfg(any(test, feature = "fixture"))]
pub static INSTALLS: Mutex<()> = Mutex::new(());

/// Run `f` unless another install runs or any target's game is open.
fn guarded<T>(targets: &[Target], f: impl FnOnce() -> Result<T>) -> Result<T> {
    // A panic under the lock leaves it poisoned, not held.
    let _installing = match INSTALLING.try_lock() {
        Ok(held) => held,
        Err(TryLockError::Poisoned(left)) => left.into_inner(),
        Err(TryLockError::WouldBlock) => bail!("Already writing a seed"),
    };
    ensure!(!targets.is_empty(), "add a target first");
    if let Some(t) = running(targets) {
        bail!("Close the game first: {} is running", t.name);
    }
    f()
}

/// Each target's name and mod folder, for a run's log.
fn folders(targets: &[Target]) -> Vec<(String, PathBuf)> {
    let folders = targets.iter();
    folders
        .map(|t| (t.name.clone(), t.mod_dir.clone()))
        .collect()
}

/// The first target whose game is open.
fn running(targets: &[Target]) -> Option<&Target> {
    targets.iter().find(|t| t.running())
}

/// The targets that take a seed for `release`, each other one named on
/// the log. Errors when there are targets but none takes it.
fn taking(targets: &[Target], release: Release) -> Result<Vec<Target>> {
    let (skip, take): (Vec<_>, Vec<_>) = targets.iter().partition(|t| t.skips(release).is_some());
    for why in skip.iter().filter_map(|t| t.skips(release)) {
        log::warn!("{why}");
    }
    ensure!(
        skip.is_empty() || !take.is_empty(),
        "no target runs {}, which this seed is for",
        release.name()
    );
    Ok(take.into_iter().cloned().collect())
}

/// Run `write` once, into the first target taking a seed for `release`
/// ([`Target::skips`] the rest), copy what it wrote to every other
/// distinct folder, then write each target's settings line. A folder no
/// target reads the cheat from keeps only the exefs patch, or, for a game
/// that builds that in ([`Target::bakes`]), splits it (see
/// [`patch::split`]). Refuses while another install runs or any target's
/// game is open. Returns what `write` did.
///
/// A stop or failure (a panic too) before any folder's mod is replaced
/// changes nothing. After, the targets would hold a mix of seeds, or a mod
/// without its cheat, so it takes the mod off every one.
pub fn install<T>(
    targets: &[Target],
    release: Release,
    run: &Run,
    write: impl FnOnce(&Path) -> Result<T>,
) -> Result<T> {
    install_stamped(targets, release, run, None, write)
}

/// [`install`], then each folder stamped with `stamp`, the seed's
/// [`seed_key`](zootr_seed::generate::seed_key), once every folder and settings line is written: see
/// [`refresh`].
fn install_stamped<T>(
    targets: &[Target],
    release: Release,
    run: &Run,
    stamp: Option<&str>,
    write: impl FnOnce(&Path) -> Result<T>,
) -> Result<T> {
    let targets = &taking(targets, release)?;
    guarded(targets, || {
        let wrote: Result<T> = progress::caught(|| {
            let mut done = HashSet::new();
            let folders: Vec<&Target> =
                targets.iter().filter(|t| done.insert(&t.mod_dir)).collect();
            let (first, rest) = folders.split_first().context("no targets")?;
            run.target(&first.name);
            let out = write(&first.mod_dir)?;
            // One seed is the same in every folder: the rest get a copy.
            for t in rest {
                run.check()?;
                run.target(&t.name);
                copy_mod(&first.mod_dir, &t.mod_dir)?;
            }
            for t in &folders {
                let here = || targets.iter().filter(|o| o.mod_dir == t.mod_dir);
                if here().any(Target::reads_cheats) {
                    continue;
                }
                match here().any(Target::bakes) {
                    true => patch::split(&t.mod_dir)?,
                    false => patch::remove_cheat(&t.mod_dir)?,
                }
            }
            settings_lines(targets, run)?;
            for t in &folders {
                let at = t.mod_dir.join(STAMP);
                match stamp {
                    Some(stamp) => zootr_game::durable::replace(&at, stamp)
                        .with_context(|| format!("writing {}", at.display()))?,
                    None => gone(fs::remove_file(&at), &at)?,
                }
            }
            Ok(out)
        });
        match wrote {
            Err(e) if run.replaced() => {
                // A fresh error, so a stop doesn't pass for one that left
                // the targets as they were.
                if let Err(off) = take_off(targets) {
                    bail!("the mod stayed on ({off:#}) after: {e:#}");
                }
                Err(match progress::stopped(&e) {
                    Some(_) => Stopped { took_off: true }.into(),
                    None => e.context(TookOff),
                })
            }
            wrote => wrote,
        }
    })
}

/// Write each target's settings line, as the install's last step.
fn settings_lines(targets: &[Target], run: &Run) -> Result<()> {
    run.step(Step::Installing)?;
    for t in targets {
        run.detail(&t.name);
        if let Some(line) = &t.settings_file {
            line.apply(&t.mod_dir, t.control.as_deref())?;
        }
    }
    Ok(())
}

/// Whether every one of `taken`, the targets taking the seed, holds an
/// install of the seed stamping `seed` that Continue keeps ([`keeps`]),
/// `test` for a test run's: each one's install finished.
fn current(taken: &[Target], seed: &str, test: bool) -> bool {
    let kept = |t: &Target| keeps(Stamp::read(&t.mod_dir).as_ref(), seed, test);
    !taken.is_empty() && taken.iter().all(kept)
}

/// When the targets taking `release` already hold an install of the seed
/// stamping `seed` ([`seed_stamp`](zootr_seed::generate::seed_stamp)) that Continue keeps ([`keeps`]),
/// `test` for a test run's, write each settings line again and return
/// true, with nothing rebuilt. Else false, nothing changed. Refuses like
/// [`install`].
fn refresh(
    targets: &[Target],
    release: Release,
    seed: &str,
    test: bool,
    run: &Run,
) -> Result<bool> {
    let taken = &taking(targets, release)?;
    guarded(taken, || {
        if !current(taken, seed, test) {
            return Ok(false);
        }
        settings_lines(taken, run)?;
        run.detail("already installed");
        Ok(true)
    })
}

/// Take the mod off every target, its romfs and the settings lines that
/// point into it, so the game runs vanilla until the next install. `off`
/// runs once any target lost its mod, though another's removal failed.
pub fn uninstall(targets: &[Target], off: impl FnOnce() -> Result<()>) -> Result<()> {
    guarded(targets, || {
        let failed = failures(targets);
        if failed.len() < targets.len() {
            off()?;
        }
        all_off(&failed)
    })
}

/// Take the mod off every target, each tried even after one fails.
fn take_off(targets: &[Target]) -> Result<()> {
    all_off(&failures(targets))
}

/// Takes the mod off each target, and why it stayed on where it did.
fn failures(targets: &[Target]) -> Vec<String> {
    (targets.iter())
        .filter_map(|t| take_off_one(t).err())
        .map(|e| format!("{e:#}"))
        .collect()
}

fn all_off(failed: &[String]) -> Result<()> {
    ensure!(failed.is_empty(), "{}", failed.join("; "));
    Ok(())
}

fn take_off_one(t: &Target) -> Result<()> {
    let romfs = t.mod_dir.join("romfs");
    gone(fs::remove_dir_all(&romfs), &romfs)?;
    patch::remove(&t.mod_dir)?;
    let stamp = t.mod_dir.join(STAMP);
    gone(fs::remove_file(&stamp), &stamp)?;
    if let Some(line) = &t.settings_file {
        line.remove(t.control.as_deref())?;
    }
    Ok(())
}

/// `removed`, the removal of `path`, done when it was already gone.
fn gone(removed: std::io::Result<()>, path: &Path) -> Result<()> {
    match removed {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", path.display()))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SettingsFile;

    /// A seed's table with the progressive lines and nothing else.
    fn climbing() -> zootr_patch::patch::SeedTable<'static> {
        zootr_patch::patch::SeedTable {
            progressive: zootr_ids::progressive::Lines::climbing(),
            ..Default::default()
        }
    }

    #[test]
    fn a_write_that_panicked_leaves_the_next_one_free() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("poisoned");
        let targets = [Target {
            name: "t".into(),
            app: dir.join("nothing runs this"),
            mod_dir: dir.join("mod"),
            ..Default::default()
        }];
        let panicked = std::panic::catch_unwind(|| uninstall(&targets, || panic!("fake")));
        assert!(panicked.is_err());
        uninstall(&targets, || Ok(())).unwrap();
    }

    #[test]
    fn uninstalling_takes_the_romfs_cheat_and_mod_settings_lines_off_every_target() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("uninstall");
        let mod_dir = dir.join("mod");
        std::fs::create_dir_all(mod_dir.join("romfs/Pack")).unwrap();
        std::fs::write(mod_dir.join(zootr_seed::generate::SPOILER), "").unwrap();
        zootr_patch::patch::install(&mod_dir, zootr_game::game::Release::V111, &climbing())
            .unwrap();
        let env = dir.join("env.txt");
        std::fs::write(&env, "A=1\nKEY=x\n").unwrap();
        let target = |line| Target {
            name: "t".into(),
            app: dir.join("nothing runs this"),
            mod_dir: mod_dir.clone(),
            settings_file: line,
            ..Default::default()
        };
        let line = SettingsFile {
            file: env.clone(),
            lines: vec!["KEY={romfs}".into(), "FOCUS=1".into()],
        };
        let targets = [target(None), target(Some(line))];
        uninstall(&targets, || Ok(())).unwrap();
        uninstall(&targets, || Ok(())).unwrap();
        assert!(
            !mod_dir.join("romfs").exists() && mod_dir.join(zootr_seed::generate::SPOILER).exists()
        );
        let v111 = zootr_patch::patch::Hook::of(zootr_game::game::Release::V111);
        assert!(!v111.path(&mod_dir).exists());
        assert_eq!(std::fs::read_to_string(&env).unwrap(), "A=1\nFOCUS=1\n");
        assert!(uninstall(&[], || panic!("no target lost it")).is_err());
    }

    /// One target that keeps its mod doesn't hide that the others lost
    /// theirs: History has to forget the seed.
    #[test]
    fn a_mod_taken_off_only_some_targets_is_told_as_off() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("uninstall-some");
        let target = |name: &str| Target {
            name: name.into(),
            app: "/nowhere/zootr-test.app".into(),
            mod_dir: dir.join(name),
            ..Default::default()
        };
        let targets = [target("off"), target("stuck")];
        std::fs::create_dir_all(dir.join("off/romfs")).unwrap();
        std::fs::create_dir_all(dir.join("stuck")).unwrap();
        // A file where the folder goes can't be removed as one.
        std::fs::write(dir.join("stuck/romfs"), "").unwrap();
        let mut told = false;
        let off = || {
            told = true;
            Ok(())
        };
        let err = uninstall(&targets, off).unwrap_err();
        assert!(told && !dir.join("off/romfs").exists());
        assert!(format!("{err:#}").contains("stuck"), "{err:#}");
        assert!(uninstall(&targets[1..], || panic!("it kept its mod")).is_err());
    }

    #[test]
    fn install_writes_one_folder_copies_it_to_the_rest_then_every_settings_line() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("install");
        let target = |name: &str, mod_dir: &str, line: bool| Target {
            name: name.into(),
            app: "/nowhere/zootr-test.app".into(),
            mod_dir: dir.join(mod_dir),
            settings_file: line.then(|| SettingsFile {
                file: dir.join(format!("{name}.txt")),
                lines: vec!["K={romfs}".into()],
            }),
            ..Default::default()
        };
        let targets = [
            target("a", "m1", false),
            target("b", "m1", true),
            target("c", "m2", true),
        ];
        let mut wrote = vec![];
        let last = install(&targets, Release::V111, &Run::silent(), |d| {
            wrote.push(d.to_owned());
            std::fs::create_dir_all(d.join("romfs/Pack"))?;
            std::fs::write(d.join("romfs/Pack/seed.txt"), "7")?;
            Ok(wrote.len())
        })
        .unwrap();
        // One seed, written once: a second folder gets a copy of it.
        assert_eq!((wrote, last), (vec![dir.join("m1")], 1));
        let copied = std::fs::read_to_string(dir.join("m2/romfs/Pack/seed.txt")).unwrap();
        assert_eq!(copied, "7");
        assert!(dir.join("b.txt").is_file() && dir.join("c.txt").is_file());
        assert!(install(&[], Release::V111, &Run::silent(), |_| Ok(())).is_err());
    }

    #[test]
    fn a_stamped_seed_refreshes_until_another_seed_or_uninstall_replaces_it() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("stamp");
        let target = |name: &str| Target {
            name: name.into(),
            app: "/nowhere/zootr-test.app".into(),
            mod_dir: dir.join(name),
            settings_file: Some(SettingsFile {
                file: dir.join(format!("{name}.txt")),
                lines: vec!["K={romfs}".into()],
            }),
            ..Default::default()
        };
        let targets = [target("a"), target("b")];
        let (run, v111) = (Run::silent(), Release::V111);
        let write = |d: &Path| -> Result<()> { Ok(fs::create_dir_all(d.join("romfs"))?) };
        let key = |seed: &str| format!("version {}\n{seed}", zootr_seed::generate::VERSION);
        let fresh = |seed| refresh(&targets, v111, seed, false, &run).unwrap();
        assert!(!fresh("seed 1"), "nothing installed yet");
        install_stamped(&targets, v111, &run, Some(&key("seed 1")), write).unwrap();
        fs::remove_file(dir.join("b.txt")).unwrap();
        assert!(
            fresh("seed 1") && dir.join("b.txt").is_file(),
            "lines written again"
        );
        assert!(!fresh("seed 2"));
        // A failed install changes nothing: the targets still hold seed 1.
        let failed = install_stamped(
            &targets,
            v111,
            &run,
            Some(&key("seed 2")),
            |_| -> Result<()> { anyhow::bail!("no") },
        );
        assert!(failed.is_err() && fresh("seed 1") && !fresh("seed 2"));
        // A folder missing its stamp isn't current.
        fs::remove_file(dir.join("b").join(STAMP)).unwrap();
        assert!(!fresh("seed 1"));
        install_stamped(&targets, v111, &run, Some(&key("seed 1")), write).unwrap();
        install(&targets, v111, &run, write).unwrap();
        assert!(!fresh("seed 1"), "an unstamped seed replaced it");
        install_stamped(&targets, v111, &run, Some(&key("seed 1")), write).unwrap();
        uninstall(&targets, || Ok(())).unwrap();
        assert!(!fresh("seed 1") && !dir.join("a").join(STAMP).exists());
    }

    #[test]
    fn a_target_of_another_build_is_skipped_and_none_taking_it_is_an_error() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("builds");
        let target = |name: &str, release| Target {
            name: name.into(),
            app: "/nowhere/zootr-test.app".into(),
            mod_dir: dir.join(name),
            release,
            ..Default::default()
        };
        let targets = [
            target("base", Some(Release::V100)),
            target("either", None),
            target("update", Some(Release::V111)),
        ];
        let mut wrote = vec![];
        install(&targets, Release::V111, &Run::silent(), |d| {
            wrote.push(d.to_owned());
            std::fs::create_dir_all(d.join("romfs"))?;
            Ok(())
        })
        .unwrap();
        assert_eq!(wrote, [dir.join("either")]);
        assert!(dir.join("update/romfs").is_dir() && !dir.join("base").exists());
        let names = |r| taking(&targets, r).unwrap().into_iter().map(|t| t.name);
        assert_eq!(names(Release::V100).collect::<Vec<_>>(), ["base", "either"]);
        let err = install(&targets[..1], Release::V111, &Run::silent(), |_| Ok(()));
        let err = err.unwrap_err().to_string();
        assert_eq!(err, "no target runs 1.1.1, which this seed is for");
    }

    #[test]
    fn the_cheat_stays_only_where_a_target_reads_it() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("cheat");
        let target = |mod_dir: &str, line: &str| Target {
            name: mod_dir.into(),
            app: "/nowhere/zootr-test.app".into(),
            mod_dir: dir.join(mod_dir),
            settings_file: Some(SettingsFile {
                file: dir.join(format!("{mod_dir}.txt")),
                lines: vec![line.into()],
            }),
            ..Default::default()
        };
        use zootr_game::game::Release;
        use zootr_patch::patch::Hook;
        let has = |m: &str, r| Hook::of(r).path(&dir.join(m)).exists();
        let ips = |m: &str, r| Hook::of(r).ips_path(&dir.join(m)).is_file();
        // Either way round: a folder written first without a reader still
        // hands the cheat to the copy that has one.
        for order in [["reads", "not"], ["not", "reads"]] {
            let _ = std::fs::remove_dir_all(&*dir);
            let line = |m| {
                if m == "reads" {
                    "C={cheats}"
                } else {
                    "R={romfs}"
                }
            };
            let targets = order.map(|m| target(m, line(m)));
            install(&targets, Release::V111, &Run::silent(), |d| {
                zootr_patch::patch::install(d, Release::V111, &climbing())
            })
            .unwrap();
            assert!(has("reads", Release::V111) && !has("not", Release::V111));
            assert!(
                ips("reads", Release::V111) && ips("not", Release::V111),
                "{order:?}: every folder has the IPS"
            );
            assert!(dir.join("not/exefs/zootr.pchtxt").is_file());
        }
        // A game that builds the exefs patch in gets it without the table,
        // which comes as a cheat, for the build the patch names: 1.0.0's here.
        let _ = std::fs::remove_dir_all(&*dir);
        let built = Target {
            rebuild: Some(crate::config::Rebuild::default()),
            game: None,
            ..target("built", "R={romfs}")
        };
        install(&[built], Release::V100, &Run::silent(), |d| {
            zootr_patch::patch::install(d, Release::V100, &climbing())
        })
        .unwrap();
        let exefs = std::fs::read_to_string(dir.join("built/exefs/zootr.pchtxt")).unwrap();
        let v100 = Hook::of(Release::V100);
        assert_eq!(exefs, v100.pchtxt(&v100.code_patches().unwrap()));
        assert!(has("built", Release::V100) && ips("built", Release::V100));
        assert!(!has("built", Release::V111) && !ips("built", Release::V111));
        // So does a mod folder in a launcher profile, with no rebuild table:
        // its launcher builds the patch in, and asks again when it changes.
        let _ = std::fs::remove_dir_all(&*dir);
        std::fs::create_dir_all(dir.join("profile/mods")).unwrap();
        std::fs::write(dir.join("profile").join(crate::config::PROFILE), "{}").unwrap();
        let profiled = target("profile/mods/zootr", "R={romfs}");
        install(&[profiled], Release::V111, &Run::silent(), |d| {
            zootr_patch::patch::install(d, Release::V111, &climbing())
        })
        .unwrap();
        let exefs = std::fs::read_to_string(dir.join("profile/mods/zootr/exefs/zootr.pchtxt"));
        let v111 = Hook::of(Release::V111);
        assert_eq!(exefs.unwrap(), v111.pchtxt(&v111.code_patches().unwrap()));
        assert!(
            has("profile/mods/zootr", Release::V111),
            "the table, as a cheat"
        );
    }

    #[test]
    fn a_stop_or_failure_once_a_folder_is_replaced_takes_the_mod_off_every_target() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("stop");
        let target = |name: &str| Target {
            name: name.into(),
            app: "/nowhere/zootr-test.app".into(),
            mod_dir: dir.join(name),
            settings_file: Some(SettingsFile {
                file: dir.join(format!("{name}.txt")),
                lines: vec!["K={romfs}".into()],
            }),
            ..Default::default()
        };
        let targets = [target("a"), target("b")];
        let fresh = || {
            for t in &targets {
                std::fs::create_dir_all(t.mod_dir.join("romfs")).unwrap();
                std::fs::write(dir.join(format!("{}.txt", t.name)), "A=1\nK=old\n").unwrap();
            }
        };
        let installed = |t: &Target| t.mod_dir.join("romfs").exists();
        let line = |t: &Target| std::fs::read_to_string(dir.join(format!("{}.txt", t.name)));
        let as_were = || {
            assert!(targets.iter().all(installed));
            assert!(targets.iter().all(|t| line(t).unwrap() == "A=1\nK=old\n"));
        };
        let off = || {
            assert!(!targets.iter().any(installed));
            assert!(targets.iter().all(|t| line(t).unwrap() == "A=1\n"));
        };

        // Before writing replaced a folder, the targets keep what they had.
        fresh();
        let run = Run::silent();
        run.stopper().stop();
        let err = install(&targets, Release::V111, &run, |_| run.step(Step::Checks)).unwrap_err();
        assert!(!progress::took_off(&err));
        as_were();
        let err = install(&targets, Release::V111, &Run::silent(), |_| -> Result<()> {
            bail!("broke")
        })
        .unwrap_err();
        assert!(!progress::took_off(&err));
        as_were();

        // After, a stop, a failure and a panic each take the mod off.
        let run = Run::silent();
        let err = install(&targets, Release::V111, &run, |_| {
            run.mark_replaced();
            run.stopper().stop();
            run.check()
        })
        .unwrap_err();
        assert!(progress::stopped(&err).unwrap().took_off);
        off();
        fresh();
        let run = Run::silent();
        let err = install(&targets, Release::V111, &run, |_| -> Result<()> {
            run.mark_replaced();
            bail!("the table needs 4076 bytes, 3968 are free")
        })
        .unwrap_err();
        assert!(progress::took_off(&err));
        assert!(format!("{err:#}").ends_with(": the table needs 4076 bytes, 3968 are free"));
        off();
        fresh();
        let run = Run::silent();
        let err = install(&targets, Release::V111, &run, |_| -> Result<()> {
            run.mark_replaced();
            panic!("index out of bounds")
        })
        .unwrap_err();
        assert!(progress::took_off(&err));
        assert!(format!("{err:#}").contains("the generator crashed: index out of bounds"));
        off();
        // A target the mod won't come off neither keeps it on the rest nor
        // hides why the install failed.
        fresh();
        let run = Run::silent();
        let stuck = targets[0].mod_dir.join("romfs");
        let err = install(&targets, Release::V111, &run, |_| -> Result<()> {
            run.mark_replaced();
            std::fs::remove_dir_all(&stuck)?;
            std::fs::write(&stuck, "")?;
            bail!("broke")
        })
        .unwrap_err();
        assert!(!installed(&targets[1]) && line(&targets[1]).unwrap() == "A=1\n");
        let message = format!("{err:#}");
        assert!(
            message.contains("removing") && message.ends_with(": broke"),
            "{message}"
        );
        std::fs::remove_file(&stuck).unwrap();
        // A stop there says so too, never that the targets are as they were.
        fresh();
        let run = Run::silent();
        let err = install(&targets, Release::V111, &run, |_| {
            run.mark_replaced();
            std::fs::remove_dir_all(&stuck)?;
            std::fs::write(&stuck, "")?;
            run.stopper().stop();
            run.check()
        })
        .unwrap_err();
        assert!(progress::stopped(&err).is_none());
        let message = format!("{err:#}");
        assert!(message.contains("stayed on"), "{message}");
        std::fs::remove_file(&stuck).unwrap();
        // And the lock it held is free for the next install.
        fresh();
        install(&targets[..1], Release::V111, &Run::silent(), |_| Ok(())).unwrap();
    }

    /// Every caller of [`generate`](zootr_seed::generate::generate) outside tests, and why its folder is
    /// finished right: a seed written straight into a target's folder keeps
    /// its table in the exefs patch, and a game that builds the patch in
    /// rebuilds for every seed. A new caller goes through `install` or
    /// `throwaway`, and is added here on purpose.
    const WRITERS: [(&str, &str); 5] = [
        (
            "crates/zootr-services/src/install/place.rs",
            "Out::write installs, or writes a folder no target reads",
        ),
        ("crates/zootr-ap/src/lib.rs", "into a throwaway folder"),
        (
            "crates/zootr-live/src/sweep/night/mod.rs",
            "roll, which install and throwaway take",
        ),
        (
            "crates/zootr-services/src/install/job.rs",
            "install or throwaway",
        ),
        ("crates/zootr-seed/src/generate/tests/seed.rs", "tests"),
    ];

    #[test]
    fn every_seed_writer_is_one_that_finishes_its_folder() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = Vec::new();
        for dir in ["crates", "app/src-tauri/src"] {
            walk(&root.join(dir), &mut |path| {
                if path.file_name().is_some_and(|n| n == "tests.rs") {
                    return;
                }
                let text = std::fs::read_to_string(path).unwrap();
                // Up to its tests: one item only tests use can sit higher up.
                let code = (text.match_indices("#[cfg(test)]"))
                    .find(|&(at, cfg)| {
                        let after = text[at + cfg.len()..].trim_start();
                        (after.lines().next()).is_some_and(|l| l.ends_with("mod tests {"))
                    })
                    .map_or(text.as_str(), |(at, _)| &text[..at]);
                let calls = code.lines().filter(|l| {
                    let l = l.trim_start();
                    !l.starts_with("//")
                        && !l.contains("fn generate(")
                        && (l.contains("generate::generate(") || l.contains(" generate(&"))
                });
                if calls.count() > 0 {
                    let rel = path.strip_prefix(&root).unwrap().to_string_lossy();
                    found.push(rel.replace('\\', "/"));
                }
            });
        }
        let listed: Vec<&str> = WRITERS.iter().map(|(f, _)| *f).collect();
        for f in &found {
            assert!(
                listed.contains(&f.as_str()),
                "{f} calls generate: see WRITERS"
            );
        }
        for f in listed {
            assert!(
                found.iter().any(|g| g == f),
                "{f} no longer calls generate: drop it from WRITERS"
            );
        }
    }

    /// Each `.rs` file under `dir`.
    fn walk(dir: &Path, each: &mut dyn FnMut(&Path)) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            match path.is_dir() {
                true => walk(&path, each),
                false if path.extension().is_some_and(|e| e == "rs") => each(&path),
                false => {}
            }
        }
    }
}

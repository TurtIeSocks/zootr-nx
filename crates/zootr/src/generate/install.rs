//! Installs a seed's mod onto the targets, and takes it off.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result, bail, ensure};

use crate::config::STAMP;
use crate::config::Target;
use crate::game::Release;
use crate::generate::Extras;
use crate::patch;
use crate::progress::{self, Run, Step, Stopped, TookOff};
use crate::settings::Settings;
use ounce_formats::Romfs;
use ounce_formats::copy_mod;

/// Held while a seed is being installed, so two can't overlap.
static INSTALLING: Mutex<()> = Mutex::new(());

/// Install and uninstall refuse to overlap, so every test that installs
/// takes turns.
#[cfg(any(test, feature = "fixture"))]
pub static INSTALLS: Mutex<()> = Mutex::new(());

/// Run `f` unless another install runs or any target's game is open.
fn guarded<T>(targets: &[Target], f: impl FnOnce() -> Result<T>) -> Result<T> {
    let Ok(_installing) = INSTALLING.try_lock() else {
        bail!("Already writing a seed");
    };
    ensure!(!targets.is_empty(), "add a target first");
    if let Some(t) = running(targets) {
        bail!("Close the game first: {} is running", t.name);
    }
    f()
}

/// Run `write` into a folder that's gone again after: a seed built for
/// the history alone, which keeps what it needs to build it again.
pub fn throwaway<T>(write: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    static RUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Tests keep it beside the build, where a killed run's leftovers (it
    // and the `.part` beside it) are swept, not in a RAM-backed temp folder.
    #[cfg(test)]
    let dir = scratch::dir(&format!("zootr-unplaced-{run}"));
    #[cfg(not(test))]
    let dir = std::env::temp_dir().join(format!("zootr-unplaced-{}-{run}", std::process::id()));
    let out = write(&dir);
    std::fs::remove_dir_all(&dir).ok();
    out
}

/// The first target whose game is open.
pub fn running(targets: &[Target]) -> Option<&Target> {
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
/// distinct folder, then write each target's settings line. A folder no target reads the cheat from keeps only the
/// exefs patch, or, for a game that builds that in ([`Target::bakes`]),
/// splits it (see [`patch::split`]). Refuses while another install runs or any target's game
/// is open. Returns what `write` did.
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
/// [`seed_key`], once every folder and settings line is written: see
/// [`refresh`].
pub fn install_stamped<T>(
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
                    Some(stamp) => fs::write(&at, stamp)?,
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

/// What tells one seed's mod from another's: the dump and build that
/// write it, then [`seed_stamp`].
pub fn seed_key(romfs: &Romfs, seed: u64, settings: &Settings, extras: &Extras) -> String {
    let stamp = seed_stamp(seed, settings, extras);
    format!("{}\n{stamp}", crate::per_dump::key(romfs))
}

/// The seed's part of the stamp in `mod_dir`, the dump and build left
/// out: [`seed_stamp`] as the seed's install wrote it. None without one.
pub fn stamped_seed(mod_dir: &Path) -> Option<String> {
    let stamp = fs::read_to_string(mod_dir.join(STAMP)).ok()?;
    // seed_key's dump part is two lines: the build, then the romfs folder.
    stamp.splitn(3, '\n').nth(2).map(str::to_owned)
}

/// The seed's part of [`seed_key`]: its share string, then what the
/// share code leaves out but the mod differs by. Its colors, audio and
/// mods, so two runs of one seed in different looks don't share a stamp,
/// and whether it leaves the tab out, which changes the patch.
pub fn seed_stamp(seed: u64, settings: &Settings, extras: &Extras) -> String {
    let share = crate::share::encode(seed, settings, extras);
    let looks = Extras {
        colors: extras.colors.clone(),
        audio: extras.audio.clone(),
        overlays: extras.overlays.clone(),
        ..Default::default()
    };
    let looks = match looks.is_empty() {
        true => String::new(),
        false => format!(
            "\nlooks {}",
            serde_json::to_string(&looks).expect("plain data")
        ),
    };
    let tab = match extras.no_randomizer_tab {
        true => "\nno-randomizer-tab",
        false => "",
    };
    format!("{share}{looks}{tab}")
}

/// Whether every one of `taken`, the targets taking the seed, holds the
/// stamp `key`: each one's install finished.
fn current(taken: &[Target], key: &str) -> bool {
    let stamped = |t: &Target| fs::read_to_string(t.mod_dir.join(STAMP)).is_ok_and(|s| s == key);
    !taken.is_empty() && taken.iter().all(stamped)
}

/// When the targets taking `release` already hold the seed `key` stamps
/// ([`install_stamped`]), write each settings line again and return true,
/// with nothing rebuilt. Else false, nothing changed. Refuses like
/// [`install`].
pub fn refresh(targets: &[Target], release: Release, key: &str, run: &Run) -> Result<bool> {
    let taken = &taking(targets, release)?;
    guarded(taken, || {
        if !current(taken, key) {
            return Ok(false);
        }
        settings_lines(taken, run)?;
        run.detail("already installed");
        Ok(true)
    })
}

/// Take the mod off every target, its romfs and the settings lines that
/// point into it, so the game runs vanilla until the next install.
pub fn uninstall(targets: &[Target]) -> Result<()> {
    guarded(targets, || take_off(targets))
}

/// Take the mod off every target, each tried even after one fails.
fn take_off(targets: &[Target]) -> Result<()> {
    let failed: Vec<String> = (targets.iter())
        .filter_map(|t| take_off_one(t).err())
        .map(|e| format!("{e:#}"))
        .collect();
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
    fn climbing() -> crate::patch::SeedTable<'static> {
        crate::patch::SeedTable {
            progressive: crate::progressive::Lines::climbing(),
            ..Default::default()
        }
    }

    #[test]
    fn a_seed_without_the_tab_has_its_own_stamp() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = crate::settings::Settings::new();
        let key = |no_randomizer_tab| {
            let extras = Extras {
                no_randomizer_tab,
                ..Default::default()
            };
            seed_key(&romfs, 7, &settings, &extras)
        };
        assert_ne!(key(false), key(true), "a reinstall writes the other patch");
        assert_eq!(
            key(true),
            key(false) + "\nno-randomizer-tab",
            "one with it keeps its stamp"
        );
    }

    #[test]
    fn a_seed_in_other_colors_audio_or_mods_has_its_own_stamp() {
        let settings = crate::settings::Settings::new();
        let plain = Extras::default();
        let stamp = |extras: &Extras| seed_stamp(7, &settings, extras);
        let colors = Extras::default()
            .styled(
                crate::generate::Drafts {
                    colors: [(
                        "hair".to_string(),
                        crate::colors::Pick::Mode(crate::colors::Mode::Random),
                    )]
                    .into(),
                    ..Default::default()
                },
                7,
            )
            .unwrap();
        let audio = Extras {
            audio: [("FakeSlot".to_string(), "FakeTrack".to_string())].into(),
            ..Default::default()
        };
        let mods = Extras {
            overlays: vec!["/fake/mod".into()],
            ..Default::default()
        };
        let stamps = [&plain, &colors, &audio, &mods].map(stamp);
        for (i, a) in stamps.iter().enumerate() {
            for b in &stamps[i + 1..] {
                assert_ne!(a, b, "two looks, two stamps");
            }
        }
        assert_eq!(
            stamp(&plain),
            crate::share::encode(7, &settings, &plain),
            "a plain seed keeps its stamp"
        );
    }

    #[test]
    fn uninstalling_takes_the_romfs_cheat_and_mod_settings_lines_off_every_target() {
        let _turn = INSTALLS.lock().unwrap();
        let dir = scratch::dir("uninstall");
        let mod_dir = dir.join("mod");
        std::fs::create_dir_all(mod_dir.join("romfs/Pack")).unwrap();
        std::fs::write(mod_dir.join(crate::generate::SPOILER), "").unwrap();
        crate::patch::install(&mod_dir, crate::game::Release::V111, &climbing()).unwrap();
        let env = dir.join("env.txt");
        std::fs::write(&env, "A=1\nKEY=x\n").unwrap();
        let target = |line| Target {
            name: "t".into(),
            app: dir.join("nothing runs this"),
            mod_dir: mod_dir.clone(),
            settings_file: line,
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release: None,
        };
        let line = SettingsFile {
            file: env.clone(),
            lines: vec!["KEY={romfs}".into(), "FOCUS=1".into()],
        };
        let targets = [target(None), target(Some(line))];
        uninstall(&targets).unwrap();
        uninstall(&targets).unwrap();
        assert!(!mod_dir.join("romfs").exists() && mod_dir.join(crate::generate::SPOILER).exists());
        let v111 = crate::patch::Hook::of(crate::game::Release::V111);
        assert!(!v111.path(&mod_dir).exists());
        assert_eq!(std::fs::read_to_string(&env).unwrap(), "A=1\nFOCUS=1\n");
        assert!(uninstall(&[]).is_err());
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
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release: None,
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
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release: None,
        };
        let targets = [target("a"), target("b")];
        let (run, v111) = (Run::silent(), Release::V111);
        let write = |d: &Path| -> Result<()> { Ok(fs::create_dir_all(d.join("romfs"))?) };
        let fresh = |key| refresh(&targets, v111, key, &run).unwrap();
        assert!(!fresh("seed 1"), "nothing installed yet");
        install_stamped(&targets, v111, &run, Some("seed 1"), write).unwrap();
        fs::remove_file(dir.join("b.txt")).unwrap();
        assert!(
            fresh("seed 1") && dir.join("b.txt").is_file(),
            "lines written again"
        );
        assert!(!fresh("seed 2"));
        // A failed install changes nothing: the targets still hold seed 1.
        let failed = install_stamped(&targets, v111, &run, Some("seed 2"), |_| -> Result<()> {
            anyhow::bail!("no")
        });
        assert!(failed.is_err() && fresh("seed 1") && !fresh("seed 2"));
        // A folder missing its stamp isn't current.
        fs::remove_file(dir.join("b").join(STAMP)).unwrap();
        assert!(!fresh("seed 1"));
        install_stamped(&targets, v111, &run, Some("seed 1"), write).unwrap();
        install(&targets, v111, &run, write).unwrap();
        assert!(!fresh("seed 1"), "an unstamped seed replaced it");
        install_stamped(&targets, v111, &run, Some("seed 1"), write).unwrap();
        uninstall(&targets).unwrap();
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
            settings_file: None,
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release,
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
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release: None,
        };
        use crate::game::Release;
        use crate::patch::Hook;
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
                crate::patch::install(d, Release::V111, &climbing())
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
            crate::patch::install(d, Release::V100, &climbing())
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
            crate::patch::install(d, Release::V111, &climbing())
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
            save_dir: None,
            args: vec![],
            control: None,
            bridge: None,
            env: vec![],
            harness_env: vec![],
            rebuild: None,
            game: None,
            release: None,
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

    /// Every caller of [`generate`](super::generate) outside tests, and why its folder is
    /// finished right: a seed written straight into a target's folder keeps
    /// its table in the exefs patch, and a game that builds the patch in
    /// rebuilds for every seed. A new caller goes through `install` or
    /// `throwaway`, and is added here on purpose.
    const WRITERS: [(&str, &str); 6] = [
        (
            "crates/zootr/src/generate/place.rs",
            "Out::write installs, or writes a folder no target reads",
        ),
        ("crates/zootr/src/ap/bench.rs", "into a throwaway folder"),
        ("crates/zootr/src/ap/compat.rs", "into a throwaway folder"),
        (
            "crates/zootr-live/src/sweep/night/mod.rs",
            "roll, which install and throwaway take",
        ),
        ("app/src-tauri/src/generating.rs", "install or throwaway"),
        ("crates/zootr/src/generate/tests/seed.rs", "tests"),
    ];

    #[test]
    fn every_seed_writer_is_one_that_finishes_its_folder() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = Vec::new();
        for dir in [
            "crates/zootr/src",
            "crates/zootr-cli/src",
            "crates/zootr-live/src",
            "app/src-tauri/src",
        ] {
            walk(&root.join(dir), &mut |path| {
                if path.file_name().is_some_and(|n| n == "tests.rs") {
                    return;
                }
                let text = std::fs::read_to_string(path).unwrap();
                let code = text.split("#[cfg(test)]").next().unwrap();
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

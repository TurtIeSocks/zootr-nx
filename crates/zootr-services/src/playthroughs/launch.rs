//! Play: a run's save lent to its target's folder and the game opened on
//! it. The app's Play and `zootr shuffle --hand` both go through [`play`].

use std::path::Path;
use std::thread::JoinHandle;

use anyhow::{Context, Result, ensure};

use super::{Playthrough, Runs, Why};
use crate::config::{Config, Launching, Target};
use crate::history::History;

/// A run's game [`play`] opened.
pub struct Opened {
    pub run: Playthrough,
    pub target: Target,
    /// Holds the target as running: drop it once the game quits.
    pub launching: Launching,
    /// Gives the turn queue its game back once the game quits
    /// ([`crate::turn::plays`]).
    pub queue: Option<JoinHandle<()>>,
}

/// Opens run `id`'s game as Play does: the launch's snapshot, then
/// `install` puts its seed on its target, then its save is lent to the
/// target's folder and the game opened, and the turn queue told it's the
/// maintainer's. `gate` holds off save writes from the lend until the
/// target is marked running.
pub fn play<G>(
    id: &str,
    install: impl FnOnce() -> Result<()>,
    gate: impl FnOnce() -> G,
) -> Result<Opened> {
    let (config, dir) = (Config::load()?, super::dir()?);
    play_in(&config, &dir, id, install, gate, History::load, start)
}

/// Opens target `name`'s game with no run, on the save folder it has, and
/// tells the turn queue it's the maintainer's. `gate` is as [`play`]'s. The
/// game counts as running until the [`Launching`] drops.
pub fn boot<G>(name: &str, gate: impl FnOnce() -> G) -> Result<(Target, Launching)> {
    boot_in(&Config::load()?, name, gate, start)
}

/// [`boot`] on `config`'s targets, `open` opening the game.
fn boot_in<G>(
    config: &Config,
    name: &str,
    gate: impl FnOnce() -> G,
    open: impl FnOnce(&Target, &[String], &[(String, String)]) -> Result<()>,
) -> Result<(Target, Launching)> {
    let target = config.named(name)?.clone();
    let args = target.launch_args(config.game.as_deref())?;
    let env = target.launch_env(None)?;
    let held = gate();
    closed(&target)?;
    let launching = opened(&target, &args, &env, held, open)?;
    let playing = target.clone();
    crate::turn::plays(config.turn.clone(), move || playing.running());
    Ok((target, launching))
}

/// Refuses while `target`'s game runs.
fn closed(target: &Target) -> Result<()> {
    ensure!(
        !target.running(),
        "Close the game first: {} is running",
        target.name
    );
    Ok(())
}

/// Starts `target`'s game with `args` and `env`.
fn start(target: &Target, args: &[String], env: &[(String, String)]) -> Result<()> {
    let mut env = env.to_vec();
    if cfg!(target_os = "linux") {
        env.extend(on_x11(&env, |name| std::env::var_os(name).is_some()));
    }
    zootr_game::platform::open_game(&target.app, args, &env, target.control.as_deref())
        .with_context(|| format!("Couldn't open {}", target.app.display()))
}

/// The line that opens a Linux game's window on X11, unless its `env` or
/// ours (`set`) picks one already, or there's no X11 display. On Wayland
/// nothing can tell where a window is, so the app's overlays couldn't sit
/// on it.
fn on_x11(env: &[(String, String)], set: impl Fn(&str) -> bool) -> Option<(String, String)> {
    const DRIVER: &str = "SDL_VIDEODRIVER";
    let picked = set(DRIVER) || env.iter().any(|(name, _)| name == DRIVER);
    (set("DISPLAY") && !picked).then(|| (DRIVER.into(), "x11".into()))
}

/// Marks `target` running, lets go of the gate `held`, then `open`s its
/// game.
fn opened<G>(
    target: &Target,
    args: &[String],
    env: &[(String, String)],
    held: G,
    open: impl FnOnce(&Target, &[String], &[(String, String)]) -> Result<()>,
) -> Result<Launching> {
    target.claim_settings()?;
    let launching = target.launching();
    drop(held);
    open(target, args, env)?;
    Ok(launching)
}

/// Waits for run `id`'s game on `target` to quit, then copies a lent save
/// back to the run and marks it played. `launching` holds the target as
/// running until then, and `gate` holds off save writes from that mark
/// dropping until the save is back.
pub fn wait_back<G>(
    id: &str,
    target: &Target,
    launching: Launching,
    gate: impl FnOnce() -> G,
) -> Result<()> {
    crate::turn::quits(|| target.game_up());
    let held = gate();
    drop(launching);
    let config = Config::load()?;
    let returned = Runs::edit(|runs| runs.returned(&config, id, Target::running));
    drop(held);
    returned.map(drop)
}

/// Settles every lent save, as the app does when it starts: a save left in
/// a swap target's folder is copied back to its run, and a swap cut off
/// part-way is finished. Gives each swap target whose game still runs, with
/// the run its folder holds and its hold as running, for a
/// [`wait_back`] of its own.
pub fn settle_loans(config: &Config) -> Vec<(Target, String, Launching)> {
    // Read first: a game that quits before its wait starts is still
    // copied back by the wait, never left to the next start.
    let running = Runs::load().and_then(|runs| runs.lent_running(config, Target::running));
    let checked = History::load()
        .and_then(|history| Runs::edit(|runs| runs.reconcile(config, &history, Target::running)));
    if let Err(e) = checked {
        log::warn!("Checking the runs' saves: {e:#}");
    }
    let running = running.unwrap_or_else(|e| {
        log::warn!("Finding the games to watch: {e:#}");
        Vec::new()
    });
    (running.into_iter())
        .map(|(target, id)| {
            let launching = target.launching();
            (target, id, launching)
        })
        .collect()
}

/// [`play`] on the runs in `dir`, `history` read once installed, `open`
/// opening the game.
fn play_in<G>(
    config: &Config,
    dir: &Path,
    id: &str,
    install: impl FnOnce() -> Result<()>,
    gate: impl FnOnce() -> G,
    history: impl FnOnce() -> Result<History>,
    open: impl FnOnce(&Target, &[String], &[(String, String)]) -> Result<()>,
) -> Result<Opened> {
    let name = Runs::load_from(dir)?.get(id)?.target.clone();
    let target = config.named(&name)?.clone();
    closed(&target)?;
    let args = target.launch_args(config.game.as_deref())?;
    // The launch's snapshot first, so the reinstall's finds it taken.
    Runs::edit_in(dir, |runs| runs.snapshot(config, id, Why::Launch))?;
    install()?;
    let held = gate();
    let history = history()?;
    let save = Runs::edit_in(dir, |runs| runs.lend(config, &history, id, Target::running))?;
    let env = target.launch_env(save.as_deref())?;
    let launching = opened(&target, &args, &env, held, open)?;
    let run = Runs::edit_in(dir, |runs| Ok(runs.launched(id)?.clone()))?;
    let playing = target.clone();
    let queue = crate::turn::plays(config.turn.clone(), move || playing.running());
    Ok(Opened {
        run,
        target,
        launching,
        queue,
    })
}

#[cfg(test)]
mod tests {
    use super::super::State;
    use super::super::swap::tests::{lend, loan, new, read, save, setup, slot};
    use super::*;

    /// Runs `a`, played in the target's folder, and `b`, new, saved in
    /// `dir`, on a target no other test marks running.
    fn played(dir: &Path) -> (Config, std::path::PathBuf, String, String) {
        let (mut config, mut runs, folder) = setup(dir);
        config.targets[0].name = "FakePlayed".into();
        let (a, b) = (
            new(&mut runs, &config, "FakePlayed"),
            new(&mut runs, &config, "FakePlayed"),
        );
        lend(&mut runs, &config, &a).unwrap();
        slot(&folder, "a played");
        runs.save().unwrap();
        (config, folder, a, b)
    }

    #[test]
    fn play_keeps_the_last_runs_save_lends_the_folder_and_marks_the_run_started() {
        let dir = scratch::dir("zootr-play-opens");
        let (config, folder, a, b) = played(&dir);
        let runs_dir = dir.join("playthroughs");
        let mut opened_on = None;
        let opened = play_in(
            &config,
            &runs_dir,
            &b,
            || Ok(()),
            || (),
            || Ok(History::default()),
            |t, _, _| {
                opened_on = Some(t.name.clone());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(opened_on.as_deref(), Some("FakePlayed"));
        assert_eq!(opened.run.state(), State::Started);
        assert!(opened.target.running(), "held running until it quits");
        drop(opened);
        let runs = Runs::load_from(&runs_dir).unwrap();
        assert_eq!(read(&save(&runs, &a)).as_deref(), Some("a played"));
        assert_eq!(read(&folder), None, "b's fresh save");
        assert_eq!(loan(&runs, "FakePlayed").unwrap().run, b);
    }

    #[test]
    fn a_failed_install_leaves_the_folder_and_its_loan_as_they_were() {
        let dir = scratch::dir("zootr-play-install-fails");
        let (config, folder, a, b) = played(&dir);
        let runs_dir = dir.join("playthroughs");
        let failed = play_in(
            &config,
            &runs_dir,
            &b,
            || anyhow::bail!("fake install failure"),
            || (),
            || Ok(History::default()),
            |_, _, _| panic!("no game opens"),
        );
        assert!(failed.is_err());
        let runs = Runs::load_from(&runs_dir).unwrap();
        assert_eq!(read(&folder).as_deref(), Some("a played"));
        assert_eq!(loan(&runs, "FakePlayed").unwrap().run, a);
        assert_eq!(runs.get(&b).unwrap().state(), State::New);
    }

    #[test]
    fn a_linux_game_opens_on_x11_unless_something_else_is_picked() {
        let x11 = Some(("SDL_VIDEODRIVER".to_string(), "x11".to_string()));
        let desktop = |name: &str| name == "DISPLAY";
        assert_eq!(on_x11(&[], desktop), x11);
        assert_eq!(on_x11(&[], |_| false), None, "no X11 display");
        assert_eq!(on_x11(&[], |_| true), None, "picked for every game");
        let own = [("SDL_VIDEODRIVER".to_string(), "wayland".to_string())];
        assert_eq!(on_x11(&own, desktop), None, "picked for this target");
    }

    /// The dev page's Play, while the game it opens is up already.
    #[test]
    fn a_game_that_runs_isnt_opened_again() {
        let dir = scratch::dir("zootr-boot-twice");
        let (mut config, ..) = setup(&dir);
        config.targets[0].name = "FakeBooted".into();
        let mut opens = 0;
        let mut boot = || {
            boot_in(
                &config,
                "FakeBooted",
                || (),
                |_, _, _| {
                    opens += 1;
                    Ok(())
                },
            )
        };
        let first = boot().unwrap();
        let again = boot().map(drop).unwrap_err().to_string();
        assert_eq!(again, "Close the game first: FakeBooted is running");
        drop(first);
        boot().map(drop).unwrap();
        assert_eq!(opens, 2);
    }
}

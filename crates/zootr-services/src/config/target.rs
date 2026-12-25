//! Where a seed installs and the game runs, and its preset JSON.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::{Config, Rebuild, SettingsFile};
use zootr_game::game::Release;
use zootr_game::platform;
use zootr_seed::generate::STAMP;

/// The start of the mark the game keeps in the cheat folder while
/// its cheats run.
const CRASH_MARK: &str = ".cheats-running-";

/// The targets a launch opened the game on and whose watch hasn't seen it
/// quit yet, by name ([`Target::launching`]).
static LAUNCHING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Holds a target as running from just before its game opens until
/// dropped: a game booting answers on neither its bridge nor, under
/// another name, its process.
#[must_use]
pub struct Launching(String);

impl Drop for Launching {
    fn drop(&mut self) {
        launching().remove(&self.0);
    }
}

fn launching() -> std::sync::MutexGuard<'static, BTreeSet<String>> {
    zootr_game::lock(&LAUNCHING)
}

/// Where a seed installs and the game runs. Nothing here knows which one it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Target {
    pub name: String,
    /// What Play opens, and whose process means the game is running.
    pub app: PathBuf,
    /// The mod folder: install writes `<mod_dir>/romfs`.
    pub mod_dir: PathBuf,
    /// Settings file lines written on install, e.g. `KEY={romfs}`.
    #[serde(
        default,
        alias = "settings_line",
        skip_serializing_if = "Option::is_none"
    )]
    pub settings_file: Option<SettingsFile>,
    /// The game's save folder, holding `slot_NN/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_dir: Option<PathBuf>,
    /// Passed to `app` when Play starts it. `{game}` becomes the game dump.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// A file the game polls for input lines, for the play harness. A
    /// settings line names it with `{control}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<PathBuf>,
    /// The target's control socket. With it, live reads, dev tools
    /// and the play harness go through the socket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge: Option<PathBuf>,
    /// `NAME=VALUE` lines set when Play starts `app`. `{bridge}` becomes
    /// the socket, and `{save}` the save folder of the run launched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<String>,
    /// `NAME=VALUE` lines the play harness adds to `env` when it starts
    /// `app`, never the app's own Play: muted, slower, its own saves.
    /// `{save}` becomes the run's save folder, and a line naming it is left
    /// out when a start has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harness_env: Vec<String>,
    /// How to rebuild a game that bakes exefs patches in at build time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebuild: Option<Rebuild>,
    /// The turn queue's game this target is part of: one of several slots
    /// on a machine. None is this machine's game (`turn.here`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    /// The game build this target runs. None takes a seed of either build
    /// (a game that picks its patch by the build IDs in the file names).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<Release>,
    /// The play harness's own game: agents launch and install only here,
    /// and the app never makes a run on it ([`Side`](super::Side)).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub harness: bool,
    /// Fields a newer build wrote, kept for it.
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub other: BTreeMap<String, serde_json::Value>,
}

impl Target {
    /// Why a seed for `release` skips this target: it runs another build.
    pub fn skips(&self, release: Release) -> Option<String> {
        let runs = self.release.filter(|&r| r != release)?;
        Some(format!(
            "skipped {}: it runs {}, this seed is for {}",
            self.name,
            runs.name(),
            release.name()
        ))
    }

    /// Whether the game loads the cheat, which only a settings line that
    /// passes `{cheats}` hands it. Any other game reads the exefs patch.
    pub fn reads_cheats(&self) -> bool {
        (self.settings_file.iter())
            .flat_map(|f| &f.lines)
            .any(|l| l.contains("{cheats}"))
    }

    /// Whether the game's last run crashed with the cheat on, so its next
    /// start runs with every cheat off: the game leaves a mark in
    /// the cheat folder while its cheats run, and a clean exit takes it
    /// away. Only meaningful while the game isn't running.
    pub fn hook_held_off(&self) -> bool {
        !self.crash_marks().is_empty()
    }

    /// Lets the next start run the cheat again, as a clean exit would.
    pub fn clear_crash_marks(&self) -> Result<()> {
        for mark in self.crash_marks() {
            std::fs::remove_file(&mark).with_context(|| format!("removing {}", mark.display()))?;
        }
        Ok(())
    }

    fn crash_marks(&self) -> Vec<PathBuf> {
        let Ok(dir) = std::fs::read_dir(self.mod_dir.join("cheats")) else {
            return vec![];
        };
        dir.filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(CRASH_MARK))
            })
            .collect()
    }

    /// Whether the game is running: launching from this app
    /// ([`Target::launching`]), or [`Target::game_up`].
    pub fn running(&self) -> bool {
        launching().contains(&self.name) || self.game_up()
    }

    /// Marks the game as running until the mark is dropped, for a launch
    /// to hold from just before it opens the game until the game quits.
    pub fn launching(&self) -> Launching {
        launching().insert(self.name.clone());
        Launching(self.name.clone())
    }

    /// Whether the game is up: answering on its bridge when it has
    /// one, since `app` may only launch it under another name, else a
    /// process started from `app`'s path. A socket another build shares
    /// counts only with a process in this build ([`Target::running_among`]).
    pub fn game_up(&self) -> bool {
        // Only a bridge is shared, so only it needs every target saved.
        if self.bridge.is_none() {
            return platform::running(&self.app);
        }
        let all = Config::load_all().map(|c| c.targets).unwrap_or_default();
        self.running_among(&all, Path::new(platform::PROC))
    }

    /// Write this target's settings lines before its game starts, since
    /// another target may share the file ([`Target::claim_settings_among`]).
    pub fn claim_settings(&self) -> Result<()> {
        if self.settings_file.is_none() {
            return Ok(());
        }
        let all = Config::load_all()?.targets;
        self.claim_settings_among(&all)
    }

    /// Set this target's settings lines, its mod's when the mod holds a
    /// seed and the vanilla ones otherwise, and drop the keys only another
    /// of `all` sets in the same file. Two builds of one game can share a
    /// host's file, which holds whichever installed last.
    pub fn claim_settings_among(&self, all: &[Target]) -> Result<()> {
        let Some(mine) = &self.settings_file else {
            return Ok(());
        };
        let others: Vec<_> = (all.iter())
            .filter(|t| t.name != self.name)
            .filter_map(|t| t.settings_file.as_ref())
            .collect();
        let installed = self.mod_dir.join(STAMP).exists();
        let mod_dir = installed.then_some(self.mod_dir.as_path());
        mine.claim(mod_dir, self.control.as_deref(), &others)
    }

    /// `args` with `{game}` filled in.
    pub fn launch_args(&self, game: Option<&Path>) -> Result<Vec<String>> {
        self.with_game(&self.args, game)
    }

    /// `env` as pairs, with `{bridge}` filled in and `{save}` by `save`:
    /// what the app's Play starts the game with. A line naming `{save}` is
    /// left out without one.
    pub fn launch_env(&self, save: Option<&Path>) -> Result<Vec<(String, String)>> {
        Ok(with_save(&self.pairs(&self.env)?, save))
    }

    /// `env` and then `harness_env` as pairs, `{bridge}` filled in and
    /// `{save}` left for [`with_save`], and last [`HARNESS`]: what the play
    /// harness starts the game with.
    pub fn harness_env(&self) -> Result<Vec<(String, String)>> {
        let mut env = self.pairs(&self.env)?;
        env.extend(self.pairs(&self.harness_env)?);
        env.push((HARNESS.0.into(), HARNESS.1.into()));
        Ok(env)
    }

    /// Whether Play can start the game on a run's own save folder: an `env`
    /// line names `{save}`. The harness's lines don't count.
    pub fn takes_save(&self) -> bool {
        self.env.iter().any(|l| l.contains(SAVE))
    }

    /// Whether the harness can start the game on a save folder of its own.
    pub fn names_save(&self) -> bool {
        self.harness_env.iter().any(|l| l.contains(SAVE))
    }

    /// Also makes the bridge's folder when a line names it: the game only
    /// serves a socket whose folder exists, and one under `/run/user` is
    /// gone after every reboot.
    fn pairs(&self, lines: &[String]) -> Result<Vec<(String, String)>> {
        if let Some(dir) = self.bridge.as_deref().and_then(Path::parent)
            && lines.iter().any(|l| l.contains("{bridge}"))
        {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("making the bridge's folder {}", dir.display()))?;
        }
        lines
            .iter()
            .map(|line| {
                let (name, value) = line
                    .split_once('=')
                    .with_context(|| format!("env line {line:?} isn't NAME=VALUE"))?;
                let value = match &self.bridge {
                    Some(b) => value.replace("{bridge}", &b.to_string_lossy()),
                    None if value.contains("{bridge}") => {
                        bail!(
                            "env line {line:?} names {{bridge}}, but {} has none",
                            self.name
                        )
                    }
                    None => value.to_owned(),
                };
                Ok((name.to_owned(), value))
            })
            .collect()
    }
}

/// The env line every harness launch adds: the app reads it on the game's
/// process and leaves a game an agent's run started alone (no overlays,
/// no taken buttons, no writes).
pub const HARNESS: (&str, &str) = ("ZOOTR_HARNESS", "1");

/// What an env or harness line names for the run's save folder.
pub(super) const SAVE: &str = "{save}";

/// `env` with `{save}` filled in by `save`, or the lines naming it left out
/// when there's none.
pub fn with_save(env: &[(String, String)], save: Option<&Path>) -> Vec<(String, String)> {
    env.iter()
        .filter_map(|(name, value)| match save {
            Some(s) => Some((name.clone(), value.replace(SAVE, &s.to_string_lossy()))),
            None if value.contains(SAVE) => None,
            None => Some((name.clone(), value.clone())),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::{scratch, target};

    /// Two targets sharing `dir/env.txt`, each with its own mod folder.
    fn sharing(dir: &Path) -> [Target; 2] {
        let file = dir.join("env.txt");
        let one = |name: &str, extra: &[&str]| Target {
            mod_dir: dir.join(name),
            settings_file: Some(SettingsFile {
                file: file.clone(),
                lines: ["ROMFS={romfs}".to_owned(), "FOCUS=1".to_owned()]
                    .into_iter()
                    .chain(extra.iter().map(|l| l.to_string()))
                    .collect(),
            }),
            ..target(name, None)
        };
        [one("a", &["SAVE=/a"]), one("b", &[])]
    }

    #[test]
    fn a_launch_writes_its_own_lines() {
        let dir = scratch("claim-own");
        let all @ [a, b] = &sharing(&dir);
        for t in all {
            std::fs::create_dir_all(&t.mod_dir).unwrap();
            std::fs::write(t.mod_dir.join(STAMP), "seed").unwrap();
        }
        a.claim_settings_among(all).unwrap();
        b.claim_settings_among(all).unwrap();
        let romfs = b.mod_dir.join("romfs");
        assert_eq!(
            std::fs::read_to_string(dir.join("env.txt")).unwrap(),
            format!("ROMFS={}\nFOCUS=1\n", romfs.display())
        );
    }

    #[test]
    fn an_unstamped_target_launches_vanilla() {
        let dir = scratch("claim-vanilla");
        let all @ [a, b] = &sharing(&dir);
        std::fs::create_dir_all(&a.mod_dir).unwrap();
        std::fs::write(a.mod_dir.join(STAMP), "seed").unwrap();
        a.claim_settings_among(all).unwrap();
        b.claim_settings_among(all).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("env.txt")).unwrap(),
            "FOCUS=1\n"
        );
    }

    #[test]
    fn launch_args_fill_in_the_game() {
        let t = Target {
            args: vec!["-g".into(), "{game}".into(), "-f".into()],
            ..target("a", None)
        };
        let game = Path::new("/My Games/oot.nup");
        assert_eq!(
            t.launch_args(Some(game)).unwrap(),
            ["-g", "/My Games/oot.nup", "-f"]
        );
        assert!(t.launch_args(None).is_err());
        assert!(target("b", None).launch_args(None).unwrap().is_empty());
    }

    #[test]
    fn a_crash_mark_holds_the_hook_off_until_cleared() {
        let dir = scratch("crash-mark");
        let t = Target {
            mod_dir: dir.to_path_buf(),
            ..target("a", None)
        };
        assert!(!t.hook_held_off());
        let cheats = dir.join("cheats");
        std::fs::create_dir_all(&cheats).unwrap();
        std::fs::write(cheats.join("0123456789ABCDEF.txt"), "").unwrap();
        assert!(!t.hook_held_off());
        std::fs::write(cheats.join(".cheats-running-0400486024DEC000"), "").unwrap();
        assert!(t.hook_held_off());
        t.clear_crash_marks().unwrap();
        assert!(!t.hook_held_off());
        assert!(cheats.join("0123456789ABCDEF.txt").exists());
    }

    #[test]
    fn a_target_of_another_build_skips_the_seed() {
        let either = target("a", None);
        let base = Target {
            release: Some(Release::V100),
            ..target("FakeBase", None)
        };
        assert_eq!(either.skips(Release::V100), None);
        assert_eq!(either.skips(Release::V111), None);
        assert_eq!(base.skips(Release::V100), None);
        assert_eq!(
            base.skips(Release::V111).unwrap(),
            "skipped FakeBase: it runs 1.0.0, this seed is for 1.1.1"
        );
    }

    #[test]
    fn a_target_without_a_build_still_loads_and_writes_none() {
        let old = Target::import_at(r#"{"name":"n","app":"/a","mod_dir":"/m"}"#, None).unwrap();
        assert_eq!(old.release, None);
        assert!(!old.export().contains("release"));
        let config: Config =
            serde_json::from_str(r#"{"targets":[{"name":"n","app":"/a","mod_dir":"/m"}]}"#)
                .unwrap();
        assert_eq!(config.targets[0].release, None);
        let base = r#"{"name":"n","app":"/a","mod_dir":"/m","release":"1.0.0"}"#;
        let base = Target::import_at(base, None).unwrap();
        assert_eq!(base.release, Some(Release::V100));
        assert_eq!(Target::import_at(&base.export(), None).unwrap(), base);
    }

    #[test]
    fn running_ignores_paths_nothing_runs() {
        let t = Target {
            app: "/nowhere/zootr-test.app (copy)".into(),
            ..target("a", None)
        };
        assert!(!t.running());
    }

    #[test]
    fn a_launching_target_runs_until_its_mark_drops() {
        let fake = |name: &str| Target {
            app: "/nowhere/zootr-test.app (launching)".into(),
            ..target(name, None)
        };
        let (one, two) = (fake("FakeLaunchOne"), fake("FakeLaunchTwo"));
        let mark = one.launching();
        assert!(one.running() && !one.game_up(), "booting, not up yet");
        assert!(!two.running(), "another target reads its own game");
        drop(mark);
        assert!(!one.running());
    }

    #[cfg(unix)]
    #[test]
    fn a_bridge_target_runs_while_its_socket_answers() {
        let path = scratch::short("zootr-running");
        let t = Target {
            bridge: Some(path.to_path_buf()),
            ..target("a", None)
        };
        assert!(!t.running_among(&[], Path::new("/nowhere/proc")));
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        assert!(t.running_among(&[], Path::new("/nowhere/proc")));
        drop(listener);
    }

    #[test]
    fn a_bridge_and_env_round_trip_and_fill_in() {
        // Outside the home folder, which an export writes as `~`.
        let sock = scratch::short("zootr-round-trip-sock");
        let text = format!(
            r#"{{"name":"n","app":"/a","mod_dir":"/m","bridge":{},"env":["SOCK={{bridge}}","MEM=rw"]}}"#,
            serde_json::to_string(&*sock).unwrap()
        );
        let t = Target::import_at(&text, None).unwrap();
        assert_eq!(t.bridge.as_deref(), Some(&*sock));
        let env = t.launch_env(None).unwrap();
        assert_eq!(env[0], ("SOCK".into(), sock.display().to_string()));
        assert_eq!(env[1], ("MEM".into(), "rw".into()));
        assert_eq!(Target::import_at(&t.export(), None).unwrap(), t);
        let old = Target::import_at(r#"{"name":"n","app":"/a","mod_dir":"/m"}"#, None).unwrap();
        assert!(old.bridge.is_none() && old.env.is_empty());
        assert!(!old.export().contains("bridge"));
    }

    #[test]
    fn a_launch_makes_the_bridge_folder() {
        let dir = scratch("bridge-folder");
        let run = dir.join("zootr");
        let t = Target {
            bridge: Some(run.join("control.sock")),
            env: vec!["SOCK={bridge}".into()],
            ..target("a", None)
        };
        t.launch_env(None).unwrap();
        assert!(run.is_dir());
        std::fs::remove_dir(&run).unwrap();
        t.harness_env().unwrap();
        assert!(run.is_dir());
    }

    #[test]
    fn the_harness_adds_its_lines_and_fills_or_drops_the_save() {
        let t = Target {
            env: vec!["FOCUS=1".into()],
            harness_env: vec!["SAVES={save}".into(), "FPS=30".into()],
            ..target("a", None)
        };
        assert!(t.names_save() && !target("b", None).names_save());
        let pair = |n: &str, v: &str| (n.to_string(), v.to_string());
        assert_eq!(t.launch_env(None).unwrap(), [pair("FOCUS", "1")]);
        let env = t.harness_env().unwrap();
        assert_eq!(
            with_save(&env, Some(Path::new("/run/save"))),
            [
                pair("FOCUS", "1"),
                pair("SAVES", "/run/save"),
                pair("FPS", "30"),
                pair(HARNESS.0, HARNESS.1)
            ]
        );
        assert_eq!(
            with_save(&env, None),
            [
                pair("FOCUS", "1"),
                pair("FPS", "30"),
                pair(HARNESS.0, HARNESS.1)
            ]
        );
        let back = Target::import_at(&t.export(), None).unwrap();
        assert_eq!(back.harness_env, t.harness_env);
    }

    #[test]
    fn a_target_takes_a_save_only_from_an_env_line() {
        let harness = Target {
            harness_env: vec!["SAVES={save}".into()],
            ..target("FakeHarness", None)
        };
        assert!(!harness.takes_save(), "the harness's lines aren't Play's");
        let t = Target {
            env: vec!["FOCUS=1".into(), "SAVES={save}".into()],
            ..target("FakeRun", None)
        };
        assert!(t.takes_save());
        let pair = |n: &str, v: &str| (n.to_string(), v.to_string());
        assert_eq!(
            t.launch_env(Some(Path::new("/runs/a/save"))).unwrap(),
            [pair("FOCUS", "1"), pair("SAVES", "/runs/a/save")]
        );
        assert_eq!(t.launch_env(None).unwrap(), [pair("FOCUS", "1")]);
    }

    #[test]
    fn env_needs_a_bridge_to_name_one_and_an_equals_sign() {
        let mut t = Target::import_at(
            r#"{"name":"n","app":"/a","mod_dir":"/m","env":["S={bridge}"]}"#,
            None,
        )
        .unwrap();
        assert!(
            t.launch_env(None)
                .unwrap_err()
                .to_string()
                .contains("{bridge}")
        );
        t.env = vec!["NOEQUALS".into()];
        assert!(
            t.launch_env(None)
                .unwrap_err()
                .to_string()
                .contains("NAME=VALUE")
        );
    }
}

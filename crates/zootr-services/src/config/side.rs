//! Which targets a program sees: the maintainer's games for the app, the
//! harness's for a developer's CLI and the play server. So an agent never
//! launches on or installs over her folders, and the app never lends a harness's.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, ensure};

use super::{Config, SAVE, SettingsFile, Target};

static HARNESS_SIDE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The app's: the games the maintainer plays, with their runs.
    Player,
    /// The play harness's: games of their own, on folders of their own.
    Harness,
}

impl Side {
    /// This program's side: the player's until [`Side::take`] says otherwise.
    pub fn now() -> Self {
        match HARNESS_SIDE.load(Ordering::Relaxed) {
            true => Self::Harness,
            false => Self::Player,
        }
    }

    /// Makes this the side every later [`Config::load`] sees.
    pub fn take(self) {
        HARNESS_SIDE.store(self == Self::Harness, Ordering::Relaxed);
    }
}

impl Target {
    pub fn on(&self, side: Side) -> bool {
        self.harness == (side == Side::Harness)
    }

    /// A harness target for this one's game: its app, args and build, with
    /// its mod, save and control file under `dir`. Its folders go in the
    /// launch env, since the settings file the app's Play writes (and a
    /// dock click reads) stays this target's; its own settings file is a
    /// copy under `dir` that only keeps install writing the cheat.
    pub fn harness_of(&self, dir: &Path) -> Result<Target> {
        ensure!(!self.harness, "{} is a harness target already", self.name);
        let save = (self.harness_env.iter())
            .filter_map(|l| l.split_once('='))
            .find(|(_, value)| value.contains(SAVE));
        let (key, _) = save.ok_or_else(|| {
            anyhow::anyhow!(
                "{} can't run on other folders: no harness line names {SAVE}",
                self.name
            )
        })?;
        let mod_dir = dir.join("mod");
        let save_dir = dir.join("save");
        let control = self.control.as_ref().map(|_| dir.join("ctl.txt"));
        let mut env = self.env.clone();
        if let Some(file) = &self.settings_file {
            env.extend(file.lines_for(&mod_dir, control.as_deref())?);
        }
        env.push(format!("{key}={}", save_dir.display()));
        Ok(Target {
            name: format!("{} harness", self.name),
            mod_dir,
            settings_file: (self.settings_file.as_ref()).map(|f| SettingsFile {
                file: dir.join("settings.txt"),
                lines: f.lines.clone(),
            }),
            save_dir: Some(save_dir),
            control,
            env,
            harness: true,
            ..self.clone()
        })
    }
}

/// Where `name`'s harness target keeps its folders: beside the config.
pub fn harness_dir(name: &str) -> Result<PathBuf> {
    let slug = super::socket_env::slug(name);
    Ok(zootr_game::platform::config_file()?
        .with_file_name("harness")
        .join(slug))
}

impl Config {
    /// Only `side`'s targets.
    pub(super) fn of_side(mut self, side: Side) -> Self {
        self.targets.retain(|t| t.on(side));
        self
    }

    /// Adds a harness target for the picked target's game
    /// ([`Target::harness_of`]), its folders made. Its name.
    pub fn add_harness() -> Result<String> {
        let from = Self::load_on(Side::Player)?.target()?;
        let target = from.harness_of(&harness_dir(&from.name)?)?;
        Self::edit(|config| {
            let there = config.targets.iter().any(|t| t.name == target.name);
            ensure!(!there, "{} is there already", target.name);
            for dir in [&target.mod_dir].into_iter().chain(&target.save_dir) {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("making {}", dir.display()))?;
            }
            let name = target.name.clone();
            config.targets.push(target);
            Ok(name)
        })
    }

    /// Hands the app's target `name` to the harness.
    pub fn mark_harness(name: &str) -> Result<()> {
        Self::edit_all(|all| {
            let game = crate::turn::playing(&all.turn);
            *all = std::mem::take(all).with_harness(&game, name)?;
            Ok(())
        })
    }

    /// This config, every game's targets in it, with `game`'s target `name`
    /// handed from the app to the harness.
    fn with_harness(self, game: &str, name: &str) -> Result<Self> {
        let mut own = self.clone().of_game(game).of_side(Side::Player);
        let target = (own.targets.iter_mut().find(|t| t.name == name))
            .with_context(|| format!("no target named {name} the app uses"))?;
        target.harness = true;
        Ok(own.with_others(self, game, Side::Player))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::target;
    use std::path::Path;

    fn both() -> Config {
        let harness = Target {
            harness: true,
            ..target("FakeHarness", None)
        };
        Config {
            targets: vec![target("FakeOwn", None), harness],
            ..Default::default()
        }
    }

    fn names(config: &Config) -> Vec<&str> {
        config.targets.iter().map(|t| t.name.as_str()).collect()
    }

    #[test]
    fn each_side_sees_only_its_own_targets() {
        assert_eq!(names(&both().of_side(Side::Player)), ["FakeOwn"]);
        assert_eq!(names(&both().of_side(Side::Harness)), ["FakeHarness"]);
    }

    #[test]
    fn a_harness_target_runs_the_same_game_on_folders_of_its_own() {
        let own = Target {
            settings_file: Some(SettingsFile {
                file: "/shared/env.txt".into(),
                lines: vec![
                    "ROMFS={romfs}".into(),
                    "CHEATS={cheats}".into(),
                    "IN={control}".into(),
                ],
            }),
            control: Some("/shared/ctl.txt".into()),
            harness_env: vec!["SAVES={save}".into(), "QUIET=1".into()],
            env: vec!["OWN=1".into()],
            ..target("FakeOwn", Some("/shared/save"))
        };
        let dir = Path::new("/h");
        let harness = own.harness_of(dir).unwrap();
        assert!(harness.harness && harness.on(Side::Harness));
        assert_eq!(
            (harness.app.clone(), harness.name.as_str()),
            (own.app.clone(), "FakeOwn harness")
        );
        assert_eq!(harness.save_dir.as_deref(), Some(Path::new("/h/save")));
        assert_eq!(harness.control.as_deref(), Some(Path::new("/h/ctl.txt")));
        let at = |key: &str, parts: &[&str]| {
            let path = parts.iter().fold(dir.to_path_buf(), |p, part| p.join(part));
            format!("{key}={}", path.display())
        };
        assert_eq!(
            harness.env,
            [
                "OWN=1".to_string(),
                at("ROMFS", &["mod", "romfs"]),
                at("CHEATS", &["mod", "cheats"]),
                at("IN", &["ctl.txt"]),
                at("SAVES", &["save"]),
            ]
        );
        let file = harness.settings_file.as_ref().unwrap();
        assert_eq!(file.file, Path::new("/h/settings.txt"));
        assert!(harness.reads_cheats());
        assert_eq!(harness.harness_env, own.harness_env);
        assert!(harness.harness_of(dir).is_err(), "a harness of a harness");
    }

    #[test]
    fn a_target_whose_harness_lines_name_no_save_has_no_harness() {
        let err = target("FakeOwn", None)
            .harness_of(Path::new("/h"))
            .unwrap_err();
        assert!(err.to_string().contains("no harness line"), "{err}");
    }

    #[test]
    fn handing_a_target_to_the_harness_keeps_the_ones_it_has() {
        let marked = both().with_harness("", "FakeOwn").unwrap();
        assert_eq!(names(&marked), ["FakeOwn", "FakeHarness"]);
        assert!(marked.targets.iter().all(|t| t.harness));
        assert!(both().with_harness("", "FakeHarness").is_err());
    }

    #[test]
    fn saving_one_side_keeps_the_other_sides_targets() {
        let mut harness = both().of_side(Side::Harness);
        harness.targets[0].env = vec!["FAKE=1".into()];
        let saved = harness.with_others(both(), "", Side::Harness);
        assert_eq!(names(&saved), ["FakeHarness", "FakeOwn"]);
        assert_eq!(saved.targets[0].env, ["FAKE=1"]);
    }
}

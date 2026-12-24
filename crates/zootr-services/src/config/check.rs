//! Check: whether a target's paths are there and usable, in plain words, and
//! whether a test setup's quest steps are the game's.

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use zootr_game::gamedata::GameData;
use zootr_ids::steps;

use super::detect::{built_in, is_program};
use super::rebuild::MANIFEST;
use super::{Config, Target};

/// How a finding reads: fine, a problem, or something to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum FindingMark {
    Pass,
    Warn,
    Info,
}

/// One test of [`Target::check`] and what it found, in one sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Finding {
    pub mark: FindingMark,
    pub text: String,
}

impl Finding {
    fn new(mark: FindingMark, text: impl Into<String>) -> Self {
        let text = text.into();
        Self { mark, text }
    }

    /// Pass with `pass` when `ok`, else Warn with `warn`.
    fn of(ok: bool, pass: impl Into<String>, warn: impl Into<String>) -> Self {
        match ok {
            true => Self::new(FindingMark::Pass, pass),
            false => Self::new(FindingMark::Warn, warn),
        }
    }
}

impl Config {
    /// Refuses a test setup whose quest step names a quest or step the game
    /// doesn't have, saying which. Setups already in `old` aren't read
    /// again, and without a game dump there is nothing to check against.
    pub fn check_steps(&self, old: &Config) -> Result<()> {
        self.check_steps_by(old, || GameData::load(&self.romfs()?))
    }

    /// [`Config::check_steps`] by the GameData `load` gives, loaded only
    /// when there's something to check.
    fn check_steps_by(&self, old: &Config, load: impl FnOnce() -> Result<GameData>) -> Result<()> {
        let tests = |c: &Config| {
            let saved = c.saved_tests.iter();
            let saved = saved.map(|(n, t)| (Some(n.clone()), t.clone()));
            std::iter::once((None, c.test.clone()))
                .chain(saved)
                .collect::<Vec<_>>()
        };
        let before = tests(old);
        let changed: Vec<_> = tests(self)
            .into_iter()
            .filter(|t| !t.1.progress.is_empty() && !before.contains(t))
            .collect();
        if changed.is_empty() || self.game.is_none() {
            return Ok(());
        }
        let gd = load()?;
        for (name, setup) in changed {
            steps::parse_all(&gd, &setup.progress).with_context(|| match name {
                Some(name) => format!("the saved setup {name}"),
                None => "the test setup".to_owned(),
            })?;
        }
        Ok(())
    }
}

impl Target {
    /// Every test of the target's setup, in order: the app, the mod folder,
    /// the save folder when set, the patch list for a game that builds the
    /// patch in, and how its playthroughs keep their saves.
    pub fn check(&self) -> Vec<Finding> {
        let mut found = vec![self.check_app(), self.check_mods()];
        let game = self.app.parent();
        if let Some(version) = game.and_then(built_in) {
            found.push(Finding::new(
                FindingMark::Warn,
                format!(
                    "The app is one build of the game: it won't start by itself, and the next build goes in another folder. Choose {} to start it through its builder",
                    version.display()
                ),
            ));
        }
        if let Some(save) = &self.save_dir {
            found.push(Finding::of(
                save.is_dir(),
                format!("Found the save folder at {}", save.display()),
                format!(
                    "No save folder at {}. Play once to make it, or clear the field",
                    save.display()
                ),
            ));
        }
        if self.rebuild.is_some() {
            let list = self.manifest().is_some_and(|m| m.is_file());
            found.push(Finding::of(
                list,
                format!("Found {MANIFEST} in the game folder"),
                format!("No {MANIFEST} in the game folder"),
            ));
        }
        found.push(Finding::new(
            FindingMark::Info,
            match self.takes_save() {
                true => "This target takes a save folder per playthrough",
                false => "Playthroughs here share one save folder, swapped in and out",
            },
        ));
        found
    }

    fn check_app(&self) -> Finding {
        let app = &self.app;
        if app.as_os_str().is_empty() || !app.exists() {
            return Finding::new(
                FindingMark::Warn,
                format!("Can't find the app at {}", app.display()),
            );
        }
        let bundle = app.is_dir() && app.extension().is_some_and(|e| e == "app");
        Finding::of(
            bundle || is_program(app),
            format!("Found the app at {}", app.display()),
            format!("{} isn't a program", app.display()),
        )
    }

    /// Makes and removes a file in the mod folder, or in the nearest folder
    /// above it that exists, since install makes the rest.
    fn check_mods(&self) -> Finding {
        Finding::of(
            writable(&self.mod_dir),
            "The mod folder can be written",
            "Can't write to the mod folder. Is the path right?",
        )
    }
}

/// Whether a file can be made in `dir`, or in its nearest existing folder.
fn writable(dir: &Path) -> bool {
    if !dir.is_absolute() {
        return false;
    }
    let Some(near) = dir.ancestors().find(|a| a.exists()) else {
        return false;
    };
    let probe = near.join(format!(".zootr-check-{}", std::process::id()));
    let made = near.is_dir() && std::fs::write(&probe, "").is_ok();
    made && std::fs::remove_file(&probe).is_ok()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::config::tests::{scratch, target};
    use crate::config::{Rebuild, TestSetup};

    /// A target in `dir` whose every path is there: a program, a mod
    /// folder that can be written, a save folder and a patch list.
    fn clean(dir: &Path) -> Target {
        let app = dir.join(if cfg!(unix) { "game" } else { "game.exe" });
        std::fs::write(&app, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::create_dir_all(dir.join("save")).unwrap();
        std::fs::write(dir.join(MANIFEST), "").unwrap();
        Target {
            app,
            mod_dir: dir.join("mods/zootr"),
            save_dir: Some(dir.join("save")),
            rebuild: Some(Rebuild::default()),
            ..target("FakeTarget", None)
        }
    }

    fn warnings(t: &Target) -> Vec<String> {
        (t.check().into_iter())
            .filter(|f| f.mark == FindingMark::Warn)
            .map(|f| f.text)
            .collect()
    }

    #[test]
    fn a_clean_target_passes_every_test() {
        let dir = scratch("check-clean");
        let t = clean(&dir);
        let found = t.check();
        let marks: Vec<_> = found.iter().map(|f| f.mark).collect();
        let pass = FindingMark::Pass;
        assert_eq!(
            marks,
            [pass, pass, pass, pass, FindingMark::Info],
            "{found:?}"
        );
        assert!(!dir.join("mods").exists(), "the check makes no folders");
        assert_eq!(std::fs::read_dir(&*dir).unwrap().count(), 3, "nor files");
    }

    #[test]
    fn a_missing_app_or_one_that_cant_run_warns() {
        let dir = scratch("check-app");
        let mut t = clean(&dir);
        t.app = dir.join("gone");
        let gone = format!("Can't find the app at {}", t.app.display());
        assert_eq!(warnings(&t), [gone]);
        t.app = dir.join(MANIFEST);
        let text = format!("{} isn't a program", t.app.display());
        assert_eq!(warnings(&t), [text]);
        t.app = dir.join("Fake.app");
        std::fs::create_dir_all(&t.app).unwrap();
        assert!(warnings(&t).is_empty(), "an app bundle runs");
    }

    #[test]
    fn a_game_in_its_builders_builds_folder_warns() {
        let root = scratch("check-built");
        let game = root.join("version/builds/0123abcd");
        std::fs::create_dir_all(&game).unwrap();
        let t = clean(&game);
        let warn = format!(
            "The app is one build of the game: it won't start by itself, and the next build goes in another folder. Choose {} to start it through its builder",
            root.join("version").display()
        );
        assert_eq!(warnings(&t), [warn]);
    }

    #[test]
    fn a_mod_folder_that_cant_be_written_warns() {
        let dir = scratch("check-mods");
        let mut t = Target {
            rebuild: None,
            ..clean(&dir)
        };
        let warn = "Can't write to the mod folder. Is the path right?";
        t.mod_dir = dir.join(MANIFEST).join("zootr");
        assert_eq!(warnings(&t), [warn], "under a file");
        t.mod_dir = PathBuf::from("mods/zootr");
        assert_eq!(warnings(&t), [warn], "a relative path");
        t.mod_dir = dir.join("save");
        assert!(warnings(&t).is_empty());
    }

    #[test]
    fn a_missing_save_folder_warns_and_none_skips_the_test() {
        let dir = scratch("check-save");
        let mut t = clean(&dir);
        t.save_dir = Some(dir.join("gone"));
        let text = format!(
            "No save folder at {}. Play once to make it, or clear the field",
            dir.join("gone").display()
        );
        assert_eq!(warnings(&t), [text]);
        t.save_dir = None;
        assert!(warnings(&t).is_empty());
        assert_eq!(t.check().len(), 4);
    }

    #[test]
    fn a_game_that_builds_the_patch_in_needs_its_patch_list() {
        let dir = scratch("check-list");
        let mut t = clean(&dir);
        std::fs::remove_file(dir.join(MANIFEST)).unwrap();
        assert_eq!(warnings(&t), ["No exefs_patches.txt in the game folder"]);
        t.rebuild = None;
        assert!(warnings(&t).is_empty(), "only a game that builds it in");
        assert_eq!(t.check().len(), 4);
    }

    #[test]
    fn the_save_path_says_how_playthroughs_keep_their_saves() {
        let dir = scratch("check-takes");
        let mut t = clean(&dir);
        let info = |t: &Target| t.check().pop().unwrap();
        assert_eq!(
            info(&t),
            Finding::new(
                FindingMark::Info,
                "Playthroughs here share one save folder, swapped in and out"
            )
        );
        t.env = vec!["SAVES={save}".into()];
        assert_eq!(
            info(&t),
            Finding::new(
                FindingMark::Info,
                "This target takes a save folder per playthrough"
            )
        );
    }

    #[test]
    fn a_changed_setup_with_a_bad_quest_step_is_refused_when_saved() {
        zootr_game::needs_names!();
        let setup = |line: &str| TestSetup {
            progress: vec![line.into()],
            ..Default::default()
        };
        let old = Config::default();
        let with = |test: TestSetup| Config {
            game: Some("fake.nup".into()),
            test,
            ..Default::default()
        };
        let check = |new: &Config, old: &Config| {
            new.check_steps_by(old, || {
                let steps = steps::saved("FakeQuest");
                Ok(GameData::default().with_enum(&steps, &["Step01", "Step02"]))
            })
        };
        let unread = |new: &Config, old: &Config| {
            new.check_steps_by(old, || panic!("nothing to check"))
                .unwrap()
        };
        let good = with(setup("FakeQuest=Step02"));
        check(&good, &old).unwrap();
        // Nothing to read, or nothing new: nothing is checked.
        unread(&good, &good);
        unread(&Config::default(), &old);
        let bad = with(setup("FakeQuest=Step99"));
        let err = format!("{:#}", check(&bad, &old).unwrap_err());
        assert!(
            err.contains("the test setup") && err.contains("Step99"),
            "{err}"
        );
        unread(&bad, &bad);
        let saved = Config {
            saved_tests: BTreeMap::from([("Card".into(), setup("Nope=Step02"))]),
            ..with(Default::default())
        };
        let err = format!("{:#}", check(&saved, &old).unwrap_err());
        assert!(
            err.contains("the saved setup Card") && err.contains("isn't a quest"),
            "{err}"
        );
    }
}

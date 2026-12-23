//! A config whose targets reach nothing outside one folder, for an app an
//! agent uses out of sight (`zootr app`).

use std::path::{Component, Path, PathBuf};

use zootr_game::doors;

use super::{Config, Target};

/// Where a path outside the folder goes in it, its own path kept below.
const ELSEWHERE: &str = "elsewhere";

impl Config {
    /// Points every target into `folder`, and forgets the turn queue and
    /// the other machines. A target's rebuild command goes: it runs as it's
    /// written, on whatever it names.
    pub fn keep_inside(&mut self, folder: &Path) {
        self.turn = Default::default();
        self.machines.clear();
        for target in &mut self.targets {
            target.map_paths(|p| inside(p, folder));
            target.rebuild = None;
        }
    }

    /// [`Config::keep_inside`], and an empty folder for each one a target
    /// has, so it reads as one set up right.
    pub(crate) fn move_inside(&mut self, folder: &Path) -> std::io::Result<()> {
        let folders = |t: &Target| {
            [
                Some(t.app.clone()),
                Some(t.mod_dir.clone()),
                t.save_dir.clone(),
            ]
        };
        for path in self.targets.iter().flat_map(folders).flatten() {
            if path.is_dir() {
                std::fs::create_dir_all(inside(&path, folder))?;
            }
        }
        self.keep_inside(folder);
        Ok(())
    }
}

fn inside(path: &Path, folder: &Path) -> PathBuf {
    if doors::is_inside(path, folder) {
        return path.to_owned();
    }
    let names = path
        .components()
        .filter(|c| matches!(c, Component::Normal(_)));
    folder.join(ELSEWHERE).join(names.collect::<PathBuf>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_target_reaches_outside_the_folder() {
        let folder = Path::new("/fake/own");
        let mut config: Config = serde_json::from_str(
            r#"{
                "game": "/fake/dump.nup",
                "turn": {"url": "fake-host:1"},
                "targets": [{
                    "name": "Fake",
                    "app": "/Applications/Fake.app",
                    "mod_dir": "/fake/own/../mods/zootr",
                    "save_dir": "/fake/saves",
                    "control": "/fake/control",
                    "bridge": "/fake/bridge.sock",
                    "settings_file": {"file": "/fake/settings.ini", "lines": ["KEY={romfs}"]},
                    "rebuild": {"command": ["/fake/rebuild"], "manifest": "/fake/patches.txt"}
                }]
            }"#,
        )
        .unwrap();
        config.keep_inside(folder);
        let target = &config.targets[0];
        assert_eq!(
            target.app,
            Path::new("/fake/own/elsewhere/Applications/Fake.app")
        );
        for path in target.paths() {
            assert!(doors::is_inside(path, folder), "{}", path.display());
        }
        assert!(target.rebuild.is_none());
        assert!(config.turn.is_unset());
        assert_eq!(config.game.as_deref(), Some(Path::new("/fake/dump.nup")));
        let once = config.clone();
        config.keep_inside(folder);
        assert_eq!(config.targets, once.targets, "a second time moves nothing");
    }
}

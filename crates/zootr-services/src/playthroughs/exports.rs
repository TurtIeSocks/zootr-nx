//! What a run's Share menu saves to a file: the mod it has installed, and
//! its spoiler.

use std::path::PathBuf;

use anyhow::{Result, ensure};

use super::playing::Holds;
use super::{Runs, find};
use crate::config::Config;
use crate::history::History;

impl Runs {
    /// The mod folder holding run `id`'s seed: its target's, once what's
    /// installed there is that seed in the run's looks. Another seed's
    /// mod, or none, is an error naming the run to play first.
    pub fn installed_mod(&self, config: &Config, history: &History, id: &str) -> Result<PathBuf> {
        let run = self.get(id)?;
        let target = find(config, &run.target)?;
        ensure!(
            self.holding(config, history, target) == Holds::Run(run.id.clone()),
            "{}'s seed isn't installed on {}: play {} first, then save it",
            run.name,
            target.name,
            run.name
        );
        Ok(target.mod_dir.clone())
    }

    /// Run `id`'s spoiler log, as its installed seed wrote it
    /// ([`Runs::installed_mod`]).
    pub fn spoiler(&self, config: &Config, history: &History, id: &str) -> Result<String> {
        let at = self
            .installed_mod(config, history, id)?
            .join(zootr_seed::generate::SPOILER);
        std::fs::read_to_string(&at).map_err(|e| anyhow::anyhow!("reading {}: {e}", at.display()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::config::Target;
    use crate::config::tests::target;
    use crate::playthroughs::Kind;
    use crate::playthroughs::stamp_of;
    use zootr_seed::generate::STAMP;

    /// A config with one target whose mod folder is under `dir`.
    fn config(dir: &Path) -> Config {
        Config {
            targets: vec![Target {
                mod_dir: dir.join("mods"),
                ..target("FakeTarget", None)
            }],
            ..Default::default()
        }
    }

    /// A run holding History's seed 7, and whether its mod is installed.
    fn run(dir: &Path, installed: bool) -> (Config, Runs, History, String) {
        let config = config(dir);
        let mut history = History::load_from(dir.join("history")).unwrap();
        let report = zootr_seed::generate::fixture::report(7);
        let seed = history
            .add(
                Default::default(),
                Default::default(),
                Default::default(),
                report,
            )
            .id;
        let mut runs = Runs::empty(&dir.join("playthroughs"));
        let id = (runs.create(&config, "FakeTarget", "FakeRun", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        runs.get_mut(&id).unwrap().seed = Some(seed.to_string());
        if installed {
            let mods = &config.targets[0].mod_dir;
            std::fs::create_dir_all(mods).unwrap();
            let key = format!(
                "fake build\n/fake/romfs\n{}",
                stamp_of(history.get(seed).unwrap())
            );
            std::fs::write(mods.join(STAMP), key).unwrap();
            std::fs::write(mods.join(zootr_seed::generate::SPOILER), "seed 7\n").unwrap();
        }
        (config, runs, history, id)
    }

    #[test]
    fn the_mod_and_spoiler_are_the_runs_once_its_seed_is_installed() {
        let dir = scratch::dir("zootr-runs-export");
        let (config, runs, history, id) = run(&dir, true);
        let mods = runs.installed_mod(&config, &history, &id).unwrap();
        assert_eq!(mods, config.targets[0].mod_dir);
        assert_eq!(runs.spoiler(&config, &history, &id).unwrap(), "seed 7\n");
    }

    #[test]
    fn another_seeds_mod_or_none_is_refused_naming_the_run() {
        let dir = scratch::dir("zootr-runs-export-not");
        let (config, runs, history, id) = run(&dir, false);
        let err = runs.installed_mod(&config, &history, &id).unwrap_err();
        assert!(err.to_string().contains("FakeRun"), "{err}");
        assert!(err.to_string().contains("isn't installed"), "{err}");
        assert!(runs.spoiler(&config, &history, &id).is_err());
    }
}

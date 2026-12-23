//! Test runs: a seed `zootr shuffle --hand` installs onto one of the
//! maintainer's games becomes a run she plays from the app.

use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::migrate::{adopted, taking};
use super::{Kind, Playthrough, Runs};
use crate::config::Config;
use crate::history::History;

impl Runs {
    /// A test run for History entry `seed`, just installed by the CLI: on
    /// the picked target, else the first of its game version, named and
    /// drafted as the seed was. An Archipelago seed's run keeps its `file`.
    /// None when no target takes it, or a run has it already.
    pub fn add_test(
        &mut self,
        config: &Config,
        history: &History,
        seed: u32,
        file: Option<&Path>,
    ) -> Result<Option<&Playthrough>> {
        let entry = history.get(seed)?;
        let Some(target) = taking(config, entry).next() else {
            return Ok(None);
        };
        if self.runs.iter().any(|r| r.seed_id() == Some(seed)) {
            return Ok(None);
        }
        let mut run = adopted(self, target, entry);
        run.test = true;
        if let Some(file) = file {
            run.kind = Kind::Ap { file: file.into() };
        }
        self.add(target, run).map(Some)
    }
}

/// The run for History entry `seed`, which `zootr shuffle --hand` just
/// installed onto one of the maintainer's games: a test run
/// ([`Runs::add_test`]), or the run that has it already. Refused on a
/// slot: runs are this machine's own.
pub fn hand_run(seed: u32, file: Option<&Path>) -> Result<String> {
    let config = Config::load()?;
    ensure!(
        crate::turn::slot(&config.turn).is_none(),
        "a slot's game has no runs: hand a seed over on this machine's own game"
    );
    let history = History::load()?;
    Runs::edit(|runs| {
        if let Some(run) = runs.add_test(&config, &history, seed, file)? {
            return Ok(run.id.clone());
        }
        (runs.runs.iter())
            .find(|r| r.seed_id() == Some(seed))
            .map(|r| r.id.clone())
            .context("no game the app plays takes this seed's build")
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::{Kind, Runs, State};
    use crate::config::tests::target;
    use crate::config::{Config, Target};
    use crate::history::{Entry, History, Label};
    use zootr_game::game::Release;
    use zootr_seed::generate::fixture::report;

    /// `FakeOld` on 1.0.0, picked, and `FakeNew` on 1.1.1.
    fn config() -> Config {
        let on = |name, release| Target {
            release: Some(release),
            ..target(name, None)
        };
        Config {
            targets: vec![on("FakeOld", Release::V100), on("FakeNew", Release::V111)],
            picked: Some("FakeOld".into()),
            ..Default::default()
        }
    }

    /// A seed for 1.1.1 named `name`, its id.
    fn seed(history: &mut History, name: &str) -> u32 {
        let mut report = report(3);
        report.written.release = Release::V111;
        let label = Label {
            name: name.into(),
            note: "a note".into(),
        };
        (history.add(Default::default(), Default::default(), label, report)).id
    }

    fn entry(history: &History, id: u32) -> &Entry {
        history.get(id).unwrap()
    }

    #[test]
    fn a_cli_install_makes_a_test_run_on_a_target_of_its_game_version() {
        let dir = scratch::dir("zootr-runs-tested");
        let config = config();
        let mut history = History::default();
        let mut runs = Runs::empty(&dir);
        let id = seed(&mut history, "FakeSeed");
        let run = (runs.add_test(&config, &history, id, None).unwrap())
            .unwrap()
            .clone();
        assert!(run.test);
        assert_eq!(
            (run.name.as_str(), run.note.as_str()),
            ("FakeSeed", "a note")
        );
        assert_eq!(run.target, "FakeNew", "the picked one is 1.0.0");
        assert_eq!((run.state(), run.seed_id()), (State::Ready, Some(id)));
        assert_eq!(run.draft.settings, entry(&history, id).settings);
        assert!(runs.save_dir(&run).is_dir());
        assert!(
            (runs.add_test(&config, &history, id, None).unwrap()).is_none(),
            "a run has it already"
        );
        assert_eq!(runs.runs.len(), 1);
    }

    #[test]
    fn an_archipelago_test_run_keeps_its_file_and_one_no_target_takes_is_none() {
        let dir = scratch::dir("zootr-runs-tested-ap");
        let config = config();
        let mut history = History::default();
        let mut runs = Runs::empty(&dir);
        let id = seed(&mut history, "");
        let file = Path::new("/fake/seed.apznx");
        let run = (runs.add_test(&config, &history, id, Some(file)).unwrap())
            .unwrap()
            .clone();
        assert_eq!(run.kind, Kind::Ap { file: file.into() });
        assert_eq!(run.name, "Playthrough 1");
        let only_old = Config {
            targets: vec![config.targets[0].clone()],
            ..config
        };
        let other = seed(&mut history, "");
        assert!((runs.add_test(&only_old, &history, other, None).unwrap()).is_none());
    }
}

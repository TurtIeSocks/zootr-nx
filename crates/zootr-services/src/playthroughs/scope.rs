//! Which draft a command reads: the 🌐 Global one or a run's.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::Runs;
use crate::config::{Config, Draft};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Scope {
    /// The config's draft, what Generate builds with.
    Global,
    /// The draft of the run with this id.
    Run(String),
}

impl Scope {
    /// The draft this scope names: `config`'s, or the run's in what `runs`
    /// loads, which only a run's scope calls.
    pub fn draft(&self, config: &Config, runs: impl FnOnce() -> Result<Runs>) -> Result<Draft> {
        match self {
            Scope::Global => Ok(config.draft.clone()),
            Scope::Run(id) => Ok(runs()?.get(id)?.draft.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::target;
    use crate::playthroughs::Kind;

    #[test]
    fn the_global_scope_reads_the_config_and_a_run_its_own() {
        let dir = scratch::dir("zootr-runs-scope");
        let config = Config {
            targets: vec![target("FakeTarget", None)],
            draft: Draft {
                no_randomizer_tab: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let global = Scope::Global.draft(&config, || panic!("no runs read"));
        assert_eq!(global.unwrap(), config.draft);
        let mut runs = Runs::empty(&dir);
        let id = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        runs.get_mut(&id).unwrap().draft = Draft::default();
        runs.save().unwrap();
        let run = Scope::Run(id).draft(&config, || Runs::load_from(&dir));
        assert_eq!(run.unwrap(), Draft::default());
        let none = Scope::Run("0".into()).draft(&config, || Runs::load_from(&dir));
        assert!(none.is_err());
    }
}

//! Which seed each game has installed: the machine's own, and each slot's.

use serde::{Deserialize, Serialize};

use super::{Entry, History, now};
use crate::config::Target;
use crate::generate::Report;
use anyhow::{Context, Result};

/// A game's installed seed, when it went in and which version of zootr-nx
/// installed it last, as [`History`] keeps them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Installed {
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

impl History {
    /// The installed seed of the game this shell plays.
    pub fn installed(&self) -> Installed {
        match &self.game {
            None => Installed {
                id: self.installed,
                at: self.installed_at,
                by: self.installed_by.clone(),
            },
            Some(g) => self.slots.get(g).cloned().unwrap_or_default(),
        }
    }

    /// Every game's installed seed, which trimming and deleting spare: its
    /// mod is still in place.
    pub(super) fn in_place(&self) -> impl Iterator<Item = u32> + '_ {
        let slots = self.slots.values().filter_map(|i| i.id);
        self.installed.into_iter().chain(slots)
    }

    /// The installed seed's id, an error when none is installed.
    fn installed_id(&self) -> Result<u32> {
        self.installed().id.context("no seed is installed")
    }

    /// The installed seed's entry, an error when none is installed.
    pub fn installed_entry(&self) -> Result<&Entry> {
        self.get(self.installed_id()?)
    }

    /// The installed seed's report, an error when none is installed.
    pub fn installed_report(&self) -> Result<Report> {
        self.report(self.installed_id()?)
    }

    /// Makes `id` the installed seed, or none for vanilla, installed by
    /// this version. Installing the seed already in keeps its time, so the
    /// saves played on it still count.
    pub fn install(&mut self, id: Option<u32>) {
        let was = self.installed();
        let at = if id == was.id {
            was.at
        } else {
            id.map(|_| now())
        };
        let by = id.map(|_| env!("CARGO_PKG_VERSION").to_owned());
        match self.game.clone() {
            None => (self.installed, self.installed_at, self.installed_by) = (id, at, by),
            Some(g) if id.is_none() => {
                self.slots.remove(&g);
            }
            Some(g) => {
                self.slots.insert(g, Installed { id, at, by });
            }
        }
    }

    /// What to warn when `target`'s mod folder holds another seed than the
    /// installed one, as when an install elsewhere wrote over it without
    /// telling this history. Names that seed when the history has it. A
    /// target running another build than the seed's was skipped by its
    /// install, so it keeps whatever it held.
    pub fn foreign_mod(&self, target: &Target) -> Option<String> {
        let installed = self.installed_entry().ok()?;
        if target.skips(installed.brief.release).is_some() {
            return None;
        }
        let spoiler =
            std::fs::read_to_string(target.mod_dir.join(crate::generate::SPOILER)).ok()?;
        let seed = Report::spoiler_seed(&spoiler)?;
        if seed == installed.brief.seed {
            return None;
        }
        let there = (self.entries.iter().rev())
            .find(|e| e.brief.seed == seed)
            .map_or("a seed from elsewhere".into(), Entry::called);
        Some(format!(
            "The mod folder holds {there}, not {}. Install it again before playing.",
            installed.called()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::Extras;
    use crate::history::Label;
    use crate::history::tests::report;
    use crate::settings::Settings;

    #[test]
    fn each_game_keeps_its_own_installed_seed() {
        let reload = |h: &History, game: Option<&str>| History {
            game: game.map(Into::into),
            ..History::parse(&serde_json::to_vec(h).unwrap()).unwrap()
        };
        let mut own = History::default();
        for seed in 1..=3 {
            own.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
        }
        own.install(Some(1));
        let mut two = reload(&own, Some("FakeHost-2"));
        assert_eq!(two.installed(), Installed::default());
        two.install(Some(2));
        assert_eq!(reload(&two, None).installed().id, Some(1));
        assert_eq!(reload(&two, Some("FakeHost-2")).installed().id, Some(2));
        assert_eq!(reload(&two, Some("FakeHost-3")).installed().id, None);
        // Every game's installed seed is spared, whichever game asks.
        let mut own = reload(&two, None);
        assert_eq!(own.remove(&[2]).unwrap(), 1, "kept, being installed");
        own.clear();
        assert_eq!(own.entries.iter().map(|e| e.id).collect::<Vec<_>>(), [1, 2]);
        // Taking a slot's seed off leaves the machine's own.
        two.install(None);
        assert_eq!(
            reload(&two, Some("FakeHost-2")).installed(),
            Installed::default()
        );
        assert_eq!(reload(&two, None).installed().id, Some(1));
        // A history from before slots: its one seed is the machine's own.
        let old = br#"{"installed": 3, "installed_at": 5, "entries": []}"#;
        let old = History::parse(old).unwrap();
        assert_eq!(
            old.installed(),
            Installed {
                id: Some(3),
                at: Some(5),
                by: None,
            }
        );
        let slot = History {
            game: Some("FakeHost-2".into()),
            ..old
        };
        assert_eq!(slot.installed(), Installed::default());
    }

    #[test]
    fn an_install_records_this_version_for_the_machine_and_each_slot() {
        let this = Some(env!("CARGO_PKG_VERSION").to_owned());
        let mut history = History {
            installed_by: Some("0.4.0".into()),
            ..History::default()
        };
        history.install(Some(1));
        assert_eq!(history.installed().by, this);
        let mut slot = History {
            game: Some("FakeHost-2".into()),
            ..History::default()
        };
        slot.install(Some(1));
        assert_eq!(slot.installed().by, this);
        slot.install(None);
        assert_eq!(slot.installed().by, None);
    }

    #[test]
    fn installing_another_seed_restarts_its_clock() {
        let mut history = History::default();
        history.install(Some(1));
        let earlier = history.installed_at.unwrap() - 100;
        history.installed_at = Some(earlier);
        // The same seed again keeps its saves.
        history.install(Some(1));
        assert_eq!(history.installed_at, Some(earlier));
        history.install(Some(2));
        assert!(history.installed_at.unwrap() > earlier);
        history.install(None);
        assert_eq!((history.installed, history.installed_at), (None, None));
        assert_eq!(history.installed_by, None);
        // A history from before the time was kept reads with none.
        let old: History = serde_json::from_str(r#"{"installed": 3, "entries": []}"#).unwrap();
        assert_eq!(old.installed_at, None);
    }

    #[test]
    fn a_mod_folder_holding_another_seed_is_named() {
        let mut history = History::default();
        let label = |name: &str| Label {
            name: name.into(),
            note: String::new(),
        };
        let ours = (history.add(Settings::new(), Extras::default(), label("Ice"), report(5))).id;
        history.add(
            Settings::new(),
            Extras::default(),
            label("Other"),
            report(9),
        );
        history.installed = Some(ours);
        let dir = scratch::dir("zootr-foreign");
        std::fs::create_dir_all(&dir).unwrap();
        let target = Target {
            mod_dir: dir.to_path_buf(),
            ..crate::config::tests::target("FakeTarget", None)
        };
        let spoiler = |seed: u64| {
            let text = report(seed).spoiler(&[]);
            std::fs::write(dir.join(crate::generate::SPOILER), text).unwrap();
        };
        spoiler(5);
        assert_eq!(
            history.foreign_mod(&target),
            None,
            "the installed seed's own"
        );
        spoiler(9);
        let warning = history.foreign_mod(&target).unwrap();
        assert!(
            warning.starts_with("The mod folder holds #2 \"Other\", not #1 \"Ice\""),
            "{warning}"
        );
        spoiler(3);
        assert!(
            history
                .foreign_mod(&target)
                .unwrap()
                .contains("a seed from elsewhere")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

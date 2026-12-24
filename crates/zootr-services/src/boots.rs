//! The games the play harness started, each in a folder of its own under
//! `boot/` beside the config: its save, and a record of what it played.
//! `zootr-live` writes them and the app lists them.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::Target;
use crate::history::{self, History};
use crate::playthroughs::stamp_of;
use zootr_seed::generate::stamped_seed;

/// The boots' folder's name.
pub const FOLDER: &str = "boot";

/// A boot's record, beside its save.
const RECORD: &str = "boot.json";

/// What a boot started.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// The History id of the seed in its target's mod. None for the game
    /// without one, or a seed History doesn't hold.
    pub seed: Option<u32>,
    /// Its target's name.
    pub target: String,
    /// The session that started it, empty outside one.
    pub session: String,
    /// The kept save it continued. None for a new file.
    pub from: Option<String>,
    /// Unix seconds.
    pub started: u32,
}

impl Record {
    /// A boot starting now on `target`, continuing kept save `from`. Its
    /// seed is the one `target`'s mod is stamped with, never the one
    /// `history` has installed: a harness target shares that with the
    /// player's own game.
    pub fn now(target: &Target, history: &History, from: Option<&str>) -> Self {
        let seed = stamped_seed(&target.mod_dir).and_then(|stamp| {
            let newest = history.entries.iter().rev().find(|e| stamp_of(e) == stamp);
            newest.map(|e| e.id)
        });
        Self {
            seed,
            target: target.name.clone(),
            session: crate::turn::session(),
            from: from.map(Into::into),
            started: history::now(),
        }
    }

    /// Writes it into the boot's folder `dir`.
    pub fn write(&self, dir: &Path) -> Result<()> {
        let path = dir.join(RECORD);
        std::fs::write(&path, serde_json::to_vec_pretty(self)?)
            .with_context(|| format!("writing {}", path.display()))
    }
}

/// A boot's folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Boot {
    /// The folder's name, `<time>-<save>`.
    pub id: String,
    /// The save it plays, or played.
    pub save: PathBuf,
    /// None for one from before boots kept it, or that can't be read.
    pub record: Option<Record>,
}

impl Boot {
    /// When it started, in Unix seconds: its record's word, else its
    /// folder's name, which leads with the local time.
    pub fn started(&self) -> Option<u32> {
        if let Some(record) = &self.record {
            return Some(record.started);
        }
        let time = self.id.get(.."2026-01-01-000000".len())?;
        let at = jiff::civil::DateTime::strptime("%Y-%m-%d-%H%M%S", time).ok()?;
        let at = at.to_zoned_datetime(jiff::tz::TimeZone::system()).ok()?;
        u32::try_from(at.timestamp().as_second()).ok()
    }
}

/// Every boot kept, newest first.
pub fn list() -> Result<Vec<Boot>> {
    list_in(&zootr_game::platform::config_file()?.with_file_name(FOLDER))
}

/// Boot `id`. Refused unless [`list`] gives it, so an id from outside
/// can't name any other folder.
pub fn get(id: &str) -> Result<Boot> {
    named(list()?, id)
}

/// [`get`], out of `boots`.
fn named(boots: Vec<Boot>, id: &str) -> Result<Boot> {
    (boots.into_iter().find(|b| b.id == id)).with_context(|| format!("no agent run {id:?} here"))
}

/// [`list`], of the boots' folder `dir`.
fn list_in(dir: &Path) -> Result<Vec<Boot>> {
    let folders = match std::fs::read_dir(dir) {
        Ok(folders) => folders,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e).with_context(|| format!("reading {}", dir.display())),
    };
    let mut boots: Vec<Boot> = folders
        .filter_map(|e| {
            let e = e.ok()?;
            let save = e.path().join("save");
            save.is_dir().then(|| Boot {
                id: e.file_name().to_string_lossy().into_owned(),
                record: (std::fs::read(e.path().join(RECORD)).ok())
                    .and_then(|b| serde_json::from_slice(&b).ok()),
                save,
            })
        })
        .collect();
    boots.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(boots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::target;
    use crate::history::Label;
    use zootr_ids::settings::Settings;
    use zootr_seed::generate::fixture::report;
    use zootr_seed::generate::{Extras, STAMP, seed_key};

    /// Seeds 11 and 22 in History, the second one installed.
    fn history() -> History {
        let mut history = History::default();
        for seed in [11, 22] {
            let (settings, extras) = (Settings::new(), Extras::default());
            history.add(settings, extras, Label::default(), report(seed));
        }
        history.install(Some(2));
        history
    }

    #[test]
    fn a_boot_records_the_seed_in_its_own_mod_not_the_one_installed() {
        let dir = scratch::dir("zootr-boots-seed");
        std::fs::create_dir_all(&dir).unwrap();
        let on = Target {
            mod_dir: dir.to_path_buf(),
            ..target("FakeSlot", None)
        };
        let history = history();
        assert_eq!(Record::now(&on, &history, None).seed, None, "no stamp");
        let stamp = |seed| {
            let key = seed_key(seed, &Settings::new(), &Extras::default());
            std::fs::write(dir.join(STAMP), key).unwrap();
        };
        stamp(11);
        let record = Record::now(&on, &history, Some("fake-deck"));
        assert_eq!(record.seed, Some(1));
        assert_eq!(record.target, "FakeSlot");
        assert_eq!(record.from.as_deref(), Some("fake-deck"));
        stamp(33);
        let unknown = Record::now(&on, &history, None);
        assert_eq!(unknown.seed, None, "not in History");
    }

    #[test]
    fn boots_list_newest_first_with_or_without_a_record() {
        let dir = scratch::dir("zootr-boots-list");
        assert_eq!(list_in(&dir.join("none")).unwrap(), [], "no folder yet");
        let (old, new) = ("2026-01-01-000000-new", "2026-01-02-000000-new");
        for id in [old, new] {
            std::fs::create_dir_all(dir.join(id).join("save")).unwrap();
        }
        std::fs::create_dir_all(dir.join("not-a-boot")).unwrap();
        let record = Record::now(&target("FakeSlot", None), &History::default(), None);
        record.write(&dir.join(new)).unwrap();
        let boots = list_in(&dir).unwrap();
        let ids: Vec<_> = boots.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, [new, old]);
        assert_eq!(boots[0].record, Some(record));
        assert_eq!(boots[1].record, None);
        assert_eq!(boots[1].save, dir.join(old).join("save"));
        let at = jiff::civil::date(2026, 1, 1).at(0, 0, 0, 0);
        let at = at.to_zoned_datetime(jiff::tz::TimeZone::system()).unwrap();
        let at = at.timestamp().as_second() as u32;
        assert_eq!(boots[1].started(), Some(at), "by its folder's name");
        assert_eq!(
            boots[0].started(),
            boots[0].record.as_ref().map(|r| r.started)
        );
        assert_eq!(named(boots.clone(), old).unwrap(), boots[1]);
        let paths = ["not-a-boot", "../boots", ".", ""].map(String::from);
        for path in paths.into_iter().chain([format!("{old}/save")]) {
            assert!(named(boots.clone(), &path).is_err(), "{path:?}");
        }
    }
}

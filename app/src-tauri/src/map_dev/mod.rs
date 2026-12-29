//! The map's dev mode's logic (logic layout spec, phase 2): read from the
//! checkout's data folder on disk, [`LOGIC_DIR`], or the copy built in
//! where there's none, again each time the map asks. A file that doesn't
//! load keeps the last good logic and says where it broke. Each check's
//! card is its waterfall, plus what the solver's code adds and the item
//! sets that get it, for the installed seed's settings, and its open and
//! override buttons write and open the files on disk.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, ensure};
use ounce_romfs::Romfs;
use serde::Serialize;
use specta::Type;
use zootr_logic::logic::added::Added;
use zootr_logic::rules::LOGIC_DIR;
use zootr_logic::rules::kept::{Kept, Loaded, LogicError, Now};
use zootr_logic::rules::rooms::write;
use zootr_logic::rules::waterfall::{self, At, Rule, Waterfall};
use zootr_seed::bare::Bare;
use zootr_seed::summed::{Checks, DevSets, Seed, SeedLabel, Summed};
use zootr_services::config::Config;
use zootr_services::history::History;

use crate::{Res, blocking, editor, held};

pub(crate) mod clear;
pub(crate) mod cut;
pub(crate) mod draw;
pub(crate) mod fetch_drafts;
pub(crate) mod join;
pub(crate) mod link_drafts;
pub(crate) mod outline;
pub(crate) mod parts;
pub(crate) mod rooms;
pub(crate) mod shortcuts;
pub(crate) mod signs;
pub(crate) mod undo;
pub(crate) mod watch;

/// The logic dev mode draws from.
#[derive(Serialize, Type)]
pub(crate) struct DevLogic {
    /// Read from the checkout on disk, whose files open and take
    /// overrides. Without one, the copy built in.
    disk: bool,
    /// Why the files on disk don't load now: the map keeps the last good.
    error: Option<LogicError>,
    /// Each check's rule's source, by hash. One left out has none.
    rules: BTreeMap<String, Rule>,
    /// Up by one each time new logic loads, so a card reads again.
    version: u32,
}

/// What a card's game and sets were read for: the dump and the installed
/// seed's id.
type SeedKey = (PathBuf, Option<u32>);

/// What a card's sets were searched for: a version of the logic, and a
/// seed.
type SumKey = (u32, SeedKey);

/// What a card's places were read for: a version of the logic, and the
/// dump.
type BareKey = (u32, PathBuf);

#[derive(Default)]
pub(crate) struct DevLogics {
    /// The dump is open, so the rules' game names are known.
    named: AtomicBool,
    kept: Kept,
    game: Mutex<Option<(PathBuf, Arc<Checks>)>>,
    seed: Mutex<Option<(SeedKey, Arc<Seed>)>>,
    /// The sets, for a version of the logic and a seed.
    summed: Mutex<Option<(SumKey, Arc<Summed>)>>,
    /// Where each check stands, for a version of the logic and a dump.
    bare: Mutex<Option<(BareKey, Arc<Bare>)>>,
}

/// The checkout's data folder, when this build was made in one that's
/// still there.
fn on_disk() -> Option<PathBuf> {
    let dir = Path::new(LOGIC_DIR);
    dir.is_dir().then(|| dir.to_path_buf())
}

impl DevLogics {
    /// The logic as the checkout's files have it now, else built in: what
    /// a bench seed deals with.
    pub(crate) fn book(&self) -> anyhow::Result<Arc<Loaded>> {
        Ok(self.refresh()?.good)
    }

    /// The logic, read again from disk if its files changed, the last
    /// good kept when they don't load.
    fn refresh(&self) -> anyhow::Result<Now> {
        // The rules name game things the dump names.
        if !self.named.load(Ordering::Relaxed) {
            Config::load()?.romfs()?;
            self.named.store(true, Ordering::Relaxed);
        }
        self.kept.read(on_disk().as_deref())
    }

    /// The logic last read, reading it if it never was, and its version.
    fn logic(&self) -> anyhow::Result<(Arc<Loaded>, u32)> {
        if let Some(last) = self.kept.last() {
            return Ok(last);
        }
        let now = self.refresh()?;
        Ok((now.good, now.version))
    }

    /// History seed `id`'s game, the open run's, or every shuffle on with
    /// none, and what it was read for.
    fn seed(&self, id: Option<u32>) -> anyhow::Result<(SeedKey, Arc<Seed>)> {
        let config = Config::load()?;
        let dump = config.chosen_dump()?.to_owned();
        let key = (dump, id);
        let seed = held(&self.seed, key.clone(), || seed(&config.romfs()?, id))?;
        Ok((key, seed))
    }

    /// The sets for the logic now and seed `id`, searched the first time
    /// either is asked.
    fn summed(&self, id: Option<u32>) -> anyhow::Result<Arc<Summed>> {
        let (logic, version) = self.logic()?;
        let (seed_key, seed) = self.seed(id)?;
        held(&self.summed, (version, seed_key), || {
            Summed::new(&Config::load()?.romfs()?, &logic.book, &seed)
        })
    }

    fn game(&self) -> anyhow::Result<Arc<Checks>> {
        let config = Config::load()?;
        let dump = config.chosen_dump()?.to_owned();
        held(&self.game, dump, || Checks::read(&config.romfs()?))
    }

    /// The world of the logic now with every shuffle on: where a card's
    /// check stands, so which part's keys it asks.
    fn bare(&self) -> anyhow::Result<Arc<Bare>> {
        let (logic, version) = self.logic()?;
        let config = Config::load()?;
        let dump = config.chosen_dump()?.to_owned();
        held(&self.bare, (version, dump), || {
            Bare::build(&config.romfs()?, &logic.book)
        })
    }
}

/// One thing the solver's code adds to a check.
#[derive(Serialize, Type)]
pub(crate) struct AddedLine {
    what: String,
    /// The rule word it adds, when it's one.
    word: Option<String>,
    /// The function that works it out.
    code: String,
    /// What it asks, resolved.
    needs: String,
    /// Where the solver asks for it, under the checkout.
    at: At,
}

impl From<Added> for AddedLine {
    fn from(a: Added) -> Self {
        Self {
            what: a.what.to_owned(),
            word: a.word,
            code: a.code.to_owned(),
            needs: a.need.to_string(),
            at: At {
                path: a.file.to_owned(),
                line: a.line,
            },
        }
    }
}

/// A check's card in dev mode.
#[derive(Serialize, Type)]
pub(crate) struct DevCard {
    fall: Waterfall,
    /// What the solver's code adds, for the run's seed's settings.
    added: Vec<AddedLine>,
    /// The seed `added` is for. None for every shuffle on.
    seed: Option<SeedLabel>,
    /// Why `added` couldn't be read, like no game dump.
    added_error: Option<String>,
    /// Files open and take overrides: the logic is the checkout's.
    disk: bool,
}

/// History seed `id`'s game, or with none a game with every shuffle on.
fn seed(romfs: &Romfs, id: Option<u32>) -> anyhow::Result<Seed> {
    let Some(id) = id else {
        return Seed::every();
    };
    let history = History::load()?;
    let entry = history.get(id)?;
    let label = SeedLabel {
        id,
        name: entry.label.name.clone(),
    };
    let report = history.report(id)?;
    Seed::known(romfs, label, &entry.settings, &entry.extras, report)
}

fn card(logics: &DevLogics, hash: u64, seed_id: Option<u32>) -> anyhow::Result<DevCard> {
    let (logic, _) = logics.logic()?;
    let fall = waterfall::waterfall(&logic.book, &logic.marks, hash);
    let mut seed = None;
    let added = logics.game().and_then(|game| {
        let (_, game_of) = logics.seed(seed_id)?;
        seed = game_of.label.clone();
        let ctx = game_of.new_game.ctx();
        let added = game.added(&*logics.bare()?, &logic.book, &ctx, hash)?;
        Ok(added.into_iter().map(AddedLine::from).collect())
    });
    let (added, added_error) = match added {
        Ok(added) => (added, None),
        Err(e) => (vec![], Some(format!("{e:#}"))),
    };
    Ok(DevCard {
        fall,
        added,
        seed,
        added_error,
        disk: on_disk().is_some(),
    })
}

/// `path` under `root`, refused if it climbs out.
fn under(root: &Path, path: &str) -> anyhow::Result<PathBuf> {
    let rel = Path::new(path);
    ensure!(
        rel.components().all(|c| matches!(c, Component::Normal(_))),
        "{path} isn't a path under the checkout"
    );
    Ok(root.join(rel))
}

/// The checkout's data folder, refused without one.
fn checkout() -> anyhow::Result<PathBuf> {
    on_disk().context("This build has no checkout on disk to open or write")
}

/// The logic dev mode draws, read again from the checkout on disk if its
/// files changed since. A file that doesn't load keeps the last good.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_logic(app: tauri::AppHandle) -> Res<DevLogic> {
    use tauri::Manager;
    blocking(move || {
        let now = app.state::<DevLogics>().refresh()?;
        Ok(DevLogic {
            disk: on_disk().is_some(),
            error: now.error,
            rules: now.good.rules.clone(),
            version: now.version,
        })
    })
    .await
}

/// Check `hash`'s card: its waterfall and what the code adds on History
/// seed `seed`, the open run's.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_check_card(
    app: tauri::AppHandle,
    hash: String,
    seed: Option<u32>,
) -> Res<DevCard> {
    use tauri::Manager;
    blocking(move || {
        let hash = crate::check_hash(&hash)?;
        card(&app.state::<DevLogics>(), hash, seed)
    })
    .await
}

/// Check `hash`'s item sets, and whether History seed `seed`, the open
/// run's, has it in logic. The first card for new logic or a new seed
/// searches the world.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_check_sets(
    app: tauri::AppHandle,
    hash: String,
    seed: Option<u32>,
) -> Res<DevSets> {
    use tauri::Manager;
    blocking(move || {
        let hash = crate::check_hash(&hash)?;
        Ok(app.state::<DevLogics>().summed(seed)?.of(hash))
    })
    .await
}

/// Opens a file of the checkout at `line` with the editor command: a data
/// file by its path under the data folder, or with `code` the solver's
/// source by its path under the checkout.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_open(path: String, line: u32, code: bool) -> Res<()> {
    blocking(move || {
        let data = checkout()?;
        let root = match code {
            true => data.join("../../.."),
            false => data,
        };
        let file = under(&root, &path)?;
        editor::open(&Config::load()?.editor, &file, line)
    })
    .await
}

/// Writes an entry of yours over check `hash`'s derived one at room leaf
/// `leaf`, its needs filled in, then opens it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_override_check(hash: String, leaf: String) -> Res<()> {
    blocking(move || {
        let hash = crate::check_hash(&hash)?;
        let (file, line) = write::override_check(&checkout()?, &leaf, hash)?;
        editor::open(&Config::load()?.editor, &file, line)
    })
    .await
}

/// Writes an entry of yours over a derived room link of room leaf `leaf`,
/// its needs filled in, then opens it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_override_link(
    leaf: String,
    from: String,
    to: u32,
    to_part: String,
    via: String,
) -> Res<()> {
    blocking(move || {
        let link = draw::DevLinkAt {
            leaf,
            from,
            to,
            to_part,
            via,
        };
        let at = link.at()?;
        let (file, line) =
            write::override_link(&checkout()?, at.leaf, at.from, at.to, at.to_part, at.via)?;
        editor::open(&Config::load()?.editor, &file, line)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_cant_climb_out_of_the_checkout() {
        let root = Path::new("/checkout");
        assert_eq!(
            under(root, "areas/a/checks.toml").unwrap(),
            root.join("areas/a/checks.toml")
        );
        assert!(under(root, "../secret.toml").is_err());
        assert!(under(root, "/etc/hosts").is_err());
    }
}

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
use serde::Serialize;
use specta::Type;
use zootr::checks::ItemCheck;
use zootr::config::Config;
use zootr::impossible::{self, Mark};
use zootr::rules::rooms::write;
use zootr::rules::waterfall::{self, At, Rule, Waterfall};
use zootr::rules::{Book, Ctx, LOGIC_DIR, data};
use zootr::shops;

use crate::{Res, blocking, editor, romfs};

pub(crate) mod draw;
pub(crate) mod outline;
pub(crate) mod parts;
pub(crate) mod rooms;
pub(crate) mod shortcuts;
mod summed;
use summed::{DevSets, Seed, SeedLabel, Summed};

/// Why the logic on disk doesn't load, and where.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct LogicError {
    /// The file, under the data folder, when the error names one.
    path: Option<String>,
    line: Option<u32>,
    message: String,
}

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

/// Logic that loaded.
pub(crate) struct Loaded {
    book: Book,
    marks: BTreeMap<u64, Mark>,
    rules: BTreeMap<String, Rule>,
}

#[derive(Default)]
struct Held {
    /// The files last read, to read the logic again only when they change.
    files: Option<Vec<(String, String)>>,
    good: Option<Arc<Loaded>>,
    error: Option<LogicError>,
    version: u32,
}

/// What a card reads of the game: every check, and the shops' slots.
struct Game {
    checks: Vec<ItemCheck>,
    slots: Vec<shops::Slot>,
}

/// What a card's game and sets were read for: the dump and the installed
/// seed's id.
type SeedKey = (PathBuf, Option<u32>);

/// What a card's sets were searched for: a version of the logic, and a
/// seed.
type SumKey = (u32, SeedKey);

#[derive(Default)]
pub(crate) struct DevLogics {
    /// The dump is open, so the rules' game names are known.
    named: AtomicBool,
    held: Mutex<Held>,
    game: Mutex<Option<(PathBuf, Arc<Game>)>>,
    seed: Mutex<Option<(SeedKey, Arc<Seed>)>>,
    /// The sets, for a version of the logic and a seed.
    summed: Mutex<Option<(SumKey, Arc<Summed>)>>,
}

/// The checkout's data folder, when this build was made in one that's
/// still there.
fn on_disk() -> Option<PathBuf> {
    let dir = Path::new(LOGIC_DIR);
    dir.is_dir().then(|| dir.to_path_buf())
}

/// The built-in data, as [`data::read`] gives a folder's.
fn built_in() -> Vec<(String, String)> {
    (data::BUILT_IN.iter())
        .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
        .collect()
}

fn load(files: &[(String, String)]) -> anyhow::Result<Loaded> {
    let pairs = data::pairs(files);
    let book = Book::from_tree(&pairs)?;
    let marks = impossible::marks(&pairs)?;
    let rules = (waterfall::rules(&book, &marks).into_iter())
        .map(|(h, r)| (h.to_string(), r))
        .collect();
    Ok(Loaded { book, marks, rules })
}

/// Why `files` don't load, at the file and line the error names: a file
/// that isn't TOML, else the first `path:line` of theirs the error says.
fn located(e: &anyhow::Error, files: &[(String, String)]) -> LogicError {
    if let Some((at, why)) = data::unparsed(&data::pairs(files)) {
        return LogicError {
            path: Some(at.path),
            line: Some(at.line),
            message: why,
        };
    }
    let message = format!("{e:#}");
    let (path, line) = named(&message, |p| files.iter().any(|(f, _)| f == p));
    LogicError {
        path,
        line,
        message,
    }
}

/// The first data file `message` names that `known` knows, and the line
/// after it (`path:line`) if it gives one.
fn named(message: &str, known: impl Fn(&str) -> bool) -> (Option<String>, Option<u32>) {
    let pathy = |c: char| c.is_ascii_alphanumeric() || "-_./".contains(c);
    for (end, _) in message.match_indices(".toml") {
        let end = end + ".toml".len();
        let start = message[..end]
            .rfind(|c: char| !pathy(c))
            .map_or(0, |i| i + 1);
        let mut path = &message[start..end];
        // The book's own context says `logic/<path>`.
        if !known(path) {
            path = path.strip_prefix("logic/").unwrap_or(path);
        }
        if !known(path) {
            continue;
        }
        let digits: String = (message[end..].strip_prefix(':').unwrap_or_default().chars())
            .take_while(char::is_ascii_digit)
            .collect();
        return (Some(path.to_owned()), digits.parse().ok());
    }
    (None, None)
}

impl Loaded {
    pub(crate) fn book(&self) -> &Book {
        &self.book
    }
}

impl DevLogics {
    /// The logic as the checkout's files have it now, else built in: what
    /// a bench seed deals with.
    pub(crate) fn book(&self) -> anyhow::Result<Arc<Loaded>> {
        Ok(self.refresh()?.0)
    }

    /// The logic, read again from disk if its files changed, the last
    /// good kept when they don't load.
    fn refresh(&self) -> anyhow::Result<(Arc<Loaded>, DevLogic)> {
        // The rules name game things the dump names.
        if !self.named.load(Ordering::Relaxed) {
            romfs(&Config::load()?)?;
            self.named.store(true, Ordering::Relaxed);
        }
        let disk = on_disk();
        let read = match &disk {
            Some(dir) => data::read(dir),
            None => Ok(built_in()),
        };
        self.take(read, disk.is_some())
    }

    /// The logic from the files just `read`, from disk or not.
    fn take(
        &self,
        read: anyhow::Result<Vec<(String, String)>>,
        disk: bool,
    ) -> anyhow::Result<(Arc<Loaded>, DevLogic)> {
        let mut held = self.held.lock().unwrap();
        match read {
            Ok(files) if held.files.as_ref() != Some(&files) => {
                match load(&files) {
                    Ok(loaded) => {
                        held.good = Some(Arc::new(loaded));
                        held.error = None;
                        held.version += 1;
                    }
                    Err(e) => held.error = Some(located(&e, &files)),
                }
                held.files = Some(files);
            }
            Ok(_) => {}
            Err(e) => {
                held.error = Some(LogicError {
                    path: None,
                    line: None,
                    message: format!("{e:#}"),
                })
            }
        }
        // Broken from the first read: the built-in copy, until it loads.
        if held.good.is_none() {
            held.good = Some(Arc::new(load(&built_in())?));
            held.version += 1;
        }
        let good = held.good.clone().context("no logic")?;
        let logic = DevLogic {
            disk,
            error: held.error.clone(),
            rules: good.rules.clone(),
            version: held.version,
        };
        Ok((good, logic))
    }

    /// The logic last read, reading it if it never was, and its version.
    fn logic(&self) -> anyhow::Result<(Arc<Loaded>, u32)> {
        {
            let held = self.held.lock().unwrap();
            if let Some(good) = held.good.clone() {
                return Ok((good, held.version));
            }
        }
        let (good, logic) = self.refresh()?;
        Ok((good, logic.version))
    }

    /// History seed `id`'s game, the open run's, or every shuffle on with
    /// none, and what it was read for.
    fn seed(&self, id: Option<u32>) -> anyhow::Result<(SeedKey, Arc<Seed>)> {
        let config = Config::load()?;
        let dump = config.game.clone().context("Set the game dump first")?;
        let key = (dump, id);
        let mut slot = self.seed.lock().unwrap();
        if let Some((had, seed)) = slot.as_ref()
            && *had == key
        {
            return Ok((key, seed.clone()));
        }
        let seed = Arc::new(summed::seed(&romfs(&config)?, id)?);
        *slot = Some((key.clone(), seed.clone()));
        Ok((key, seed))
    }

    /// The sets for the logic now and seed `id`, searched the first time
    /// either is asked.
    fn summed(&self, id: Option<u32>) -> anyhow::Result<Arc<Summed>> {
        let (logic, version) = self.logic()?;
        let (seed_key, seed) = self.seed(id)?;
        let key = (version, seed_key);
        let mut slot = self.summed.lock().unwrap();
        if let Some((had, summed)) = slot.as_ref()
            && *had == key
        {
            return Ok(summed.clone());
        }
        let romfs = romfs(&Config::load()?)?;
        let summed = Arc::new(summed::summed(&romfs, &logic.book, &seed)?);
        *slot = Some((key, summed.clone()));
        Ok(summed)
    }

    fn game(&self) -> anyhow::Result<Arc<Game>> {
        let config = Config::load()?;
        let dump = config.game.clone().context("Set the game dump first")?;
        let mut slot = self.game.lock().unwrap();
        if let Some((had, game)) = slot.as_ref()
            && *had == dump
        {
            return Ok(game.clone());
        }
        let game = Arc::new(Game::read(&romfs(&config)?)?);
        *slot = Some((dump, game.clone()));
        Ok(game)
    }
}

impl Game {
    /// Every check, dealt with every shuffle on or not, so a check no seed
    /// deals still has a card.
    fn read(romfs: &ounce_romfs::Romfs) -> anyhow::Result<Self> {
        let every = zootr::start_edits::new_game(&zootr::settings::every_shuffle())?;
        let checks = (zootr::holders::roster::dealt(romfs, &every)?.into_iter())
            .chain(zootr::holders::roster::all(romfs)?)
            .collect();
        Ok(Self {
            checks,
            slots: shops::slots(romfs)?,
        })
    }

    /// What the solver's code adds to check `hash` for `ctx`'s game, dealt
    /// in it or not.
    fn added(&self, book: &Book, ctx: &Ctx, hash: u64) -> anyhow::Result<Vec<AddedLine>> {
        let check = (self.checks.iter())
            .find(|c| c.hash == hash)
            .with_context(|| format!("{hash} isn't a check of the dump's"))?;
        let added = zootr::logic::added::of(book, ctx, check, &self.slots)?;
        Ok(added
            .into_iter()
            .map(|a| AddedLine {
                what: a.what.to_owned(),
                word: a.word,
                code: a.code.to_owned(),
                needs: a.need.to_string(),
                at: At {
                    path: a.file.to_owned(),
                    line: a.line,
                },
            })
            .collect())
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

fn card(logics: &DevLogics, hash: u64, seed_id: Option<u32>) -> anyhow::Result<DevCard> {
    let (logic, _) = logics.logic()?;
    let fall = waterfall::waterfall(&logic.book, &logic.marks, hash);
    let mut seed = None;
    let added = logics.game().and_then(|game| {
        let (_, game_of) = logics.seed(seed_id)?;
        seed = game_of.label.clone();
        game.added(&logic.book, &game_of.new_game.ctx(), hash)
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
    blocking(move || Ok(app.state::<DevLogics>().refresh()?.1)).await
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
        let hash: u64 = hash
            .parse()
            .with_context(|| format!("{hash} isn't a check"))?;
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
        let hash: u64 = hash
            .parse()
            .with_context(|| format!("{hash} isn't a check"))?;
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
        let hash: u64 = hash
            .parse()
            .with_context(|| format!("{hash} isn't a check"))?;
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
        let (from, to_part, via) = rooms::link_key(&from, &to_part, &via)?;
        let (file, line) = write::override_link(&checkout()?, &leaf, from, to, to_part, via)?;
        editor::open(&Config::load()?.editor, &file, line)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr::settings::NewGame;

    fn files() -> Vec<(String, String)> {
        vec![
            ("areas/fake-hill/checks.toml".into(), "x = 1\n".into()),
            ("areas/fake-hill/links.toml".into(), "y = 2\n".into()),
        ]
    }

    #[test]
    fn an_error_names_its_file_and_line() {
        let known = |p: &str| files().iter().any(|(f, _)| f == p);
        let got = named(
            "logic/areas/fake-hill/links.toml: areas/fake-hill/checks.toml:12: check 1 of yours matches nothing",
            known,
        );
        assert_eq!(got, (Some("areas/fake-hill/links.toml".into()), None));
        let got = named("areas/fake-hill/checks.toml:12: check 1", known);
        assert_eq!(got, (Some("areas/fake-hill/checks.toml".into()), Some(12)));
        assert_eq!(named("areas/other.toml:3: x", known), (None, None));
    }

    #[test]
    fn a_file_that_isnt_toml_is_where_it_breaks() {
        let mut files = files();
        files[1].1 = "y = 2\n[[link\n".into();
        let got = located(&anyhow::anyhow!("whatever the book said"), &files);
        assert_eq!(got.path.as_deref(), Some("areas/fake-hill/links.toml"));
        assert_eq!(got.line, Some(2));
    }

    #[test]
    fn a_hash_past_i64_doesnt_take_the_blame() {
        let mut files = files();
        files[0].1 = "[[check]]\nhash = 13514633590582184597\n".into();
        let e = anyhow::anyhow!("areas/fake-hill/links.toml:7: unknown word `fake`");
        let got = located(&e, &files);
        assert_eq!(got.path.as_deref(), Some("areas/fake-hill/links.toml"));
        assert_eq!(got.line, Some(7));
    }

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

    #[test]
    fn a_check_the_game_doesnt_deal_still_reads_its_waterfall_and_code() {
        let dump = Path::new("../../dump/oot.nup");
        if !dump.exists() {
            return;
        }
        let romfs = zootr::game::prepare(dump, None, &zootr::progress::Run::silent()).unwrap();
        let game = Game::read(&romfs).unwrap();
        let book = Book::load().unwrap();
        let marks = impossible::marks(&data::pairs(&built_in())).unwrap();
        // The vanilla game deals nothing: no shuffle is on.
        let vanilla = NewGame::default();
        let dealt: std::collections::HashSet<u64> =
            (zootr::holders::roster::dealt(&romfs, &vanilla).unwrap())
                .iter()
                .map(|c| c.hash)
                .collect();
        let ctx = Ctx::unrolled(&vanilla);
        let undealt: Vec<u64> = (game.checks.iter())
            .map(|c| c.hash)
            .filter(|h| !dealt.contains(h))
            .collect();
        assert!(!undealt.is_empty());
        let (mut ruled, mut added) = (0, 0);
        for &hash in &undealt {
            let fall = waterfall::waterfall(&book, &marks, hash);
            ruled += usize::from(
                fall.place.is_some() && (!fall.copies.is_empty() || fall.hand.is_some()),
            );
            let lines = game.added(&book, &ctx, hash);
            added += lines.unwrap_or_else(|e| panic!("{hash}: {e:#}")).len();
        }
        assert!(ruled > 0, "an undealt check's place, room and rule read");
        assert!(added > 0, "an undealt check has pieces the code adds");
    }

    #[test]
    fn logic_that_stops_loading_keeps_the_last_good() {
        // The rules' game names come from the dev dump (zootr's
        // `needs_names!`).
        let dump = Path::new("../../dump/oot.nup");
        if !dump.exists() {
            return;
        }
        zootr::game::prepare(dump, None, &zootr::progress::Run::silent()).unwrap();
        let logics = DevLogics::default();
        let (_, first) = logics.take(Ok(built_in()), true).unwrap();
        assert!(first.version >= 1 && first.error.is_none());
        assert!(first.rules.values().any(|r| *r == Rule::Yours));
        let (_, again) = logics.take(Ok(built_in()), true).unwrap();
        assert_eq!(
            again.version, first.version,
            "unchanged files read nothing new"
        );
        let mut broken = built_in();
        let at = (broken.iter().position(|(p, _)| p.ends_with("/checks.toml"))).unwrap();
        let path = broken[at].0.clone();
        broken[at]
            .1
            .push_str("\n[[check]]\nhash = 1\nneeds = \"no-such-word\"\nwhy = \"x\"\n");
        let (_, kept) = logics.take(Ok(broken), true).unwrap();
        let error = kept.error.unwrap();
        assert_eq!(error.path.as_deref(), Some(path.as_str()), "{error:?}");
        assert_eq!(kept.version, first.version);
        assert_eq!(kept.rules, first.rules);
        let (_, fixed) = logics.take(Ok(built_in()), true).unwrap();
        assert!(fixed.error.is_none());
        assert_eq!(fixed.version, first.version + 1);
    }
}

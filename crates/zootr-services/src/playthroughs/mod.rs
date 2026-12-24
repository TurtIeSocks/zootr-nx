//! Playthroughs (runs): a seed, its own save folder and its tracker,
//! tied to one target. History stays the seed store: a run points at an
//! entry there ([`Playthrough::seed`]).
//!
//! ```text
//! playthroughs/
//!   index.json      every run
//!   index.lock      held while one process changes the index or the loans
//!   loans.json      which run's save each swap target's folder holds
//!   .unowned/       saves found in such a folder that no run held
//!   <run id>/
//!     save/         the run's save folder
//!     snapshots/    copies of it, `<unix seconds>-<why>/`
//!     logs/         its logs
//! ```

mod exports;
mod launch;
mod loans;
mod migrate;
mod next;
mod playing;
mod progress;
mod scope;
mod seed;
#[cfg(test)]
mod sequences;
mod slots;
mod snapshots;
mod store;
mod swap;
mod tested;
mod tracked;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zootr_game::clock::now;
use zootr_game::rng::{Rng, time_seed};

use crate::config::{Config, Draft, Target};
use crate::history::{History, Summary};

pub use launch::{Opened, boot, play, settle_loans, wait_back};
pub use next::{Next, next_seed, restyle};
pub use playing::{Holds, Lent, ToWrite, stamp_of, to_write};
pub use progress::{Progress, progress};
pub use scope::Scope;
pub use seed::Build;
pub use slots::{Slot, shown, slots_in};
pub use snapshots::{Snapshot, Why};
use store::INDEX;
pub use store::dir;
pub(crate) use store::held_beside;
pub use tested::hand_run;
pub use tracked::Tracked;

/// What in [`dir`] is about a save kept in a target's own folder.
pub(crate) const HELD_ELSEWHERE: [&str; 2] = [loans::FILE, swap::unowned::UNOWNED];

/// The log of a run's own lines, in its logs folder.
pub const APP_LOG: &str = "app.log";

/// Run `id`'s logs folder in the runs' folder `dir`, refusing an id that
/// isn't a plain name.
pub fn logs_in(dir: &Path, id: &str) -> Result<PathBuf> {
    Ok(folder_in(dir, id)?.join("logs"))
}

/// Run `id`'s own folder in the runs' folder `dir`, refusing an id that
/// isn't a plain name.
fn folder_in(dir: &Path, id: &str) -> Result<PathBuf> {
    ensure!(
        !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()),
        "{id} isn't a run id"
    );
    Ok(dir.join(id))
}

/// The save files a new run takes from the last one played: the game's
/// options and account. Slots never carry over.
const CARRIED: [&str; 2] = ["option.sav", "account.sav"];

/// One run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Playthrough {
    /// A short random id, also its folder's name.
    pub id: String,
    /// `Playthrough 3` when left blank.
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Unix seconds.
    pub created: u64,
    /// The name of the target it plays on.
    pub target: String,
    pub kind: Kind,
    /// What its next seed builds with.
    #[serde(default)]
    pub draft: Draft,
    /// Its History entry's id, once generated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    /// The first launch, in Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<u64>,
    /// The last launch, in Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played: Option<u64>,
    /// How many times it was launched since its seed was made: its
    /// sessions.
    #[serde(default)]
    pub launches: u32,
    /// Its save folder: `<id>/save` beside the index, or a target's own
    /// save folder for the run migrated from its installed seed.
    pub save: PathBuf,
    /// Handed over by `zootr shuffle --hand`, likely a branch's build:
    /// Continue keeps any build of its seed ([`zootr_seed::generate::keeps`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
    /// Fields a newer build wrote, kept for it.
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub other: BTreeMap<String, Value>,
}

/// What a run's seed is made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "lowercase", rename = "RunKind")]
pub enum Kind {
    Standard,
    /// An Archipelago seed's file. Blank for a run migrated from an
    /// Archipelago seed in History, whose file wasn't kept.
    Ap {
        file: PathBuf,
    },
}

/// Where a run is: what it can still change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase", rename = "RunState")]
pub enum State {
    /// No seed yet: everything can change.
    New,
    /// A seed, never launched: everything can change, and a change to
    /// settings, plando or mods means generate again.
    Ready,
    /// Launched once: settings, plando and mods are locked.
    Started,
}

/// A run as the list shows it: its state and its seed's summary.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "RunRow")]
pub struct Row {
    pub run: Playthrough,
    pub state: State,
    /// Its seed, while History has it.
    pub seed: Option<Summary>,
}

impl Playthrough {
    pub fn state(&self) -> State {
        match (&self.seed, self.started) {
            (_, Some(_)) => State::Started,
            (Some(_), None) => State::Ready,
            (None, None) => State::New,
        }
    }

    /// Its History entry's id.
    pub fn seed_id(&self) -> Option<u32> {
        self.seed.as_deref()?.parse().ok()
    }
}

impl Kind {
    /// The draft a new run of this kind starts from: the Global one, with
    /// an Archipelago file's settings in place of its settings and plando.
    pub fn draft(&self, global: &Draft) -> Result<Draft> {
        match self {
            Kind::Standard => Ok(global.clone()),
            Kind::Ap { file } => Ok(Draft {
                settings: zootr_ap::ApSeed::read(file)?.full_settings(),
                place: Default::default(),
                exclude: Default::default(),
                ..global.clone()
            }),
        }
    }
}

/// Every run, as `index.json` holds them. Made only for a folder, so it
/// never saves to the working one.
#[derive(Debug)]
pub struct Runs {
    pub runs: Vec<Playthrough>,
    /// The folder they live in.
    dir: PathBuf,
    /// Runs this build can't read, saved back untouched.
    foreign: Vec<Value>,
    /// The index's fields this build doesn't know.
    other: serde_json::Map<String, Value>,
}

/// What [`Runs::update`] gives a run. A blank `name` counts it among the
/// others.
#[derive(Clone, Copy, Default)]
pub struct Edit<'a> {
    pub name: &'a str,
    pub note: &'a str,
    /// The target it's on, or moves to.
    pub target: &'a str,
    /// An Archipelago run's new slot file, none to keep the one it has.
    pub file: Option<&'a Path>,
}

impl Runs {
    /// The runs, migrated from History the first time ([`Runs::open`]).
    /// Only to read: a change goes through [`Runs::edit`].
    pub fn load() -> Result<Self> {
        let dir = store::dir()?;
        if dir.join(INDEX).exists() {
            return Self::load_from(&dir);
        }
        let _held = store::hold(&dir)?;
        Self::opened(&dir)
    }

    /// The runs in `dir`, migrated the first time. The caller holds the
    /// lock.
    fn opened(dir: &Path) -> Result<Self> {
        if dir.join(INDEX).exists() {
            return Self::load_from(dir);
        }
        Self::open(dir, &Config::load()?, &History::load()?)
    }

    /// Changes the runs and saves them, giving what the change gave. The
    /// runs' folder stays locked from the load to the save, so another
    /// process's change (the app's, the CLI's) is never lost. Nothing in
    /// `f` may edit again: it would wait on itself.
    pub fn edit<T>(f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        Self::edit_in(&store::dir()?, f)
    }

    /// [`Runs::edit`] on the runs in `dir`.
    pub fn edit_in<T>(dir: &Path, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let _held = store::hold(dir)?;
        let mut runs = Self::opened(dir)?;
        let done = f(&mut runs)?;
        runs.save()?;
        Ok(done)
    }

    /// The runs saved in `dir`. Without an index there, the first load
    /// makes runs of `history`'s installed and starred seeds
    /// ([`migrate`]) and saves them, so it happens once.
    pub fn open(dir: &Path, config: &Config, history: &History) -> Result<Self> {
        if dir.join(INDEX).exists() {
            return Self::load_from(dir);
        }
        let mut runs = Self::empty(dir);
        migrate::from_history(&mut runs, config, history)?;
        runs.save()?;
        Ok(runs)
    }

    /// No runs yet, kept in `dir`.
    pub fn empty(dir: &Path) -> Self {
        Self {
            runs: Vec::new(),
            dir: dir.to_owned(),
            foreign: Vec::new(),
            other: serde_json::Map::new(),
        }
    }

    /// The runs saved in `dir`, none when it has no index.
    pub fn load_from(dir: &Path) -> Result<Self> {
        let path = dir.join(INDEX);
        match std::fs::read(&path) {
            Ok(b) => store::read(dir, &b).with_context(|| format!("reading {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::empty(dir)),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Writes the index whole, through a temporary.
    pub fn save(&self) -> Result<()> {
        let path = self.dir.join(INDEX);
        zootr_game::durable::replace(&path, store::write(self)?)
            .with_context(|| format!("writing {}", path.display()))
    }

    pub fn get(&self, id: &str) -> Result<&Playthrough> {
        (self.runs.iter().find(|r| r.id == id)).with_context(|| format!("no run {id}"))
    }

    pub fn get_mut(&mut self, id: &str) -> Result<&mut Playthrough> {
        (self.runs.iter_mut().find(|r| r.id == id)).with_context(|| format!("no run {id}"))
    }

    /// Whether run `id` is one only a newer build can read.
    fn newer(&self, id: &str) -> bool {
        self.foreign.iter().any(|run| run["id"] == id)
    }

    /// Run `run`'s save folder.
    pub fn save_dir(&self, run: &Playthrough) -> PathBuf {
        self.dir.join(&run.save)
    }

    /// Every run, with its state and its seed from `history`.
    pub fn rows(&self, history: &History) -> Vec<Row> {
        (self.runs.iter())
            .map(|run| Row {
                state: run.state(),
                seed: (run.seed_id())
                    .and_then(|id| history.get(id).ok())
                    .map(Summary::from),
                run: run.clone(),
            })
            .collect()
    }

    /// A new run on `target`, its draft from `kind` ([`Kind::draft`]), its
    /// folder made, and the options and account copied from the newest run
    /// played on that target, else from the target's own save folder.
    pub fn create(
        &mut self,
        config: &Config,
        target: &str,
        name: &str,
        note: &str,
        kind: Kind,
    ) -> Result<&Playthrough> {
        let on = config.named(target)?;
        let draft = kind.draft(&config.draft)?;
        let run = self.blank(on, name, note, kind, draft);
        self.add(on, run)
    }

    /// A new run on `target`, not yet in the list.
    fn blank(
        &self,
        target: &Target,
        name: &str,
        note: &str,
        kind: Kind,
        draft: Draft,
    ) -> Playthrough {
        let id = self.new_id();
        Playthrough {
            name: self.name_or_next(name, None),
            note: note.to_owned(),
            created: now(),
            target: target.name.clone(),
            kind,
            draft,
            seed: None,
            started: None,
            played: None,
            launches: 0,
            save: Path::new(&id).join("save"),
            test: false,
            other: BTreeMap::new(),
            id,
        }
    }

    /// Adds `run` on `target`, its folder made. A save folder of its own
    /// gets the options and account ([`Runs::carried_from`]).
    fn add(&mut self, target: &Target, run: Playthrough) -> Result<&Playthrough> {
        let from = self.carried_from(target);
        self.make_folder(&run)?;
        if let Some(from) = from.filter(|_| run.save.is_relative()) {
            carry(&from, &self.save_dir(&run))?;
        }
        self.runs.push(run);
        Ok(self.runs.last().expect("just pushed"))
    }

    /// Where a new run on `target` takes its options and account from.
    fn carried_from(&self, target: &Target) -> Option<PathBuf> {
        let played = (self.runs.iter())
            .filter(|r| r.target == target.name && r.played.is_some())
            .max_by_key(|r| r.played);
        match played {
            Some(run) => Some(self.save_dir(run)),
            None => target.save_dir.clone(),
        }
    }

    /// Makes run `run`'s folder: its logs, and its save when that's its own.
    fn make_folder(&self, run: &Playthrough) -> Result<()> {
        let own = run.save.is_relative().then(|| self.save_dir(run));
        for dir in own.into_iter().chain([logs_in(&self.dir, &run.id)?]) {
            std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
        }
        Ok(())
    }

    /// Run `run`'s own folder, refusing an id that isn't a plain name.
    fn folder(&self, run: &Playthrough) -> Result<PathBuf> {
        folder_in(&self.dir, &run.id)
    }

    /// Run `id`'s logs folder.
    pub fn logs(&self, id: &str) -> Result<PathBuf> {
        logs_in(&self.dir, &self.get(id)?.id)
    }

    /// A short random id no run has.
    fn new_id(&self) -> String {
        let mut rng = Rng::new(time_seed() ^ u64::from(std::process::id()));
        loop {
            let id = format!("{:08x}", rng.next_u64() as u32);
            if self.get(&id).is_err() && !self.dir.join(&id).exists() {
                return id;
            }
        }
    }

    /// `name`, or when it's blank, `Playthrough N` counting the other runs.
    fn name_or_next(&self, name: &str, except: Option<&str>) -> String {
        if !name.trim().is_empty() {
            return name.trim().to_owned();
        }
        let others: Vec<&str> = (self.runs.iter())
            .filter(|r| Some(r.id.as_str()) != except)
            .map(|r| r.name.as_str())
            .collect();
        (others.len() + 1..)
            .map(|n| format!("Playthrough {n}"))
            .find(|n| !others.contains(&n.as_str()))
            .expect("some number is free")
    }

    /// Renames run `id` and moves it to `target`. A started run moves only
    /// to a target of its game version, whose saves it can read. With a
    /// `file`, an Archipelago run builds from that slot file instead, its
    /// settings read from it and its pins cleared as when it was made;
    /// refused once the run has started, or for a standard run. Nothing
    /// changes when any part is refused. A move to another target is
    /// refused while a game `running` says runs holds the run's save, and
    /// copies back every folder on loan to it first ([`Runs::leave`]).
    pub fn update(
        &mut self,
        config: &Config,
        id: &str,
        edit: Edit,
        running: impl Fn(&Target) -> bool,
    ) -> Result<&Playthrough> {
        let settings = |file: &Path| Ok(zootr_ap::ApSeed::read(file)?.full_settings());
        self.update_with(config, id, edit, running, &settings)
    }

    /// [`Runs::update`], with `settings` reading a slot file's settings.
    fn update_with(
        &mut self,
        config: &Config,
        id: &str,
        edit: Edit,
        running: impl Fn(&Target) -> bool,
        settings: &dyn Fn(&Path) -> Result<zootr_ids::settings::Settings>,
    ) -> Result<&Playthrough> {
        let Edit {
            name,
            note,
            target,
            file,
        } = edit;
        let to = config.named(target)?;
        let name = self.name_or_next(name, Some(id));
        let run = self.get_mut(id)?;
        let slot = match file {
            None => None,
            Some(file) => {
                ensure!(
                    matches!(run.kind, Kind::Ap { .. }),
                    "{} isn't an Archipelago run: it has no slot file",
                    run.name
                );
                ensure!(
                    run.state() != State::Started,
                    "{} has started: its slot file is locked",
                    run.name
                );
                let draft = Draft {
                    settings: settings(file)?,
                    place: Default::default(),
                    exclude: Default::default(),
                    ..run.draft.clone()
                };
                let kind = Kind::Ap {
                    file: file.to_owned(),
                };
                Some((kind, draft))
            }
        };
        if run.state() == State::Started && run.target != to.name {
            let from = (config.targets.iter()).find(|t| t.name == run.target);
            ensure!(
                from.is_none_or(|from| from.release == to.release),
                "{} has started on another game version than {}'s",
                run.name,
                to.name
            );
        }
        if run.target != to.name {
            self.leave(config, id, running)?;
        }
        let run = self.get_mut(id)?;
        if let Some((kind, draft)) = slot {
            (run.kind, run.draft) = (kind, draft);
        }
        (run.name, run.note, run.target) = (name, note.to_owned(), to.name.clone());
        Ok(run)
    }

    /// Run `id`'s draft as `draft`. A started run takes only new colors
    /// and audio.
    pub fn save_draft(&mut self, id: &str, draft: Draft) -> Result<()> {
        let run = self.get_mut(id)?;
        if run.state() == State::Started && run.draft.restyled(&draft) != draft {
            bail!(
                "{} has started: its settings, plando and mods are locked. Colors and audio can still change",
                run.name
            );
        }
        run.draft = draft;
        Ok(())
    }

    /// Forgets run `id`: its entry, saving the index, then its seed in
    /// `history` (which the caller saves) unless another run points at it,
    /// then its folder. A save folder outside it, a target's own, is left
    /// alone. Refused while its save is on loan to a game `running` says
    /// runs.
    pub fn delete(
        &mut self,
        config: &Config,
        id: &str,
        history: &mut History,
        running: impl Fn(&Target) -> bool,
    ) -> Result<()> {
        let run = self.get(id)?.clone();
        if let Some(target) = self.on_loan(config, &run, running)? {
            bail!("{} is playing on {target}: close the game first", run.name);
        }
        let folder = self.folder(&run)?;
        self.runs.retain(|r| r.id != run.id);
        self.save()?;
        if let Some(seed) = run.seed_id() {
            self.forget_seed(seed, history)?;
        }
        match std::fs::remove_dir_all(&folder) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).with_context(|| format!("removing {}", folder.display()))
            }
            _ => Ok(()),
        }
    }

    /// Removes History entry `seed` from `history`, a run having let go of
    /// it, unless another run points at it.
    fn forget_seed(&self, seed: u32, history: &mut History) -> Result<()> {
        let shared = self.runs.iter().any(|r| r.seed_id() == Some(seed));
        if shared || history.get(seed).is_err() {
            return Ok(());
        }
        history.let_go(seed);
        history.remove(&[seed]).map(drop)
    }
}

/// Copies the [`CARRIED`] files `from` has into `to`.
fn carry(from: &Path, to: &Path) -> Result<()> {
    for name in CARRIED {
        let file = from.join(name);
        if file.is_file() {
            std::fs::copy(&file, to.join(name))
                .with_context(|| format!("copying {}", file.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::target;
    use crate::config::{Config, Draft};
    use zootr_ids::settings::Setting;

    #[test]
    fn a_run_round_trips_and_keeps_a_field_it_doesnt_know() {
        let dir = scratch::dir("zootr-runs-round-trip");
        let config = Config {
            targets: vec![target("FakeTarget", None)],
            ..Default::default()
        };
        let mut runs = Runs::empty(&dir);
        let id = (runs.create(&config, "FakeTarget", "", "a note", Kind::Standard))
            .unwrap()
            .id
            .clone();
        runs.save().unwrap();
        let mut index: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join(INDEX)).unwrap()).unwrap();
        index["runs"][0]["fake_field"] = "kept".into();
        std::fs::write(dir.join(INDEX), serde_json::to_vec(&index).unwrap()).unwrap();
        let back = Runs::load_from(&dir).unwrap();
        assert_eq!(back.get(&id).unwrap().name, "Playthrough 1");
        assert_eq!(back.get(&id).unwrap().state(), State::New);
        back.save().unwrap();
        let again: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join(INDEX)).unwrap()).unwrap();
        assert_eq!(again, index, "saved back as read, the unknown field too");
        assert!(dir.join(&id).join("save").is_dir() && dir.join(&id).join("logs").is_dir());
    }

    #[test]
    fn a_started_run_refuses_new_settings_and_takes_new_colors() {
        let dir = scratch::dir("zootr-runs-started-draft");
        let config = Config {
            targets: vec![target("FakeTarget", None)],
            ..Default::default()
        };
        let mut runs = Runs::empty(&dir);
        let id = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        let settings = Draft {
            settings: zootr_ids::settings::Settings::from([(Setting::Chests, true.into())]),
            ..Default::default()
        };
        runs.save_draft(&id, settings.clone()).unwrap();
        assert_eq!(runs.get(&id).unwrap().draft, settings, "not started yet");
        runs.get_mut(&id).unwrap().seed = Some("1".into());
        runs.get_mut(&id).unwrap().started = Some(1);
        assert_eq!(runs.get(&id).unwrap().state(), State::Started);
        let err = runs.save_draft(&id, Draft::default()).unwrap_err();
        assert!(err.to_string().contains("locked"), "{err}");
        let colors = Draft {
            colors: zootr_cosmetics::colors::Draft::from([(
                "FakePalette".into(),
                zootr_cosmetics::colors::Pick::Mode(zootr_cosmetics::colors::Mode::Random),
            )]),
            ..settings.clone()
        };
        runs.save_draft(&id, colors.clone()).unwrap();
        assert_eq!(runs.get(&id).unwrap().draft, colors);
    }

    #[test]
    fn a_new_run_carries_the_options_and_account_but_no_slot() {
        let dir = scratch::dir("zootr-runs-carry");
        let saves = dir.join("target-saves");
        std::fs::create_dir_all(saves.join("slot_00")).unwrap();
        std::fs::write(saves.join("option.sav"), "options").unwrap();
        std::fs::write(saves.join("account.sav"), "account").unwrap();
        let config = Config {
            targets: vec![target("FakeTarget", saves.to_str())],
            ..Default::default()
        };
        let mut runs = Runs::empty(&dir);
        let first = runs.create(&config, "FakeTarget", "", "", Kind::Standard);
        let first = first.unwrap().clone();
        let save = runs.save_dir(&first);
        assert_eq!(
            std::fs::read_to_string(save.join("option.sav")).unwrap(),
            "options"
        );
        assert!(save.join("account.sav").exists() && !save.join("slot_00").exists());
        // The newest played run on the target is where the next one copies from.
        std::fs::write(save.join("option.sav"), "played").unwrap();
        runs.get_mut(&first.id).unwrap().played = Some(5);
        let second = runs.create(&config, "FakeTarget", "", "", Kind::Standard);
        let second = second.unwrap().clone();
        assert_eq!(second.name, "Playthrough 2");
        let save = runs.save_dir(&second);
        assert_eq!(
            std::fs::read_to_string(save.join("option.sav")).unwrap(),
            "played"
        );
        assert!(
            runs.create(&config, "FakeOther", "", "", Kind::Standard)
                .is_err()
        );
    }

    #[test]
    fn a_started_run_moves_only_to_a_target_of_its_game_version() {
        use zootr_game::game::Release;
        let dir = scratch::dir("zootr-runs-move");
        let on = |name, release| crate::config::Target {
            release: Some(release),
            ..target(name, None)
        };
        let config = Config {
            targets: vec![
                on("FakeA", Release::V111),
                on("FakeB", Release::V111),
                on("FakeOld", Release::V100),
            ],
            ..Default::default()
        };
        let mut runs = Runs::empty(&dir);
        let id = (runs.create(&config, "FakeA", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        runs.update(
            &config,
            &id,
            Edit {
                name: "Mine",
                target: "FakeOld",
                ..Default::default()
            },
            |_| false,
        )
        .unwrap();
        assert_eq!(runs.get(&id).unwrap().target, "FakeOld", "not started");
        runs.update(
            &config,
            &id,
            Edit {
                name: "Mine",
                target: "FakeA",
                ..Default::default()
            },
            |_| false,
        )
        .unwrap();
        runs.get_mut(&id).unwrap().started = Some(1);
        assert!(
            runs.update(
                &config,
                &id,
                Edit {
                    name: "Mine",
                    target: "FakeOld",
                    ..Default::default()
                },
                |_| false
            )
            .is_err()
        );
        runs.update(
            &config,
            &id,
            Edit {
                note: "a note",
                target: "FakeB",
                ..Default::default()
            },
            |_| false,
        )
        .unwrap();
        let run = runs.get(&id).unwrap();
        assert_eq!(
            (run.name.as_str(), run.target.as_str()),
            ("Playthrough 1", "FakeB")
        );
    }

    #[test]
    fn an_archipelago_run_takes_another_slot_file_only_before_it_starts() {
        let dir = scratch::dir("zootr-runs-slot");
        let config = Config {
            targets: vec![target("FakeA", None)],
            ..Default::default()
        };
        let mut runs = Runs::empty(&dir);
        let id = (runs.create(&config, "FakeA", "Mine", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        let read = |file: &Path| -> Result<zootr_ids::settings::Settings> {
            ensure!(
                file.exists() || file != Path::new("/fake/gone.apznx"),
                "no file"
            );
            let stem = file.file_stem().unwrap().to_str().unwrap();
            Ok([(Setting::BridgeGoal, stem.into())].into())
        };
        let swap = |runs: &mut Runs, file: &str| {
            runs.update_with(
                &config,
                &id,
                Edit {
                    name: "Mine",
                    target: "FakeA",
                    file: Some(Path::new(file)),
                    ..Default::default()
                },
                |_| false,
                &read,
            )
            .cloned()
        };
        // A standard run has no slot file to take.
        assert!(swap(&mut runs, "/fake/new.apznx").is_err());
        let run = runs.get_mut(&id).unwrap();
        run.kind = Kind::Ap {
            file: "/fake/old.apznx".into(),
        };
        run.draft.place = [(1, "Item_A".into())].into();
        run.draft.exclude = vec!["FakeCheck".into()];
        run.draft.colors = [(
            "hair".to_owned(),
            zootr_cosmetics::colors::Pick::Mode(zootr_cosmetics::colors::Mode::Random),
        )]
        .into();
        // A file that can't be read leaves the run as it was.
        assert!(swap(&mut runs, "/fake/gone.apznx").is_err());
        assert_eq!(
            runs.get(&id).unwrap().kind,
            Kind::Ap {
                file: "/fake/old.apznx".into()
            }
        );
        // The new file's settings come in, the pins go, the rest stays.
        let run = swap(&mut runs, "/fake/new.apznx").unwrap();
        assert_eq!(
            run.kind,
            Kind::Ap {
                file: "/fake/new.apznx".into()
            }
        );
        let read = run.draft.settings.get(Setting::BridgeGoal);
        assert_eq!(read, Some(&"new".into()));
        assert!(run.draft.place.is_empty() && run.draft.exclude.is_empty());
        assert_eq!(run.draft.colors.len(), 1);
        // Once it has started the file is locked, and nothing else changes.
        runs.get_mut(&id).unwrap().started = Some(1);
        let refused = swap(&mut runs, "/fake/third.apznx")
            .unwrap_err()
            .to_string();
        assert!(refused.contains("slot file is locked"), "{refused}");
        assert_eq!(
            runs.get(&id).unwrap().kind,
            Kind::Ap {
                file: "/fake/new.apznx".into()
            }
        );
        // Renaming a started run still works, with no file.
        let run = runs
            .update(
                &config,
                &id,
                Edit {
                    name: "Renamed",
                    target: "FakeA",
                    ..Default::default()
                },
                |_| false,
            )
            .unwrap();
        assert_eq!(run.name, "Renamed");
    }

    #[test]
    fn deleting_a_run_removes_its_folder_and_seed_but_not_a_save_outside() {
        let dir = scratch::dir("zootr-runs-delete");
        let outside = dir.join("target-saves");
        std::fs::create_dir_all(&outside).unwrap();
        let config = Config {
            targets: vec![target("FakeTarget", None)],
            ..Default::default()
        };
        let root = dir.join("playthroughs");
        let mut runs = Runs::empty(&root);
        let id = (runs.create(&config, "FakeTarget", "", "", Kind::Standard))
            .unwrap()
            .id
            .clone();
        runs.get_mut(&id).unwrap().seed = Some("1".into());
        runs.get_mut(&id).unwrap().save = outside.clone();
        runs.save().unwrap();
        // History as the app loads it: holding the seed for the run.
        let mut history = crate::history::History::load_from(dir.join("history")).unwrap();
        let seed = (history.add(
            Default::default(),
            Default::default(),
            Default::default(),
            zootr_seed::generate::fixture::report(1),
        ))
        .id;
        assert_eq!(seed, 1);
        assert!(history.remove(&[seed]).is_err(), "its run holds it");
        runs.delete(&config, &id, &mut history, |_| false).unwrap();
        assert!(runs.get(&id).is_err() && history.get(seed).is_err());
        assert!(!root.join(&id).exists() && outside.is_dir());
    }
}

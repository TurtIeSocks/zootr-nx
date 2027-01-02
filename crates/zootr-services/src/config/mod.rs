//! Config shared by the CLI and the app: the game files, the randomizer
//! settings, and the targets a seed installs to.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use zootr_ids::settings::SettingsVersion;

use anyhow::{Context, Result, bail};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use zootr_edits::inventory::TrackerOptions;
use zootr_game::doors;
use zootr_game::durable;
use zootr_game::game::Release;
use zootr_game::gamedata::{self, GameData};
use zootr_game::platform::config_file;
use zootr_game::progress::Run;
use zootr_game::savefile;
use zootr_seed::generate::Extras;
use zootr_seed::shuffle::Fixed;

mod check;
mod detect;
mod draft;
pub mod favorites;
mod inside;
mod mods_root;
mod preset;
mod rebuild;
mod settings_file;
mod side;
mod slots;
mod socket_env;
mod target;
mod unread;

pub use check::{Finding, FindingMark};
pub use detect::{Detected, Shape};
pub use draft::Draft;
pub use rebuild::{PROFILE, Rebuild};
pub use settings_file::SettingsFile;
pub use side::Side;
use target::SAVE;
pub use target::{HARNESS, Launching, Target, with_save};
use unread::Unread;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct Config {
    /// The game dump: a `.nup`, or an extracted romfs folder. The CLI's
    /// `--game` wins over it.
    pub game: Option<PathBuf>,
    /// The 🌐 Global draft: what a new run starts from, in the config's own
    /// fields.
    #[serde(flatten)]
    pub draft: Draft,
    /// Which defaults `settings` and `favorites` were saved under. Loading
    /// brings both up to date, so the UI never sees it.
    #[serde(default = "SettingsVersion::unwritten")]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub settings_version: SettingsVersion,
    pub targets: Vec<Target>,
    /// Name of the target Play opens.
    pub picked: Option<String>,
    /// The app's test setup, kept with each seed it builds.
    #[serde(skip_serializing_if = "TestSetup::is_empty")]
    pub test: TestSetup,
    /// Test setups kept by name, to switch between.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub saved_tests: BTreeMap<String, TestSetup>,
    /// Plandos kept by name, to load into `place`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "specta", specta(type = BTreeMap<String, BTreeMap<String, String>>))]
    pub plandos: BTreeMap<String, Fixed>,
    /// Color drafts kept by name, to load into `colors`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub color_sets: BTreeMap<String, zootr_cosmetics::colors::Draft>,
    /// The color picker's recent colors, as `#rrggbb`, newest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub color_recents: Vec<String>,
    /// Audio drafts kept by name, to load into `audio`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub audio_sets: BTreeMap<String, zootr_cosmetics::audio::Draft>,
    /// The palettes Randomize all and Reset all leave alone.
    #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub color_locks: std::collections::BTreeSet<String>,
    /// Setting sets kept by name, newest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<favorites::Favorite>,
    /// The Items tab's look. The UI sets it through its own command, so
    /// it's left out of the UI's config.
    #[cfg_attr(feature = "specta", specta(skip))]
    pub tracker: TrackerOptions,
    /// The app shows its developer tools: the dev panel, Test setup, and
    /// the targets' scripted-play fields. Off, a hidden test setup leaves
    /// seeds alone. Every seed carries the dev panel's hook either way, so
    /// hiding the tools never changes the hook patch.
    pub dev_tools: bool,
    /// The map's dev mode opens a logic file with this command: a
    /// template with `{path}` and `{line}`, split like a shell's words
    /// (`code -g {path}:{line}`). Empty, the system's default app opens it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub editor: String,
    /// The turn queue: where it is and the games it hands out.
    #[cfg_attr(feature = "specta", specta(skip))]
    #[serde(skip_serializing_if = "crate::turn::TurnConfig::is_unset")]
    pub turn: crate::turn::TurnConfig,
    /// The queue's other machines, by game name, for what runs there over
    /// ssh (`ap room up --on`, `ap bench --on`).
    #[cfg_attr(feature = "specta", specta(skip))]
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub machines: BTreeMap<String, zootr_ap::there::Machine>,
    /// Draw item icons from the game dump. zootr-nx ships none of the
    /// game's art, so it's off until the person turns it on.
    pub game_assets: bool,
    /// Don't ask GitHub for a newer release. Inverted so the derived
    /// `Default` leaves checks on.
    pub no_update_check: bool,
    /// Two quick left stick clicks save a quick report of the running game.
    pub quick_reports: bool,
    /// Fields a newer build wrote, kept for it.
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub other: BTreeMap<String, serde_json::Value>,
}

/// Where a new game starts and what it holds, for a playtest: what the CLI's
/// `--spawn`, `--give` and `--default` do.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct TestSetup {
    /// `MAP/SPOT`.
    pub spawn: Option<String>,
    /// Pouch items by actor.
    pub give: Vec<String>,
    /// `NAME=VALUE` new-game edits.
    pub defaults: Vec<String>,
    /// `CHALLENGE=STEP` quest steps to move on, in order. A new game runs
    /// them in its opening and Apply runs them live.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub progress: Vec<String>,
    /// A placed actor of the spawn's map to warp beside once there, when
    /// applied live.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub near: Option<String>,
    /// Which side of `near` to land on. Front when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<zootr_game::warp::Side>,
    /// The hour to set before the teleport, when applied live.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hour: Option<u32>,
    /// The event the live teleport to `spawn` plays as Link arrives, by
    /// name, when not the usual one: the game's own arrival there, whose
    /// actors wait for it (Zelda at the tower escape).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrive: Option<String>,
    /// `NAME=VALUE` lines that hold once the test passes. Live only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<String>,
    /// What a flag can't show, like the item a check should give.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub expect: String,
}

impl TestSetup {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The part of a seed's extras a test setup holds: what
    /// [`TestSetup::extras`] writes.
    pub fn from_extras(extras: &Extras) -> Self {
        Self {
            spawn: extras.spawn.clone(),
            give: extras.give.clone(),
            defaults: extras.defaults.clone(),
            progress: extras.progress.clone(),
            ..Default::default()
        }
    }

    pub fn extras(&self) -> Extras {
        Extras {
            defaults: self.defaults.clone(),
            spawn: self.spawn.clone(),
            give: self.give.clone(),
            progress: self.progress.clone(),
            ..Default::default()
        }
    }
}

/// A mod in the list: its folder, and whether seeds get it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Overlay {
    pub path: PathBuf,
    pub on: bool,
}

impl Config {
    /// What Generate builds with besides the settings: the Global draft's
    /// ([`Draft::extras`]), and the test setup while developer tools show
    /// it.
    pub fn extras(&self) -> Extras {
        let test = match self.dev_tools {
            true => self.test.extras(),
            false => Extras::default(),
        };
        let draft = self.draft.extras();
        Extras {
            place: draft.place,
            exclude: draft.exclude,
            overlays: draft.overlays,
            music_folders: draft.music_folders,
            n64_rom: draft.n64_rom,
            no_randomizer_tab: draft.no_randomizer_tab,
            ..test
        }
    }

    /// The Global draft's colors and audio ([`Draft::drafts`]).
    pub fn drafts(&self) -> zootr_seed::generate::Drafts {
        self.draft.drafts()
    }

    /// The game dump: [`Config::game`], else `dump/oot.nup`.
    pub fn dump(&self) -> PathBuf {
        (self.game.clone()).unwrap_or_else(|| "dump/oot.nup".into())
    }

    /// The game dump the app was given, or what to do about none.
    pub fn chosen_dump(&self) -> Result<&Path> {
        self.game.as_deref().context("Set the game dump first")
    }

    /// The game files from [`Config::chosen_dump`].
    pub fn romfs(&self) -> Result<Romfs> {
        zootr_game::game::prepare(self.chosen_dump()?, None, &Run::silent())
    }

    /// The saved config, or the default when there is none yet, with only
    /// the targets of the game this shell plays
    /// ([`playing`](crate::turn::playing)) and of this program's [`Side`]:
    /// a command on one slot never sees another's, and the harness never
    /// sees the maintainer's games.
    pub fn load() -> Result<Self> {
        Self::load_on(Side::now())
    }

    /// [`Config::load`] for `side`, whatever this program's is.
    pub fn load_on(side: Side) -> Result<Self> {
        let all = Self::load_all()?;
        let game = crate::turn::playing(&all.turn);
        Ok(all.of_game(&game).of_side(side))
    }

    /// The saved config with every game's targets.
    pub fn load_all() -> Result<Self> {
        Self::read(&config_file()?)
    }

    /// The config saved at `path`, or the default when there is none.
    fn read(path: &Path) -> Result<Self> {
        Ok(Self::read_split(path)?.0)
    }

    /// [`Config::read`], and the parts of the file this build can't read.
    fn read_split(path: &Path) -> Result<(Self, Vec<Unread>)> {
        match std::fs::read(path) {
            Ok(b) => Self::split(&b).with_context(|| format!("reading {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    #[cfg(test)]
    fn parse(bytes: &[u8]) -> Result<Self> {
        Ok(Self::split(bytes)?.0)
    }

    /// The config in `bytes`, and the parts of it this build can't read.
    ///
    /// Configs from before the game field held a `romfs` folder instead, and
    /// older settings. Not a serde alias, which would leak into the app's
    /// TypeScript type.
    fn split(bytes: &[u8]) -> Result<(Self, Vec<Unread>)> {
        let mut json: serde_json::Value = serde_json::from_slice(bytes)?;
        if let Some(obj) = json.as_object_mut()
            && let Some(romfs) = obj.remove("romfs")
        {
            obj.entry("game").or_insert(romfs);
        }
        // From before mods stacked: the one folder of custom files.
        if let Some(obj) = json.as_object_mut()
            && let Some(path) = obj.remove("overlay")
            && !path.is_null()
        {
            let one = serde_json::json!([{ "path": path, "on": true }]);
            obj.entry("overlays").or_insert(one);
        }
        // From before developer tools had a switch: whoever used one keeps
        // them. `dev_panel` was the dev panel's own switch, since dropped.
        // An empty test setup isn't written, so being there means set.
        if let Some(obj) = json.as_object_mut()
            && !obj.contains_key("dev_tools")
        {
            let used = obj.get("dev_panel") == Some(&serde_json::Value::Bool(true))
                || obj.contains_key("test")
                || obj.contains_key("saved_tests");
            obj.insert("dev_tools".into(), used.into());
        }
        if let Some(obj) = json.as_object_mut() {
            obj.remove("dev_panel");
        }
        let (mut config, unread) = match serde_json::from_value::<Self>(json.clone()) {
            Ok(config) => (config, Vec::new()),
            Err(e) => {
                let reads = |v| serde_json::from_value::<Self>(v).is_ok();
                let (json, unread) = unread::split(json, &reads).ok_or(e)?;
                (serde_json::from_value(json)?, unread)
            }
        };
        let from = std::mem::take(&mut config.settings_version);
        zootr_ids::settings::upgrade(&mut config.draft.settings, from);
        for f in &mut config.favorites {
            zootr_ids::settings::upgrade(&mut f.settings, from);
        }
        config.fix_mods_roots();
        Ok((config, unread))
    }

    /// Add an imported target under a name no other target has, `saved`'s
    /// other games' included: [`Config::edit`] drops another game's target
    /// that shares a name with one of this config's.
    pub fn add_imported(&mut self, mut target: Target, saved: &Config) -> String {
        target.name = target.unique_name(self.targets.iter().chain(&saved.targets));
        let name = target.name.clone();
        self.targets.push(target);
        name
    }

    /// Changes the config [`Config::load`] gives and saves it, giving what
    /// the change gave. The other games' targets stay as they are.
    pub fn edit<T>(f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        Self::edit_all(|all| {
            let side = Side::now();
            let mut own = (all.clone())
                .of_game(&crate::turn::playing(&all.turn))
                .of_side(side);
            let done = f(&mut own)?;
            let game = crate::turn::playing(&own.turn);
            *all = own.with_others(std::mem::take(all), &game, side);
            Ok(done)
        })
    }

    /// [`Config::edit`] on the config with every game's targets.
    fn edit_all<T>(f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        Self::edit_at(&config_file()?, f)
    }

    /// Changes the config at `path`, which stays locked from the read to
    /// the write, so another process's change (the app's, the CLI's) is
    /// never lost. Nothing in `f` may edit again: it would wait on itself.
    /// A crash never leaves half a config ([`durable::replace`]).
    fn edit_at<T>(path: &Path, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let lock = path.with_extension("lock");
        let _held = durable::hold(&lock).with_context(|| format!("locking {}", lock.display()))?;
        let (mut config, unread) = Self::read_split(path)?;
        let before = serde_json::to_value(&config)?;
        let done = f(&mut config)?;
        if let Some(folder) = doors::shut() {
            config.keep_inside(&folder);
        }
        let mut after = serde_json::to_value(&config)?;
        unread::restore(unread, &before, &mut after);
        durable::replace(path, serde_json::to_vec_pretty(&after)?)
            .with_context(|| format!("writing {}", path.display()))?;
        Ok(done)
    }

    /// `get` from the picked target, else from the first target that has it.
    fn first<T>(&self, what: &str, get: impl Fn(&Target) -> Option<T>) -> Result<T> {
        let picked = self
            .targets
            .iter()
            .filter(|t| self.picked.as_ref() == Some(&t.name));
        match picked.chain(&self.targets).find_map(get) {
            Some(v) => Ok(v),
            None if self.targets.is_empty() && Side::now() == Side::Harness => {
                bail!("no harness target: run `zootr target harness` first")
            }
            None => bail!(
                "no target has a {what}; pass one or add a target in the app ({})",
                config_file()?.display()
            ),
        }
    }

    pub fn save_dir(&self) -> Result<PathBuf> {
        self.first("save folder", |t| t.save_dir.clone())
    }

    /// A slot number under the picked target's save folder, or a path to any
    /// `progress.sav`.
    pub fn save_file(slot: &str) -> Result<PathBuf> {
        match slot.parse::<u8>() {
            Ok(n) => Ok(savefile::slot_file(&Self::load()?.save_dir()?, n)),
            Err(_) => Ok(slot.into()),
        }
    }

    /// The saves to watch: one slot or path, or every slot in the save folder.
    pub fn save_files(slot: Option<&str>) -> Result<Vec<PathBuf>> {
        match slot {
            Some(slot) => Ok(vec![Self::save_file(slot)?]),
            None => savefile::files(&Self::load()?.save_dir()?),
        }
    }

    /// The installed seed's GameData, or the game's own when there's no
    /// target or the target has no seed installed.
    pub fn game_data(romfs: &Romfs) -> Result<GameData> {
        let installed = Self::load()
            .and_then(|c| Ok(c.target()?.mod_dir.join("romfs").join(gamedata::PATH)))
            .and_then(|file| Ok(std::fs::read(file)?));
        match installed {
            Ok(raw) => GameData::parse(&romfs.dicts().decompress(gamedata::PATH, &raw)?),
            Err(_) => GameData::load(romfs),
        }
    }

    /// The picked target, else the first.
    pub fn target(&self) -> Result<Target> {
        self.first("game app", |t| Some(t.clone()))
    }

    /// The target named `name`.
    pub fn named(&self, name: &str) -> Result<&Target> {
        (self.targets.iter().find(|t| t.name == name))
            .with_context(|| format!("No target named {name}"))
    }

    /// The build a seed is made for, short of the dump: `asked` (`--release`,
    /// or a kept seed's), else the picked target's. None leaves it to the
    /// dump's own.
    fn release(&self, asked: Option<Release>) -> Option<Release> {
        asked.or_else(|| self.target().ok()?.release)
    }

    /// The game files a seed is built from out of the dump at `game`, and
    /// the build it's for: [`Config::release`], else the dump's own.
    pub fn seed_romfs(
        &self,
        game: &Path,
        asked: Option<Release>,
        run: &Run,
    ) -> Result<(Romfs, Release)> {
        let romfs = zootr_game::game::prepare(game, self.release(asked), run)?;
        let release = Release::of(romfs.root());
        Ok((romfs, release))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use oot_api::{GotoHyruleCastle, SageOfSpirit};
    use zootr_game::known::{field, item, map, scene};
    use zootr_ids::settings::{ChildStory, Setting};

    /// The app saves its settings while a command adds a target.
    #[test]
    fn edits_at_once_all_land() {
        let dir = scratch::dir("zootr-config-edits-at-once");
        let path = dir.join("config.json");
        std::thread::scope(|s| {
            for thread in 0..4 {
                let path = &path;
                s.spawn(move || {
                    for n in 0..5 {
                        let name = format!("Fake{}", thread * 5 + n);
                        let add = |c: &mut Config| {
                            c.targets.push(target(&name, None));
                            Ok(())
                        };
                        Config::edit_at(path, add).unwrap();
                    }
                });
            }
        });
        let saved = Config::read(&path).unwrap().targets;
        let names: std::collections::BTreeSet<_> = saved.iter().map(|t| &t.name).collect();
        assert_eq!(names.len(), 20);
    }

    /// The one custom files folder from before reads as one mod, on; the
    /// mods switched off stay out of a seed's extras.
    #[test]
    fn mods_stack_and_the_old_folder_reads_as_one() {
        let old = Config::parse(br#"{"overlay": "/fake/mod"}"#).unwrap();
        let one = Overlay {
            path: "/fake/mod".into(),
            on: true,
        };
        assert_eq!(old.draft.overlays, std::slice::from_ref(&one));
        let off = Overlay {
            path: "/fake/off".into(),
            on: false,
        };
        let config = Config {
            draft: Draft {
                overlays: vec![one, off],
                ..Default::default()
            },
            ..Default::default()
        };
        let back = Config::parse(&serde_json::to_vec(&config).unwrap()).unwrap();
        assert_eq!(back.draft.overlays, config.draft.overlays);
        assert_eq!(config.extras().overlays, [PathBuf::from("/fake/mod")]);
    }

    /// Every build shares the file: what only a newer one knows of comes
    /// back out as it went in, and what was dropped for good doesn't.
    #[test]
    fn what_a_newer_build_added_saves_back() {
        let json = br#"{"fake_new": [1], "dev_panel": true,
            "targets": [{"name": "a", "app": "/a", "mod_dir": "/m", "fake_new": 2}]}"#;
        let config = Config::parse(json).unwrap();
        let saved = serde_json::to_value(&config).unwrap();
        assert_eq!(saved["fake_new"], serde_json::json!([1]));
        assert_eq!(saved["targets"][0]["fake_new"], 2);
        assert!(saved.get("dev_panel").is_none());
        assert!(!config.targets[0].export().contains("fake_new"));
    }

    #[test]
    fn extras_carry_the_plando_draft() {
        zootr_game::needs_names!();
        let fixed = Fixed::from([(u64::MAX, item::HOOKSHOT.to_string())]);
        let mut config = Config {
            dev_tools: true,
            test: TestSetup {
                give: vec![item::BOMB.to_string()],
                ..Default::default()
            },
            plandos: BTreeMap::from([("Hookshot".into(), fixed.clone())]),
            ..Default::default()
        };
        assert!(config.extras().place.is_empty(), "a saved plando waits");
        config.draft.place = fixed.clone();
        assert_eq!(config.extras().place, fixed);
        assert_eq!(config.extras().give, [item::BOMB], "the test setup stays");
        assert!(config.extras().exclude.is_empty());
        config.draft.exclude = vec!["FakeCheck".into()];
        assert_eq!(config.extras().exclude, ["FakeCheck"]);
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["place"][u64::MAX.to_string()], item::HOOKSHOT.get());
        assert_eq!(
            json["plandos"]["Hookshot"][u64::MAX.to_string()],
            item::HOOKSHOT.get()
        );
        assert_eq!(serde_json::from_value::<Config>(json).unwrap(), config);
        let bare = serde_json::to_value(Config::default()).unwrap();
        assert!(bare.get("plandos").is_none() && bare.get("place").is_none());
        assert!(bare.get("exclude").is_none(), "an empty list isn't written");
    }

    /// A fresh empty folder under the system temp dir.
    pub(super) fn scratch(name: &str) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-test-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn target(name: &str, save_dir: Option<&str>) -> Target {
        Target {
            name: name.into(),
            app: "/a.app".into(),
            mod_dir: format!("/mods/{name}").into(),
            save_dir: save_dir.map(PathBuf::from),
            ..Default::default()
        }
    }

    #[test]
    fn a_test_setup_is_left_out_until_set_and_becomes_extras() {
        let plain = serde_json::to_value(Config::default()).unwrap();
        assert!(plain.get("test").is_none() && plain.get("saved_tests").is_none());
        let test = TestSetup {
            spawn: Some(format!(
                "{}/{}",
                map::GRAVEYARD_CHILD,
                field::SHADOW_NOCTURNE
            )),
            give: vec![item::GLASS_TRUTH.to_string()],
            defaults: vec!["A=1".into()],
            progress: vec![
                zootr_ids::steps::line(SageOfSpirit::Step02),
                zootr_ids::steps::line(GotoHyruleCastle::Step02),
            ],
            hour: Some(18),
            near: Some(field::NPC_POE.to_string()),
            side: Some(zootr_game::warp::Side::Back),
            arrive: Some(scene::SY_BANC_CHANGE_ARRIVE.to_string()),
            goals: vec!["B=true".into()],
            expect: "a lens".into(),
        };
        let config = Config {
            test: test.clone(),
            saved_tests: BTreeMap::from([("Well".into(), test.clone())]),
            ..Default::default()
        };
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["test"]["side"], "back");
        let back: Config = serde_json::from_value(json).unwrap();
        assert_eq!(back, config);
        let extras = test.extras();
        let unchecked = TestSetup {
            goals: vec![],
            expect: String::new(),
            ..test.clone()
        };
        assert_eq!(
            test.extras(),
            unchecked.extras(),
            "goals never change a seed"
        );
        let only_seed = TestSetup {
            hour: None,
            near: None,
            side: None,
            arrive: None,
            ..unchecked
        };
        assert_eq!(
            TestSetup::from_extras(&extras),
            only_seed,
            "a share code's extras read back as what a seed keeps"
        );
        assert_eq!(extras.spawn, test.spawn);
        assert_eq!((extras.give, extras.defaults), (test.give, test.defaults));
        assert_eq!(extras.progress, test.progress);
        let bare = serde_json::to_value(TestSetup::default()).unwrap();
        assert!(bare.get("progress").is_none());
        let moved = TestSetup {
            progress: vec!["A=B".into()],
            ..Default::default()
        };
        assert!(
            !moved.is_empty(),
            "a test with only steps still changes a game"
        );
        assert_eq!(moved.extras().progress, ["A=B"]);
        assert!(extras.place.is_empty());
        assert!(TestSetup::default().extras().is_empty());
    }

    #[test]
    fn the_save_folder_comes_from_the_picked_target_then_the_first_with_one() {
        let mut config = Config {
            targets: vec![
                target("a", None),
                target("b", Some("/saves")),
                target("c", Some("/picked")),
            ],
            ..Default::default()
        };
        assert_eq!(config.save_dir().unwrap(), Path::new("/saves"));
        config.picked = Some("c".into());
        assert_eq!(config.save_dir().unwrap(), Path::new("/picked"));
        config.picked = Some("a".into());
        assert_eq!(config.save_dir().unwrap(), Path::new("/saves"));
        assert!(Config::default().save_dir().is_err());
    }

    #[test]
    fn a_seed_is_for_the_asked_build_then_the_picked_targets_then_the_dumps() {
        let mut config = Config {
            targets: vec![
                target("a", None),
                Target {
                    release: Some(Release::V100),
                    ..target("b", None)
                },
            ],
            ..Default::default()
        };
        assert_eq!(config.release(None), None, "the first target takes either");
        assert_eq!(config.release(Some(Release::V111)), Some(Release::V111));
        config.picked = Some("b".into());
        assert_eq!(config.release(None), Some(Release::V100));
        assert_eq!(
            config.release(Some(Release::V111)),
            Some(Release::V111),
            "--release wins over the target"
        );
        assert_eq!(Config::default().release(None), None, "no target at all");
    }

    #[test]
    fn round_trips_and_tolerates_missing_fields() {
        let config = Config {
            targets: vec![target("a", Some("/s"))],
            picked: Some("a".into()),
            ..Default::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), config);
        // A file without a settings version is from before it was kept.
        assert_eq!(
            serde_json::from_str::<Config>("{}").unwrap(),
            Config {
                settings_version: SettingsVersion::unwritten(),
                ..Config::default()
            }
        );
        let old = Config::parse(br#"{"romfs": "/dump/romfs"}"#).unwrap();
        assert_eq!(old.game.as_deref(), Some(Path::new("/dump/romfs")));
    }

    #[test]
    fn settings_saved_before_vanilla_defaults_keep_the_randomizers() {
        use zootr_ids::settings::before_vanilla;
        use zootr_ids::settings::favorites::COMFORTS;
        let json = br#"{"settings": {"chests": false}, "favorites": [
            {"name": "F", "time": 0, "settings": {}}
        ]}"#;
        let old = Config::parse(json).unwrap();
        let mut want = before_vanilla();
        want.set(Setting::Chests, false);
        assert_eq!(old.draft.settings, want);
        assert_eq!(old.favorites[0].settings, before_vanilla());
        assert_eq!(old.settings_version, SettingsVersion::CURRENT);
        let saved = serde_json::to_vec(&old).unwrap();
        assert_eq!(Config::parse(&saved).unwrap(), old);
        let new = br#"{"settings_version": 2, "settings": {"chests": true}}"#;
        let new = Config::parse(new).unwrap();
        // Saved before Magic Meter, which its unsaid default
        // pooled the meter as, before the comforts, Biggoron's
        // missing wait and the stones' escape, which every seed had, and
        // before a blast stopped breaking a breakable on its own.
        let mut chests = zootr_ids::settings::Settings::from([
            (Setting::Chests, true.into()),
            (Setting::ShuffleMagicMeter, true.into()),
            (Setting::BiggoronNoClock, true.into()),
            (Setting::ChildStoryNeeds, ChildStory::Stones.into()),
            (Setting::ExplosivesBreakables, true.into()),
        ]);
        chests.extend(COMFORTS.map(|id| (id, true.into())));
        assert_eq!(new.draft.settings, chests);
    }

    #[test]
    fn a_hidden_test_setup_leaves_seeds_alone() {
        let mut config = Config {
            test: TestSetup {
                give: vec!["FakeItem".into()],
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(config.extras().give.is_empty());
        config.dev_tools = true;
        assert_eq!(config.extras().give, ["FakeItem"]);
    }

    #[test]
    fn configs_from_before_the_switch_keep_tools_they_used() {
        let tools = |json: &str| Config::parse(json.as_bytes()).unwrap().dev_tools;
        assert!(!tools("{}"));
        assert!(!tools(r#"{"dev_panel": false}"#));
        assert!(tools(r#"{"dev_panel": true}"#));
        assert!(tools(r#"{"test": {"give": ["FakeItem"]}}"#));
        assert!(tools(r#"{"saved_tests": {"FakeTest": {}}}"#));
        assert!(!tools(r#"{"dev_tools": false, "dev_panel": true}"#));
    }

    /// The Global draft sits in the config's own fields: a saved config
    /// reads and writes back the same, key for key.
    #[test]
    fn a_real_config_keeps_its_shape_around_the_global_draft() {
        let file = serde_json::json!({
            "game": "/fake/oot.nup",
            "settings": { "chests": true, "bridge": "medallions" },
            "settings_version": SettingsVersion::CURRENT,
            "targets": [{ "name": "FakeTarget", "app": "/a.app", "mod_dir": "/mods/a" }],
            "picked": "FakeTarget",
            "place": { u64::MAX.to_string(): "FakeItem" },
            "plandos": { "FakePlando": { "7": "FakeItem" } },
            "colors": { "FakePalette": "random", "FakeOther": { "hex": "#2f8f3a" } },
            "audio": { "tracks": { "FakeTrack": "vanilla" } },
            "overlays": [{ "path": "/fake/mod", "on": true }],
            "favorites": [{ "name": "FakeFavorite", "time": 1, "settings": {} }],
            "tracker": TrackerOptions::default(),
            "dev_tools": true,
            "game_assets": false,
            "no_update_check": false,
            "quick_reports": false,
            "no_randomizer_tab": true,
        });
        let config = Config::parse(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(
            config.draft.place,
            Fixed::from([(u64::MAX, "FakeItem".into())])
        );
        assert!(config.draft.no_randomizer_tab && config.draft.settings.has(Setting::Chests));
        assert_eq!(config.draft.overlays.len(), 1);
        assert_eq!(serde_json::to_value(&config).unwrap(), file);
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let (mut config, saved) = (Config::default(), Config::default());
        let t = target("FakeTarget", None);
        assert_eq!(config.add_imported(t.clone(), &saved), "FakeTarget");
        assert_eq!(config.add_imported(t.clone(), &saved), "FakeTarget 2");
        assert_eq!(config.add_imported(t, &saved), "FakeTarget 3");
        assert_eq!(config.targets.len(), 3);
    }
}

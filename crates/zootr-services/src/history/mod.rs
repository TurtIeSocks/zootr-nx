//! Every seed the app generated, kept in the `history` folder beside the
//! config ([`store`]).

mod compat;
mod installed;
mod marks;
mod store;
mod view;

pub use compat::Unread;
pub use installed::Installed;
pub use marks::Visit;
pub use view::{Summary, View, view};
pub use zootr_seed::tracker::Mark;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::config::Config;
use anyhow::{Context, Result, ensure};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};
use zootr_edits::rescue::record::Rescue;
use zootr_game::game::Release;
use zootr_ids::settings::{self, Settings, SettingsVersion};
use zootr_seed::generate::{Extras, Report};
use zootr_seed::places;

/// Oldest entries past this are dropped. Starred ones count toward it.
const KEEP: usize = 1000;

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// The machine's own game's installed seed. Read any game's with
    /// [`History::installed`].
    installed: Option<u32>,
    /// When `installed` went in, in Unix seconds. A save older than this
    /// was played on another seed. Histories from before it was kept have
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    installed_at: Option<u32>,
    /// The version of zootr-nx that installed it last. Histories from
    /// before it was kept have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    installed_by: Option<String>,
    /// The slots' installed seeds, by game: a machine with several games
    /// installs a seed in each.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    slots: BTreeMap<String, Installed>,
    /// The slot this shell plays ([`crate::turn::slot`]), whose installed
    /// seed [`History::installed`] and [`History::install`] mean. `None`
    /// is the machine's own game.
    #[serde(skip)]
    game: Option<String>,
    /// Oldest first. Read one at a time ([`compat::read`]).
    #[serde(default)]
    pub entries: Vec<Entry>,
    /// Which defaults the entries' settings were saved under. Loading
    /// brings them up to date.
    #[serde(default = "SettingsVersion::unwritten")]
    settings_version: SettingsVersion,
    /// The folder it was loaded from and saves to. `None` for a history
    /// only in memory, which can't be saved.
    #[serde(skip)]
    dir: Option<PathBuf>,
    /// Reports not in their files yet: new seeds', and ones filled in
    /// since loading. Saving writes them.
    #[serde(skip)]
    unsaved: BTreeMap<u32, Report>,
    /// Entries this build can't read, as a newer build saved them. Saving
    /// writes them back untouched ([`compat`]).
    #[serde(skip)]
    foreign: Vec<serde_json::Value>,
    /// The build that last saved the index. Saving records this one, or
    /// keeps the newer one while [`History::foreign`] holds its entries.
    #[serde(default, skip_serializing)]
    written_by: Option<String>,
    /// The seeds runs point at, each with its run's name, which trimming
    /// and Clear pass by and deleting refuses ([`crate::playthroughs`]).
    #[serde(skip)]
    held: BTreeMap<u32, String>,
    /// Why the runs' index wouldn't read, when it wouldn't. Any seed may be a
    /// run's then, so none is trimmed or deleted.
    #[serde(skip)]
    held_unread: Option<String>,
    /// The highest number a seed was given, deleted since or not.
    #[serde(default, skip_serializing_if = "none_given")]
    newest: u32,
    /// Fields a newer build wrote, kept for it.
    #[serde(flatten)]
    other: BTreeMap<String, serde_json::Value>,
}

fn none_given(newest: &u32) -> bool {
    *newest == 0
}

/// What lists and trimming read of a seed's report, kept in the index so
/// they never open the report's file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brief {
    pub seed: u64,
    /// How many spots it has.
    pub chests: u32,
    /// How many of them hold another item than the vanilla game's.
    pub changed: u32,
    /// How many of them weren't shuffled ([`Report::kept`]). `None` for a
    /// seed briefed before it was counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<u32>,
    /// The build of the game it was made for.
    pub release: Release,
    /// What its mods lost to the seed or each other ([`Written`](zootr_seed::generate::Written)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_files: Vec<zootr_content::overlay::ModNote>,
    /// Each gate's goal ([`Report::goals`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<zootr_logic::goals::SeedGoal>,
}

impl From<&Report> for Brief {
    fn from(r: &Report) -> Self {
        Self {
            seed: r.seed,
            chests: r.spots.len() as u32,
            changed: r.changed() as u32,
            kept: Some(r.kept() as u32),
            release: r.written.release,
            custom_files: r.written.custom_files.clone(),
            goals: r.goals.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u32,
    /// Unix seconds.
    pub time: u32,
    pub settings: Settings,
    #[serde(default, skip_serializing_if = "Extras::is_empty")]
    pub extras: Extras,
    #[serde(flatten)]
    pub label: Label,
    /// Its report's head. The whole report is [`History::report`].
    pub brief: Brief,
    /// The player's marks on the check tracker, by spot.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub marks: BTreeMap<u64, Mark>,
    /// The player's guesses at shuffled doors: door id to dungeon id, as
    /// the report's entrances name them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub picks: BTreeMap<String, String>,
    /// When the app first saw each spot checked while running, in Unix
    /// seconds. Spots checked before tracking have none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ticks: BTreeMap<u64, u32>,
    /// The maps Link arrived in while the app watched, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visits: Vec<Visit>,
    /// The black screen rescues the app saw, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rescues: Vec<Rescue>,
    /// The hints the player has read, by their stone's or teller's name.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub read: BTreeSet<String>,
    /// The player keeps it: trimming and Clear pass it by.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starred: bool,
    /// Fields a newer build wrote, kept for it.
    #[serde(flatten)]
    pub other: BTreeMap<String, serde_json::Value>,
}

impl Entry {
    /// `#id`, and its name when it has one.
    pub fn called(&self) -> String {
        match self.label.name.as_str() {
            "" => format!("#{}", self.id),
            name => format!("#{} \"{name}\"", self.id),
        }
    }
}

/// What a seed is for, in the player's words. Both may be blank.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Label {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl History {
    pub fn load() -> Result<Self> {
        Ok(Self {
            game: crate::turn::slot(&Config::load_all()?.turn),
            ..Self::load_from(store::dir()?)?
        })
    }

    /// The history in `dir`, an old `history.json` beside it moved in
    /// first.
    pub fn load_from(dir: PathBuf) -> Result<Self> {
        store::move_old(&dir)?;
        let path = store::index(&dir);
        let history = match std::fs::read(&path) {
            Ok(b) => Self::parse(&b).with_context(|| format!("reading {}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        let (held, held_unread) = match crate::playthroughs::held_beside(&dir) {
            Ok(held) => (held, None),
            Err(e) => {
                log::warn!("keeping every seed: {e:#}");
                (BTreeMap::new(), Some(format!("{e:#}")))
            }
        };
        Ok(Self {
            held,
            held_unread,
            dir: Some(dir),
            ..history
        })
    }

    /// Saved history, brought up to date: older settings, Shuffle items
    /// off as the `vanilla` extra, and the build each seed was made for
    /// kept in its extras ([`History::add`]). Reports catch up as they're
    /// read ([`store::read_report`]).
    fn parse(json: &[u8]) -> Result<Self> {
        let mut history = compat::read(json)?;
        let from = std::mem::take(&mut history.settings_version);
        for e in &mut history.entries {
            e.extras.release.get_or_insert(e.brief.release);
            e.extras.vanilla |= settings::upgrade(&mut e.settings, from);
            settings::keep_deal(&mut e.settings, from);
            e.extras.keep_rules(&e.settings, from);
        }
        Ok(history)
    }

    /// Writes the new reports, then the index, then removes the reports
    /// of seeds gone from it: an index never names a missing report. Only
    /// [`Self::edit`] saves outside tests.
    pub(crate) fn save(&self) -> Result<()> {
        let dir = (self.dir.as_deref()).context("a history only in memory can't be saved")?;
        let ids: Vec<u32> = self.ids().collect();
        for (id, report) in self.unsaved.iter().filter(|(id, _)| ids.contains(id)) {
            store::write_report(dir, *id, report)?;
        }
        store::write_index(dir, &compat::write(self)?)?;
        store::sweep(dir, &ids)
    }

    /// Seed `id`'s whole report, read from its file.
    pub fn report(&self, id: u32) -> Result<Report> {
        self.get(id)?;
        if let Some(report) = self.unsaved.get(&id) {
            return Ok(report.clone());
        }
        let dir = (self.dir.as_deref()).with_context(|| format!("seed {id} has no report"))?;
        store::read_report(dir, id)
    }

    pub fn get(&self, id: u32) -> Result<&Entry> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .with_context(|| self.missing(id))
    }

    /// Why entry `id` can't be had: there's none, or a newer build saved
    /// it.
    fn missing(&self, id: u32) -> String {
        if !self.foreign.iter().any(|raw| compat::id(raw) == Some(id)) {
            return format!("no history entry {id}");
        }
        let by = self.written_by.as_deref().unwrap_or("a newer build");
        format!("seed {id} was saved by zootr-nx {by}: update to open it")
    }

    /// Every entry's id, the ones this build can't read too.
    fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        let foreign = self.foreign.iter().filter_map(compat::id);
        self.entries.iter().map(|e| e.id).chain(foreign)
    }

    /// The seeds a newer build saved that this one can't read, if any.
    pub fn unread(&self) -> Option<Unread> {
        (!self.foreign.is_empty()).then(|| Unread {
            seeds: self.foreign.len() as u32,
            by: self.written_by.clone(),
        })
    }

    /// The folder the history lives in.
    pub fn folder() -> Result<PathBuf> {
        store::dir()
    }

    /// Moves the history folder aside so the next load starts a new one,
    /// for a history no build at hand can read. Gives where it went.
    pub fn set_aside() -> Result<PathBuf> {
        compat::set_aside(&Self::folder()?, now())
    }

    /// Changes the history and saves it, giving what `f` gave. One edit at
    /// a time, over every thread and process: two at once would each save
    /// what they loaded, the last dropping the other's change. An edit
    /// inside `f` waits on itself for ever.
    pub fn edit<T>(f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let game = crate::turn::slot(&Config::load_all()?.turn);
        Self::edit_in(store::dir()?, |history| {
            history.game = game;
            f(history)
        })
    }

    /// [`Self::edit`] on the history in `dir`.
    fn edit_in<T>(dir: PathBuf, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let _one = store::lock(&dir)?;
        let mut history = Self::load_from(dir)?;
        let done = f(&mut history)?;
        history.save()?;
        Ok(done)
    }

    /// Record a seed in the history, as the installed one if `installed`.
    pub fn record(
        settings: Settings,
        extras: Extras,
        label: Label,
        report: Report,
        installed: bool,
    ) -> Result<Summary> {
        Self::edit(|history| {
            let entry = history.add(settings, extras, label, report);
            let (id, summary) = (entry.id, Summary::from(entry));
            if installed {
                history.install(Some(id));
            }
            Ok(summary)
        })
    }

    /// Record a seed. Installing it is up to the caller. Its extras keep
    /// the build it was made for, so a reinstall rebuilds that build
    /// whichever target is picked by then.
    pub fn add(
        &mut self,
        settings: Settings,
        extras: Extras,
        label: Label,
        report: Report,
    ) -> &Entry {
        // Never a deleted seed's number: a run or a boot may still name it.
        let id = self.ids().fold(self.newest, u32::max) + 1;
        self.newest = id;
        let extras = Extras {
            release: Some(report.written.release),
            ..extras
        };
        self.entries.push(Entry {
            id,
            time: now(),
            settings,
            extras,
            label,
            brief: Brief::from(&report),
            marks: BTreeMap::new(),
            picks: BTreeMap::new(),
            ticks: BTreeMap::new(),
            visits: Vec::new(),
            rescues: Vec::new(),
            read: BTreeSet::new(),
            starred: false,
            other: BTreeMap::new(),
        });
        self.unsaved.insert(id, report);
        // The oldest go first, but never a spared one or this one.
        let kept: Vec<u32> = self.spared().chain([id]).collect();
        let mut excess = self.entries.len().saturating_sub(KEEP);
        self.entries.retain(|e| {
            let drop = excess > 0 && !kept.contains(&e.id);
            excess -= usize::from(drop);
            !drop
        });
        self.entries.last().expect("just pushed")
    }

    fn get_mut(&mut self, id: u32) -> Result<&mut Entry> {
        match self.entries.iter().position(|e| e.id == id) {
            Some(i) => Ok(&mut self.entries[i]),
            None => Err(anyhow::anyhow!(self.missing(id))),
        }
    }

    /// Entry `id` in `styled`'s looks from now on: its colors, music,
    /// season and lights. The rest of its extras stay.
    pub fn restyle(&mut self, id: u32, styled: Extras) -> Result<()> {
        let extras = &mut self.get_mut(id)?.extras;
        *extras = Extras {
            colors: styled.colors,
            audio: styled.audio,
            season: styled.season,
            christmas_lights: styled.christmas_lights,
            drafts: styled.drafts,
            ..std::mem::take(extras)
        };
        Ok(())
    }

    pub fn relabel(&mut self, id: u32, label: Label) -> Result<()> {
        self.get_mut(id)?.label = label;
        Ok(())
    }

    /// Places and kinds for a seed saved before they were kept.
    pub fn place(&mut self, id: u32, romfs: &Romfs) -> Result<()> {
        let mut report = self.report(id)?;
        if report.spots.iter().all(|s| s.place.is_empty()) {
            places::fill(romfs, &mut report.spots)?;
        }
        zootr_seed::generate::kind::fill(romfs, &mut report.spots)?;
        self.unsaved.insert(id, report);
        Ok(())
    }

    /// Forget the seeds `ids`, starred ones too, but not an installed one
    /// (any game's): how many it kept for being installed.
    /// A seed a run points at is refused, all of them with it.
    pub fn remove(&mut self, ids: &[u32]) -> Result<usize> {
        if let Some(why) = &self.held_unread {
            anyhow::bail!("Can't tell which seeds belong to a run, so none is deleted: {why}");
        }
        for &id in ids {
            self.get(id)?;
            if let Some(run) = self.held.get(&id) {
                anyhow::bail!("Seed #{id} belongs to the run \"{run}\": delete the run instead");
            }
        }
        let installed: Vec<u32> = self.in_place().collect();
        let kept = ids.iter().filter(|id| installed.contains(id)).count();
        self.entries
            .retain(|e| !ids.contains(&e.id) || installed.contains(&e.id));
        Ok(kept)
    }

    /// Lets seed `id` be deleted, its run being deleted.
    pub(crate) fn let_go(&mut self, id: u32) {
        self.held.remove(&id);
    }

    /// Star the seeds `ids`, or unstar them. Refused whole when it would
    /// star more than [`KEEP`].
    pub fn star(&mut self, ids: &[u32], starred: bool) -> Result<()> {
        for &id in ids {
            self.get(id)?;
        }
        let after = (self.entries.iter())
            .filter(|e| {
                if ids.contains(&e.id) {
                    starred
                } else {
                    e.starred
                }
            })
            .count();
        ensure!(
            !starred || after <= KEEP,
            "History keeps {KEEP} seeds: unstar one first"
        );
        (self.entries.iter_mut())
            .filter(|e| ids.contains(&e.id))
            .for_each(|e| e.starred = starred);
        Ok(())
    }

    /// The seeds trimming and Clear pass by: every game's installed one,
    /// the starred ones, and the ones runs point at, which is every one when
    /// the runs won't read.
    fn spared(&self) -> impl Iterator<Item = u32> + '_ {
        let all = self.held_unread.is_some();
        let starred = (self.entries.iter())
            .filter(move |e| e.starred || all)
            .map(|e| e.id);
        let held = self.held.keys().copied();
        self.in_place().chain(starred).chain(held)
    }

    /// Forget every seed but the spared ones ([`History::spared`]).
    pub fn clear(&mut self) {
        let kept: Vec<u32> = self.spared().collect();
        self.entries.retain(|e| kept.contains(&e.id));
    }
}

/// Now, in Unix seconds.
pub fn now() -> u32 {
    zootr_game::clock::now() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_ids::settings::{Setting, Sizes};
    use zootr_seed::generate::fixture::report;

    #[test]
    fn round_trips_and_tracks_the_installed_seed() {
        let mut history = History::default();
        history.add(
            Settings::new(),
            Extras::default(),
            Label::default(),
            report(u64::MAX),
        );
        let extras = Extras {
            defaults: vec!["A=1".into()],
            ..Default::default()
        };
        let second = history
            .add(
                Settings::from([(Setting::KakarikoGate, true.into())]),
                extras.clone(),
                Label {
                    name: "Gifts".into(),
                    note: String::new(),
                },
                report(7),
            )
            .id;
        let kept = Extras {
            release: Some(Release::V111),
            ..extras
        };
        assert_eq!(history.get(second).unwrap().extras, kept, "with its build");
        assert_eq!(history.installed, None);
        history.installed = Some(second);
        let dir = store::tests::temp("round-trip");
        history.dir = Some(dir.to_path_buf());
        history.save().unwrap();
        let back = History::load_from(dir.to_path_buf()).unwrap();
        assert_eq!(back.entries, history.entries);
        assert_eq!(back.installed, history.installed);
        assert_eq!(back.report(second).unwrap(), store::tests::filled(7));
        let view = history.view();
        assert_eq!(view.entries[0].seed, "7");
        assert_eq!(view.installed.unwrap().changed, 1);
        assert_eq!(view.entries[0].label.name, "Gifts");
        assert_eq!(view.entries[1].label, Label::default());
        assert_eq!((view.entries[0].test, view.entries[1].test), (true, false));
    }

    #[test]
    fn saving_writes_new_reports_but_not_a_removed_seeds() {
        let dir = store::tests::temp("save-reports");
        let mut history = History::load_from(dir.to_path_buf()).unwrap();
        for seed in [5, 6] {
            history.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
        }
        history.remove(&[1]).unwrap();
        history.save().unwrap();
        assert!(!dir.join("reports/1.json.zst").exists());
        assert!(dir.join("reports/2.json.zst").exists());
        let back = History::load_from(dir.to_path_buf()).unwrap();
        assert_eq!(back.report(2).unwrap().seed, 6);
        assert!(back.report(1).is_err(), "gone with its entry");
        assert!(History::default().save().is_err(), "only in memory");
    }

    #[test]
    fn edits_at_once_all_land() {
        let dir = store::tests::temp("edits-at-once");
        let add = |seed| {
            let new = (Settings::new(), Extras::default(), Label::default());
            History::edit_in(dir.to_path_buf(), |h| {
                Ok(h.add(new.0, new.1, new.2, report(seed)).id)
            })
        };
        std::thread::scope(|s| {
            for thread in 0..4 {
                s.spawn(move || {
                    for n in 0..5 {
                        add(thread * 5 + n).unwrap();
                    }
                });
            }
        });
        let back = History::load_from(dir.to_path_buf()).unwrap();
        let seeds: BTreeSet<u64> = back.entries.iter().map(|e| e.brief.seed).collect();
        assert_eq!(seeds, (0..20).collect());
    }

    #[test]
    fn a_label_is_flat_optional_and_editable() {
        let mut history = History::default();
        history.add(
            Settings::new(),
            Extras::default(),
            Label::default(),
            report(7),
        );
        let json = serde_json::to_value(&history).unwrap();
        assert!(json["entries"][0].get("name").is_none());
        let label = Label {
            name: "Saria's Hookshot".into(),
            note: "Q31".into(),
        };
        history.relabel(1, label.clone()).unwrap();
        assert!(history.relabel(2, label.clone()).is_err());
        let json = serde_json::to_value(&history).unwrap();
        assert_eq!(json["entries"][0]["note"], "Q31");
        let back: History = serde_json::from_value(json).unwrap();
        assert_eq!(back.entries[0].label, label);
    }

    #[test]
    fn deleting_spares_the_installed_seed() {
        let mut history = History::default();
        for seed in 0..4 {
            history.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
        }
        history.installed = Some(2);
        assert!(history.remove(&[1, 9]).is_err(), "an unknown id");
        assert_eq!(history.entries.len(), 4, "refused whole");
        history.star(&[3], true).unwrap();
        assert_eq!(history.remove(&[1, 2]).unwrap(), 1);
        let ids = |h: &History| h.entries.iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(ids(&history), [2, 3, 4]);
        history.clear();
        assert_eq!(ids(&history), [2, 3], "Clear spares installed and starred");
        assert_eq!(history.remove(&[3]).unwrap(), 0, "a starred one when asked");
        assert_eq!(ids(&history), [2]);
    }

    /// Runs and boots name a seed by its number: a new seed under a deleted
    /// one's would pass for it.
    #[test]
    fn a_deleted_seeds_number_is_never_given_again() {
        let mut history = History::default();
        let add = |history: &mut History| {
            let blank = (Settings::new(), Extras::default(), Label::default());
            history.add(blank.0, blank.1, blank.2, report(1)).id
        };
        assert_eq!((add(&mut history), add(&mut history)), (1, 2));
        history.remove(&[2]).unwrap();
        let mut history = History::parse(&compat::write(&history).unwrap()).unwrap();
        assert_eq!(add(&mut history), 3);
    }

    #[test]
    fn stars_round_trip_and_stop_at_the_cap() {
        let mut history = History::default();
        for seed in 0..KEEP as u64 + 1 {
            history.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
        }
        let json = serde_json::to_value(&history).unwrap();
        assert!(
            json["entries"][0].get("starred").is_none(),
            "left out when off"
        );
        let all: Vec<u32> = history.entries.iter().map(|e| e.id).collect();
        assert_eq!(all.len(), KEEP);
        history.star(&all, true).unwrap();
        let newest = (history.add(
            Settings::new(),
            Extras::default(),
            Label::default(),
            report(0),
        ))
        .id;
        let err = history.star(&[newest], true).unwrap_err().to_string();
        assert_eq!(err, format!("History keeps {KEEP} seeds: unstar one first"));
        history.star(&all[1..2], false).unwrap();
        history.star(&[newest], true).unwrap();
        assert!(history.star(&[9999], true).is_err());
        let back = History::parse(&serde_json::to_vec(&history).unwrap()).unwrap();
        assert!(back.entries[0].starred && !back.entries[1].starred);
        assert!(Summary::from(&back.entries[0]).starred);
    }

    #[test]
    fn keeps_the_newest_entries() {
        let mut history = History::default();
        for seed in 0..KEEP as u64 + 5 {
            history.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
        }
        assert_eq!(history.entries.len(), KEEP);
        assert_eq!(history.entries[0].brief.seed, 5);
    }

    #[test]
    fn trimming_spares_the_installed_seed() {
        let mut history = History::default();
        let add = |history: &mut History, seed| {
            let entry = history.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
            entry.id
        };
        let first = add(&mut history, 0);
        history.install(Some(first));
        for seed in 1..=KEEP as u64 + 5 {
            add(&mut history, seed);
        }
        assert_eq!(history.entries.len(), KEEP);
        assert_eq!(history.entries[0].id, first);
        assert_eq!(history.entries[1].brief.seed, 7);
        assert!(history.view().installed.is_some());
    }

    /// A seed a run points at stays through the trim and Clear, read from
    /// the runs' index beside the history's folder.
    #[test]
    fn trimming_spares_the_seeds_runs_point_at() {
        let dir = store::tests::temp("held");
        std::fs::create_dir_all(dir.join("playthroughs")).unwrap();
        std::fs::write(
            dir.join("playthroughs").join("index.json"),
            br#"{"runs": [{"seed": "1"}, {"name": "FakeNew"}]}"#,
        )
        .unwrap();
        let mut history = History::load_from(dir.join("history")).unwrap();
        let first = (history.add(
            Settings::new(),
            Extras::default(),
            Label::default(),
            report(0),
        ))
        .id;
        assert_eq!(first, 1);
        for seed in 1..=KEEP as u64 + 5 {
            history.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
        }
        assert_eq!(history.entries[0].id, first, "a run points at it");
        history.clear();
        assert_eq!(history.entries.len(), 1);
    }

    /// With the runs' index damaged, any seed could be a run's.
    #[test]
    fn a_runs_index_that_wont_read_keeps_every_seed() {
        let dir = store::tests::temp("held-damaged");
        std::fs::create_dir_all(dir.join("playthroughs")).unwrap();
        std::fs::write(dir.join("playthroughs").join("index.json"), "{\"runs\": [").unwrap();
        let mut history = History::load_from(dir.join("history")).unwrap();
        for seed in 0..KEEP as u64 + 5 {
            history.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
        }
        history.clear();
        assert_eq!(history.entries.len(), KEEP + 5, "none trimmed or cleared");
        assert!(history.remove(&[1]).is_err());
    }

    /// Deleting a seed a run points at is refused, naming the run, and
    /// leaves the rest as they were.
    #[test]
    fn deleting_a_seed_a_run_points_at_is_refused() {
        let dir = store::tests::temp("held-delete");
        std::fs::create_dir_all(dir.join("playthroughs")).unwrap();
        std::fs::write(
            dir.join("playthroughs").join("index.json"),
            br#"{"runs": [{"seed": "1", "name": "FakeRun"}]}"#,
        )
        .unwrap();
        let mut history = History::load_from(dir.join("history")).unwrap();
        for seed in [1, 2] {
            history.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            );
        }
        let err = history.remove(&[2, 1]).unwrap_err().to_string();
        assert!(err.contains("FakeRun"), "{err}");
        assert_eq!(history.entries.len(), 2, "nothing deleted");
        history.let_go(1);
        assert_eq!(history.remove(&[1]).unwrap(), 0, "once its run lets it go");
    }

    #[test]
    fn trimming_spares_starred_seeds_and_the_newest() {
        let mut history = History::default();
        let add = |h: &mut History, seed| {
            (h.add(
                Settings::new(),
                Extras::default(),
                Label::default(),
                report(seed),
            ))
            .id
        };
        let first = add(&mut history, 0);
        history.star(&[first], true).unwrap();
        for seed in 1..=KEEP as u64 + 5 {
            add(&mut history, seed);
        }
        assert_eq!(history.entries.len(), KEEP);
        assert_eq!(history.entries[0].id, first, "starred");
        // Every seed starred: a new one still goes in, and stays while newest.
        let ids: Vec<u32> = history.entries.iter().map(|e| e.id).collect();
        history.star(&ids, true).unwrap();
        let newest = add(&mut history, 999);
        assert_eq!(history.entries.len(), KEEP + 1);
        assert_eq!(history.entries.last().unwrap().id, newest);
        let next = add(&mut history, 1000);
        assert_eq!(
            history.entries.len(),
            KEEP + 1,
            "the last unstarred one went"
        );
        assert!(history.get(newest).is_err() && history.get(next).is_ok());
    }

    #[test]
    fn entries_saved_before_vanilla_defaults_keep_the_randomizers() {
        let mut history = History::default();
        history.add(
            Settings::new(),
            Extras::default(),
            Label::default(),
            report(7),
        );
        let mut json = serde_json::to_value(&history).unwrap();
        let current = zootr_ids::settings::SettingsVersion::CURRENT;
        assert_eq!(
            json["settings_version"],
            serde_json::to_value(current).unwrap()
        );
        let current = History::parse(json.to_string().as_bytes()).unwrap();
        assert_eq!(current.entries[0].settings, Settings::new());
        json.as_object_mut().unwrap().remove("settings_version");
        let old = History::parse(json.to_string().as_bytes()).unwrap();
        let mut want = zootr_ids::settings::before_vanilla();
        // A preset takes today's packs and ReDeads, and a made seed keeps its
        // own.
        assert!(!want.has(Setting::PackSizes));
        want.set(Setting::PackSizes, Sizes::Vanilla);
        want.set(Setting::RedeadsNeedSunsSong, true);
        assert_eq!(old.entries[0].settings, want);
        assert!(!old.entries[0].extras.vanilla);
        assert!(!current.entries[0].extras.boss_moat);
        assert!(old.entries[0].extras.boss_moat, "dealt under the bosses");
    }

    /// A seed made while a Closed door asked for no song keeps its door, its
    /// stones and the bosses its adult story had.
    #[test]
    fn a_seed_from_before_the_held_song_keeps_its_door() {
        use zootr_ids::settings::{ChildStory, SettingsVersion};
        let mut history = History::default();
        let closed = Settings::from([(Setting::Chests, true.into())]);
        let extras = Extras::default();
        history.add(closed, extras, Label::default(), report(7));
        let mut json = serde_json::to_value(&history).unwrap();
        let current = History::parse(json.to_string().as_bytes()).unwrap();
        assert!(!current.entries[0].extras.songless_door);
        json["settings_version"] = serde_json::to_value(SettingsVersion::MOAT_STONES).unwrap();
        let old = History::parse(json.to_string().as_bytes()).unwrap();
        let entry = &old.entries[0];
        assert!(entry.extras.songless_door && !entry.extras.boss_moat);
        let child = entry.settings.get(Setting::ChildStoryNeeds).unwrap();
        assert_eq!(child, ChildStory::Stones.word());
        assert!(entry.settings.get(Setting::AdultStoryNeeds).is_none());
    }

    #[test]
    fn a_restyled_seed_takes_every_look_and_nothing_else() {
        use zootr_cosmetics::season::Pick;
        let mut history = History::default();
        let extras = Extras {
            vanilla: true,
            ..Default::default()
        };
        history.add(Settings::new(), extras, Label::default(), report(7));
        let drafts = zootr_seed::generate::Drafts {
            season: Pick::Winter,
            christmas_lights: true,
            ..Default::default()
        };
        let styled = Extras::default().styled(drafts.clone(), 7).unwrap();
        history.restyle(1, styled.clone()).unwrap();
        let extras = &history.entries[0].extras;
        assert_eq!((&extras.drafts, extras.season), (&drafts, styled.season));
        assert!(extras.christmas_lights);
        assert!(extras.vanilla && extras.release.is_some());
    }

    #[test]
    fn seeds_that_shuffled_nothing_keep_their_items() {
        let mut history = History::default();
        let extras = Extras {
            vanilla: true,
            ..Default::default()
        };
        history.add(Settings::new(), extras, Label::default(), report(7));
        let json = serde_json::to_value(&history).unwrap();
        let e = &History::parse(json.to_string().as_bytes()).unwrap().entries[0];
        assert!(e.extras.vanilla, "the extra round-trips");
        assert_eq!(e.extras.release, Some(Release::V111), "its build kept");
        // Saved while Shuffle items was a setting, off by default (#531).
        let parsed = |entry: serde_json::Value| {
            let mut json = json.clone();
            json["settings_version"] = 2.into();
            json["entries"][0]["extras"] = serde_json::json!({});
            json["entries"][0]["settings"] = entry;
            let e = History::parse(json.to_string().as_bytes()).unwrap().entries[0].clone();
            assert!(e.settings.iter().all(|(id, _)| id != "shuffle-items"));
            e.extras.vanilla
        };
        assert!(parsed(serde_json::json!({ "chests": true })));
        assert!(!parsed(serde_json::json!({ "shuffle-items": true })));
    }

    #[test]
    fn a_seed_keeps_the_build_it_was_made_for_and_old_ones_gain_it() {
        let mut history = History::default();
        let mut base = report(7);
        base.written.release = Release::V100;
        let asked = Extras {
            release: Some(Release::V111),
            ..Default::default()
        };
        let e = history.add(Settings::new(), asked, Label::default(), base);
        assert_eq!(
            e.extras.release,
            Some(Release::V100),
            "the build it was made for"
        );
        assert!(!Summary::from(e).test, "a build isn't a test setup");
        let mut json = serde_json::to_value(&history).unwrap();
        json["entries"][0]["extras"] = serde_json::json!({});
        let old = History::parse(json.to_string().as_bytes()).unwrap();
        assert_eq!(old.entries[0].extras.release, Some(Release::V100));
    }
}

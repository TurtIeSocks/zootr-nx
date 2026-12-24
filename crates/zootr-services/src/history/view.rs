//! What the app's seed list sees of the history: a [`Summary`] per seed,
//! read again only once the index changes.

use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

use anyhow::{Context, Result};
use serde::Serialize;

use super::{Entry, History, Label, store};
use zootr_edits::rescue::record::Note;
use zootr_game::game::Release;
use zootr_ids::settings::Settings;
use zootr_seed::generate::Extras;
use zootr_seed::icons::icons;
use zootr_seed::share;
use zootr_seed::shuffle::Fixed;

/// An entry without its spots, for lists.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Summary {
    pub id: u32,
    pub(super) time: u32,
    pub(super) seed: String,
    /// Stand-ins for the seed, settings and extras together.
    pub(super) icons: Vec<String>,
    /// The seed, settings and extras as one line to share.
    pub(super) share: String,
    pub(super) settings: Settings,
    pub(super) label: Label,
    pub(super) chests: u32,
    pub(super) changed: u32,
    /// Of `chests`, how many weren't shuffled. `None` for an older seed.
    pub(super) kept: Option<u32>,
    /// Built with a test setup: a spawn, items, flags or quest steps.
    pub(super) test: bool,
    /// Built with a plando: items pinned to checks.
    pub(super) plando: bool,
    /// The slot, for a seed opened from an Archipelago `.apznx`.
    pub(super) ap_slot: Option<String>,
    /// The room's server, when the `.apznx` came from its room page.
    pub(super) ap_server: Option<String>,
    /// The slot plays DeathLink.
    pub(super) death_link: bool,
    /// The AP contract an Archipelago seed was made under, when it carries
    /// one: an update under another can't carry its game on.
    pub(super) ap_compat: Option<u32>,
    /// The build of the game the seed was made for.
    pub(super) release: Release,
    /// The colors as the Colors pane asked for them ([`Extras::asked`]).
    pub(super) colors: zootr_cosmetics::colors::Draft,
    /// The music as the Audio pane asked for it.
    pub(super) audio: zootr_cosmetics::audio::Draft,
    /// The season as the Colors pane asked for it.
    pub(super) season: zootr_cosmetics::season::Pick,
    /// Whether it hangs Christmas lights in the towns.
    pub(super) christmas_lights: bool,
    /// The plando: chest hash to the item it holds.
    #[cfg_attr(feature = "specta", specta(type = std::collections::BTreeMap<String, String>))]
    pub(super) place: Fixed,
    /// The exclusion list: checks by name that hold filler only.
    pub(super) exclude: Vec<String>,
    /// The player keeps it from trimming and Clear.
    pub(super) starred: bool,
    /// The black screen rescues the app saw on it, oldest first.
    pub(super) rescues: Vec<Note>,
    /// What its mods lost to the seed or each other.
    pub(super) custom_files: Vec<zootr_content::overlay::ModNote>,
    /// Each gate's goal, Random's as rolled.
    pub(super) goals: Vec<zootr_logic::goals::SeedGoal>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct View {
    pub(super) installed: Option<Summary>,
    /// Newest first.
    pub(super) entries: Vec<Summary>,
    /// Seeds a newer build saved that this one can't read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) unread: Option<super::Unread>,
    /// The installed seed is from Archipelago and another version installed
    /// it, under the AP contract this one carries on: Play reinstalls it
    /// first, so its mod is this version's.
    pub(super) ap_refresh: bool,
}

impl From<&Entry> for Summary {
    fn from(e: &Entry) -> Self {
        let asked = e.extras.asked();
        let share = share::encode(e.brief.seed, &e.settings, &e.extras);
        let called = e.called();
        Self {
            id: e.id,
            time: e.time,
            seed: e.brief.seed.to_string(),
            icons: icons(e.brief.seed, &e.settings, &e.extras),
            rescues: e.rescues.iter().map(|r| r.note(&called, &share)).collect(),
            share,
            settings: e.settings.clone(),
            label: e.label.clone(),
            chests: e.brief.chests,
            changed: e.brief.changed,
            kept: e.brief.kept,
            test: !Extras {
                place: Fixed::new(),
                exclude: vec![],
                ap: None,
                release: None,
                ..e.extras.cosmetic_free()
            }
            .is_empty(),
            plando: !e.extras.place.is_empty(),
            ap_slot: e.extras.ap.as_ref().map(|a| a.slot.clone()),
            ap_server: (e.extras.ap.as_ref())
                .map(|a| a.server.clone())
                .filter(|s| !s.is_empty()),
            death_link: e.extras.ap.as_ref().is_some_and(|a| a.death_link),
            ap_compat: e.extras.ap.as_ref().and_then(|a| a.compat),
            release: e.brief.release,
            colors: asked.colors,
            audio: asked.audio,
            season: asked.season,
            christmas_lights: asked.christmas_lights,
            place: e.extras.place.clone(),
            exclude: e.extras.exclude.clone(),
            starred: e.starred,
            custom_files: e.brief.custom_files.clone(),
            goals: e.brief.goals.clone(),
        }
    }
}

/// A file's modified time and length, or `None` when it's missing: what
/// changes when it's written.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Result<Stamp> {
    match std::fs::metadata(path) {
        Ok(m) => Ok(Some((m.modified()?, m.len()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// The saved history's [`View`], parsed again only once the index
/// changes: the app's seed list polls this every few seconds.
pub fn view() -> Result<View> {
    static KEPT: Mutex<Option<(Stamp, View)>> = Mutex::new(None);
    kept(&KEPT, &store::index(&store::dir()?), || {
        Ok(History::load()?.view())
    })
}

/// What `load` gives for `path`, kept in `slot` until `path` changes.
fn kept<V: Clone>(
    slot: &Mutex<Option<(Stamp, V)>>,
    path: &Path,
    load: impl FnOnce() -> Result<V>,
) -> Result<V> {
    let now = stamp(path)?;
    let mut slot = slot.lock().unwrap();
    if let Some((was, v)) = slot.as_ref()
        && *was == now
    {
        return Ok(v.clone());
    }
    let v = load()?;
    *slot = Some((now, v.clone()));
    Ok(v)
}

impl History {
    pub fn view(&self) -> View {
        let installed = self.installed();
        let entry = installed.id.and_then(|id| self.get(id).ok());
        View {
            installed: entry.map(Summary::from),
            entries: self.entries.iter().rev().map(Summary::from).collect(),
            unread: self.unread(),
            ap_refresh: entry.is_some_and(|e| ap_refresh(e, installed.by.as_deref())),
        }
    }
}

/// Whether Play reinstalls `entry`, installed by version `by`: an AP seed
/// this version carries on, installed by another.
fn ap_refresh(entry: &Entry, by: Option<&str>) -> bool {
    let carries = (entry.extras.ap.as_ref()).is_some_and(|ap| ap.check_compat().is_ok());
    carries && by != Some(env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::BTreeMap;

    use super::*;
    use zootr_game::known::item;
    use zootr_seed::generate::fixture::report;

    #[test]
    fn a_kept_view_is_read_again_only_once_the_file_changes() {
        let path = scratch::dir("zootr-kept");
        std::fs::write(&path, "a").unwrap();
        let (slot, loads) = (Mutex::new(None), Cell::new(0));
        let load = || {
            loads.set(loads.get() + 1);
            Ok(loads.get())
        };
        assert_eq!(kept(&slot, &path, load).unwrap(), 1);
        assert_eq!(kept(&slot, &path, load).unwrap(), 1);
        std::fs::write(&path, "ab").unwrap();
        assert_eq!(kept(&slot, &path, load).unwrap(), 2);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(kept(&slot, &path, load).unwrap(), 3);
        assert_eq!(kept(&slot, &path, load).unwrap(), 3);
    }

    #[test]
    fn a_plando_badges_apart_from_a_test_setup() {
        let flags = |extras: Extras| {
            let mut history = History::default();
            history.add(Settings::new(), extras, Label::default(), report(1));
            let s = Summary::from(&history.entries[0]);
            (s.test, s.plando)
        };
        let listed = Extras {
            exclude: vec!["FakeCheck".into()],
            ..Default::default()
        };
        assert_eq!(flags(listed), (false, false), "a list isn't a test");
        let place = Fixed::from([(1, item::HOOKSHOT.to_string())]);
        let give = vec![item::BOMB.to_string()];
        assert_eq!(flags(Extras::default()), (false, false));
        let painted = Extras::default().styled(
            zootr_seed::generate::Drafts {
                colors: [(
                    "hair".into(),
                    zootr_cosmetics::colors::Pick::Mode(zootr_cosmetics::colors::Mode::Random),
                )]
                .into(),
                ..Default::default()
            },
            1,
        );
        assert_eq!(
            flags(painted.unwrap()),
            (false, false),
            "colors aren't a test"
        );
        let plando = Extras {
            place: place.clone(),
            ..Default::default()
        };
        assert_eq!(flags(plando), (false, true));
        let both = Extras {
            place,
            give: give.clone(),
            ..Default::default()
        };
        assert_eq!(flags(both), (true, true));
        assert_eq!(
            flags(Extras {
                give,
                ..Default::default()
            }),
            (true, false)
        );
    }

    /// An AP seed under the AP contract `compat`.
    fn fake_ap(compat: Option<u32>) -> zootr_ap::ApSeed {
        zootr_ap::ApSeed {
            world_version: String::new(),
            compat,
            settings: Settings::new(),
            seed: 1,
            slot: "FakeSlot".into(),
            player: 1,
            server: "FakeRoom:38281".into(),
            start: vec![],
            death_link: true,
            players: BTreeMap::new(),
            placements: BTreeMap::new(),
            hints: vec![],
            dedicated: vec![],
            rolls: Default::default(),
        }
    }

    #[test]
    fn an_ap_seed_carries_its_slot_and_death_link_and_isnt_a_test() {
        let mut history = History::default();
        let ap = Extras::ap(fake_ap(None));
        history.add(Settings::new(), ap, Label::default(), report(1));
        let s = Summary::from(&history.entries[0]);
        assert_eq!((s.test, s.ap_slot.as_deref()), (false, Some("FakeSlot")));
        assert_eq!(s.ap_server.as_deref(), Some("FakeRoom:38281"));
        assert!(s.death_link, "the slot's DeathLink");
    }

    #[test]
    fn play_reinstalls_an_ap_seed_another_version_installed_under_this_contract() {
        use zootr_ap::AP_COMPAT;
        let refresh = |extras: Extras, by: Option<&str>| {
            let mut history = History::default();
            history.add(Settings::new(), extras, Label::default(), report(1));
            history.install(Some(1));
            history.installed_by = by.map(Into::into);
            history.view().ap_refresh
        };
        let this = Some(env!("CARGO_PKG_VERSION"));
        let ap = |compat| Extras::ap(fake_ap(Some(compat)));
        assert!(refresh(ap(AP_COMPAT), Some("0.4.0")));
        assert!(refresh(ap(AP_COMPAT), None), "a history from before it");
        assert!(!refresh(ap(AP_COMPAT), this));
        assert!(
            !refresh(ap(AP_COMPAT + 1), Some("0.4.0")),
            "can't carry it on"
        );
        assert!(!refresh(Extras::default(), Some("0.4.0")), "not from AP");
    }
}

//! The Checks tab: the installed seed's checks and shuffled doors, kept
//! current by the watcher, where each stands in logic, the player's
//! marks and picks, and the seed's gossip stones.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr::ap::client::{Elsewhere, Note, RoomHint};
use zootr::config::Config;
use zootr::generate::{Held, Report};
use zootr::history::{Entry, History, Mark};
use zootr::inventory;
use zootr::savefile::{self, Change};
use zootr::standing::{CheckStatus, Details, Standing};
use zootr::tracker::stones::{self, Stone, StoneRead};
use zootr::tracker::{self, By, DoorRow, Flips, Row, Tracker};
use zootr_live::live::Baseline;

use crate::live_tab::Live;
use crate::{Res, blocking, edit_history, romfs};

/// A spot checked or unchecked in the installed seed.
#[derive(Clone, Serialize, Type)]
pub(crate) struct ChecksEvent {
    hash: String,
    checked: bool,
    /// Who checked it, when Link's game didn't.
    by: Option<By>,
    /// When it ticked, in Unix seconds. None once unchecked.
    ticked: Option<u32>,
}

/// The Archipelago room's hints at the installed seed's checks, and at
/// its items in other worlds, all of them.
#[derive(Clone, Serialize, Type)]
pub(crate) struct RoomHintsEvent {
    hints: Vec<RoomHint>,
    elsewhere: Vec<Elsewhere>,
}

impl tauri_specta::Event for RoomHintsEvent {
    const NAME: &'static str = "room-hints-event";
}

impl tauri_specta::Event for ChecksEvent {
    const NAME: &'static str = "checks-event";
}

/// The installed seed's doors, once one is revealed or hidden again.
#[derive(Clone, Serialize, Type)]
pub(crate) struct DoorsEvent {
    doors: Vec<DoorRow>,
}

impl tauri_specta::Event for DoorsEvent {
    const NAME: &'static str = "doors-event";
}

/// A gossip stone of the installed seed read in the game, and its hint.
#[derive(Clone, Serialize, Type)]
pub(crate) struct StoneReadEvent {
    name: String,
    hint: StoneRead,
}

impl tauri_specta::Event for StoneReadEvent {
    const NAME: &'static str = "stone-read-event";
}

/// Checks of the installed seed whose standing in logic changed.
#[derive(Clone, Serialize, Type)]
pub(crate) struct StandingEvent {
    statuses: Vec<StatusOf>,
}

#[derive(Clone, Serialize, Type)]
struct StatusOf {
    hash: String,
    status: CheckStatus,
}

impl tauri_specta::Event for StandingEvent {
    const NAME: &'static str = "standing-event";
}

#[derive(Serialize, Type)]
pub(crate) struct ChecksState {
    /// The installed seed's history entry, if one is installed.
    id: Option<u32>,
    rows: Vec<Row>,
    /// Its shuffled doors, none with the setting off.
    doors: Vec<DoorRow>,
    /// What Link starts with, which a check's rule marks.
    start: Vec<Held>,
    /// Its gossip stones, none without stone hints.
    stones: Vec<Stone>,
    /// The room's hints at its items in other worlds.
    elsewhere: Vec<Elsewhere>,
}

/// The installed seed's tracker and logic, kept current by the watcher's
/// rows, and what the Archipelago room said about it.
#[derive(Default)]
pub(crate) struct Checks(Mutex<Option<Seed>>, Mutex<Room>);

/// What the Archipelago room said about the installed seed, kept for a
/// tracker built after it said it.
#[derive(Default)]
struct Room {
    checked: BTreeSet<u64>,
    hints: Vec<RoomHint>,
    elsewhere: Vec<Elsewhere>,
}

pub(crate) struct Seed {
    id: u32,
    tracker: Tracker,
    report: Report,
    /// Where each gossip stone stands, by name.
    stands: BTreeMap<String, String>,
    /// None when its logic couldn't be built: every check shows unknown.
    standing: Option<Standing>,
}

impl Seed {
    /// Builds its logic again for the doors as the player knows them now,
    /// reading what Link holds from `value`.
    fn stand(&mut self, app: &AppHandle, entry: &Entry, value: impl Fn(u32) -> Option<u32>) {
        let built = (|| -> anyhow::Result<Standing> {
            let config = Config::load()?;
            let doors = self.tracker.door_rows(entry, &self.report);
            let known: Vec<(&str, &str)> = (doors.iter())
                .filter_map(|d| {
                    Some((
                        d.id.as_str(),
                        d.found.as_ref().or(d.pick.as_ref())?.as_str(),
                    ))
                })
                .collect();
            let romfs = romfs(&config)?;
            let gd = app.state::<Live>().gamedata(&config)?;
            Standing::known(
                &romfs,
                entry.brief.seed,
                &entry.settings,
                &entry.extras,
                &known,
                &self.report.spawns,
                &gd,
            )
        })();
        self.standing = match built {
            Ok(mut s) => {
                s.load(value);
                Some(s)
            }
            Err(e) => {
                eprintln!("zootr-app: no logic for seed {}: {e:#}", self.id);
                None
            }
        };
    }

    /// Sends what `flips` changed: doors, checks, stones read, and logic
    /// again when Link's `held` items or the checks moved. Checks `live`
    /// are stamped with the time they ticked, else none: they were done
    /// while nothing watched.
    fn flipped(&mut self, app: &AppHandle, flips: &Flips, held: bool, live: bool) {
        if flips.doors
            && let Ok(history) = History::load()
            && let Ok(entry) = history.get(self.id)
        {
            let _ = DoorsEvent {
                doors: self.tracker.door_rows(entry, &self.report),
            }
            .emit(app);
            self.restand(app, entry);
        }
        let at = self.tick(flips, live);
        send(app, flips, None, at);
        for name in &flips.stones {
            let hint = self.report.stones.iter().find(|h| &h.name == name);
            if let Some(hint) = hint {
                let _ = StoneReadEvent {
                    name: name.clone(),
                    hint: hint.into(),
                }
                .emit(app);
            }
        }
        if held || flips.doors || !flips.checked.is_empty() || !flips.unchecked.is_empty() {
            self.update(app);
        }
    }

    /// Asks logic again, and sends what changed.
    fn update(&mut self, app: &AppHandle) {
        let Some(s) = &mut self.standing else {
            return;
        };
        let changed = s.update(
            &self.report.start.items,
            &self.report.spots,
            self.tracker.checked(),
        );
        if changed.is_empty() {
            return;
        }
        let statuses = (changed.into_iter())
            .map(|(hash, status)| StatusOf {
                hash: hash.to_string(),
                status,
            })
            .collect();
        let _ = StandingEvent { statuses }.emit(app);
    }
}

impl Checks {
    /// Builds the tracker for a newly installed seed from the last save,
    /// first finding places for a seed saved before they were kept.
    pub(crate) fn state(&self, app: &AppHandle) -> anyhow::Result<ChecksState> {
        let mut history = History::load()?;
        let elsewhere = self.1.lock().unwrap().elsewhere.clone();
        let Some(id) = history.installed().id else {
            *self.0.lock().unwrap() = None;
            return Ok(ChecksState {
                id: None,
                rows: vec![],
                doors: vec![],
                start: vec![],
                stones: vec![],
                elsewhere,
            });
        };
        let mut seed = self.0.lock().unwrap();
        if seed.as_ref().is_none_or(|s| s.id != id) {
            let config = Config::load()?;
            let mut report = history.report(id)?;
            let unplaced = report.spots.iter().all(|s| s.place.is_empty());
            if unplaced || report.spots.iter().any(|s| s.kind.is_none()) {
                history.place(id, &romfs(&config)?)?;
                history.save()?;
                report = history.report(id)?;
            }
            let gd = app.state::<Live>().gamedata(&config)?;
            let mut tracker = (Tracker::new(&gd, &report.spots)?)
                .with_doors(&report.entrances)
                .with_stones(&report.stones);
            // Only a save played since this seed went in: an older one
            // holds another seed's checks.
            let since = history.installed().at;
            let save = match savefile::newest_since(&config.save_dir()?, since)? {
                Some(path) => Some(savefile::load(&path)?),
                None => None,
            };
            if let Some(save) = &save {
                tracker.load(tracker::in_save(save));
            }
            {
                let room = self.1.lock().unwrap();
                tracker.room(room.checked.iter().copied());
                tracker.hints(room.hints.iter().cloned());
            }
            let marks = &history.get(id)?.marks;
            let got = marks.iter().filter(|(_, m)| **m == Mark::Got);
            tracker.hand(got.map(|(h, _)| *h), true);
            let stands = match report.stones.is_empty() {
                true => BTreeMap::new(),
                false => {
                    let pins = zootr::map::pins::stones(&romfs(&config)?, &HashMap::new())?;
                    stones::stands(&pins, &report.spots)
                }
            };
            let mut s = Seed {
                id,
                tracker,
                report,
                stands,
                standing: None,
            };
            s.stand(app, history.get(id)?, |h| {
                save.as_ref().and_then(|save| inventory::in_save(save)(h))
            });
            if let Some(standing) = &mut s.standing {
                standing.update(&s.report.start.items, &s.report.spots, s.tracker.checked());
            }
            *seed = Some(s);
        }
        let s = seed.as_ref().expect("just built");
        let gd = app.state::<Live>().loaded();
        let entry = history.get(id)?;
        Ok(ChecksState {
            id: Some(id),
            rows: s.tracker.rows(entry, &s.report, s.standing.as_ref(), |f| {
                gd.as_ref()?.label(f)
            }),
            doors: s.tracker.door_rows(entry, &s.report),
            start: s.report.start.items.clone(),
            stones: stones::stones(&s.report, &entry.read, s.tracker.read_in_game(), &s.stands),
            elsewhere,
        })
    }

    /// Every spot checked in seed `id`, when it's the installed one: the
    /// save's and the game's, not only the ones that ticked.
    pub(crate) fn checked(&self, app: &AppHandle, id: u32) -> Option<BTreeSet<u64>> {
        self.state(app).ok().filter(|state| state.id == Some(id))?;
        let seed = self.0.lock().unwrap();
        let s = seed.as_ref().filter(|s| s.id == id)?;
        Some(s.tracker.checked().clone())
    }

    pub(crate) fn change(&self, app: &AppHandle, change: &Change) {
        let Some(s) = &mut *self.0.lock().unwrap() else {
            return;
        };
        let flips = s.tracker.change(change);
        let held = s.standing.as_mut().is_some_and(|st| st.change(change));
        s.flipped(app, &flips, held, true);
    }

    /// Takes the flags already set in the game as a live session attached,
    /// or as a save came into play, which no change reports: a check, door
    /// or stone done while nothing watched and no autosave since, or a new
    /// game holding none of the last save's. A save in play also gives
    /// logic what Link holds.
    pub(crate) fn attached(&self, app: &AppHandle, base: &Baseline) {
        let Some(s) = &mut *self.0.lock().unwrap() else {
            return;
        };
        let flips = s.tracker.attach(base.flags(), base.in_play);
        let mut held = false;
        if base.in_play
            && let Some(st) = &mut s.standing
        {
            st.load(|h| base.scalar(h));
            held = true;
        }
        s.flipped(app, &flips, held, false);
    }

    /// Takes what the Archipelago room says about the installed seed.
    pub(crate) fn room(&self, app: &AppHandle, note: &Note) {
        // Kept first, apart, so a tracker built meanwhile still gets it.
        {
            let mut room = self.1.lock().unwrap();
            match note {
                Note::RoomChecked(spots) => room.checked.extend(spots),
                Note::RoomHints(hints) => {
                    room.hints.clone_from(&hints.ours);
                    room.elsewhere.clone_from(&hints.elsewhere);
                }
                _ => return,
            }
        }
        let Some(s) = &mut *self.0.lock().unwrap() else {
            return;
        };
        match note {
            Note::RoomChecked(spots) => {
                let flips = s.tracker.room(spots.iter().copied());
                let at = s.tick(&flips, true);
                send(app, &flips, Some(By::Room), at);
                if !flips.checked.is_empty() {
                    s.update(app);
                }
            }
            Note::RoomHints(hints) => {
                s.tracker.hints(hints.ours.iter().cloned());
                let _ = RoomHintsEvent {
                    hints: hints.ours.clone(),
                    elsewhere: hints.elsewhere.clone(),
                }
                .emit(app);
            }
            _ => {}
        }
    }

    /// Takes a check of seed `id` marked got by hand, or no longer.
    fn hand(&self, app: &AppHandle, id: u32, spot: u64, got: bool) {
        let Some(s) = &mut *self.0.lock().unwrap() else {
            return;
        };
        if s.id != id {
            return;
        }
        let flips = s.tracker.hand([spot], got);
        let at = s.tick(&flips, true);
        send(app, &flips, Some(By::Hand), at);
        if !flips.checked.is_empty() || !flips.unchecked.is_empty() {
            s.update(app);
        }
    }

    /// The installed seed changed: what the room said was about the last.
    pub(crate) fn forget_room(&self) {
        *self.1.lock().unwrap() = Room::default();
    }

    /// Builds the installed seed's logic again once a door guess changes.
    fn picked(&self, app: &AppHandle, id: u32) -> anyhow::Result<()> {
        let Some(s) = &mut *self.0.lock().unwrap() else {
            return Ok(());
        };
        if s.id != id {
            return Ok(());
        }
        s.restand(app, History::load()?.get(id)?);
        s.update(app);
        Ok(())
    }

    /// What a check of the installed seed lacks.
    fn details(&self, hash: u64) -> Details {
        let seed = self.0.lock().unwrap();
        (seed.as_ref())
            .and_then(|s| s.standing.as_ref())
            .map(|st| st.details(hash))
            .unwrap_or_default()
    }
}

impl Seed {
    /// Keeps when `flips` checked its spots, now, when `live`, and forgets
    /// the times of those it unchecked. The time, when it stamped any.
    fn tick(&self, flips: &Flips, live: bool) -> Option<u32> {
        if flips.checked.is_empty() && flips.unchecked.is_empty() {
            return None;
        }
        let at = now();
        let kept = edit_history(|h| tick(h, self.id, flips, live, at));
        if let Err(e) = kept {
            eprintln!("zootr-app: no tick times for seed {}: {e}", self.id);
        }
        (live && !flips.checked.is_empty()).then_some(at)
    }

    /// [`Seed::stand`] again, keeping what Link holds.
    fn restand(&mut self, app: &AppHandle, entry: &Entry) {
        let old = self.standing.take();
        self.stand(app, entry, |h| old.as_ref()?.value(h));
    }
}

/// The time now, in Unix seconds.
pub(crate) fn now() -> u32 {
    (SystemTime::now().duration_since(UNIX_EPOCH)).map_or(0, |d| d.as_secs() as u32)
}

/// Stamps the spots `flips` checked `at` in seed `id`'s ticks, when `live`,
/// and forgets those it unchecked. A check an attach found was done while
/// nothing watched, so it has no time to give.
fn tick(h: &mut History, id: u32, flips: &Flips, live: bool, at: u32) -> anyhow::Result<()> {
    let checked = if live { &flips.checked[..] } else { &[] };
    h.tick(id, checked, &flips.unchecked, at)
}

/// Sends each spot `flips` checked or unchecked, those checked `by` whoever
/// checked them when not the game, ticked `at`.
fn send(app: &AppHandle, flips: &Flips, by: Option<By>, at: Option<u32>) {
    let events = flips.checked.iter().map(|h| (h, true));
    for (hash, checked) in events.chain(flips.unchecked.iter().map(|h| (h, false))) {
        let _ = ChecksEvent {
            hash: hash.to_string(),
            checked,
            by: by.filter(|_| checked),
            ticked: at.filter(|_| checked),
        }
        .emit(app);
    }
    // The game has them now: they lose their tag, keeping their time.
    for hash in &flips.claimed {
        let _ = ChecksEvent {
            hash: hash.to_string(),
            checked: true,
            by: None,
            ticked: None,
        }
        .emit(app);
    }
}

/// The Checks tab's rows for the installed seed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn checks_state(app: AppHandle) -> Res<ChecksState> {
    blocking(move || app.state::<Checks>().state(&app)).await
}

/// Mark a check in a seed, or clear its mark. Got checks it, for logic too.
#[tauri::command]
#[specta::specta]
pub(crate) async fn checks_mark(
    app: AppHandle,
    id: u32,
    hash: String,
    mark: Option<Mark>,
) -> Res<()> {
    let hash = hash.parse().map_err(|_| format!("{hash} isn't a spot"))?;
    let got = mark == Some(Mark::Got);
    edit_history(|h| h.mark(id, hash, mark))?;
    blocking(move || {
        app.state::<Checks>().hand(&app, id, hash, got);
        Ok(())
    })
    .await
}

/// Guess the dungeon behind a seed's shuffled door, or clear the guess.
#[tauri::command]
#[specta::specta]
pub(crate) async fn checks_pick(
    app: AppHandle,
    id: u32,
    door: String,
    dungeon: Option<String>,
) -> Res<()> {
    edit_history(|h| h.pick(id, &door, dungeon.as_deref()))?;
    blocking(move || app.state::<Checks>().picked(&app, id)).await
}

/// Mark a seed's gossip stone read, or unread: its hint once read.
#[tauri::command]
#[specta::specta]
pub(crate) fn checks_read_stone(id: u32, name: String, read: bool) -> Res<Option<StoneRead>> {
    edit_history(|h| {
        h.read_stone(id, &name, read)?;
        let stones = h.report(id)?.stones;
        let hint = stones.iter().find(|s| s.name == name).filter(|_| read);
        Ok(hint.map(StoneRead::from))
    })
}

/// What a check of the installed seed lacks, by logic.
#[tauri::command]
#[specta::specta]
pub(crate) fn checks_details(app: AppHandle, hash: String) -> Res<Details> {
    let hash = hash.parse().map_err(|_| format!("{hash} isn't a spot"))?;
    Ok(app.state::<Checks>().details(hash))
}

#[cfg(test)]
mod tests {
    use zootr::generate::Extras;
    use zootr::history::Label;
    use zootr::settings::Settings;

    use super::*;

    /// A history holding seed 1, which has no spots.
    fn history() -> History {
        let report = serde_json::json!({
            "seed": "1",
            "spots": [],
            "defaults": [],
            "actors": 0,
            "files": 0,
        });
        let mut history = History::default();
        let report = serde_json::from_value(report).unwrap();
        history.add(Settings::new(), Extras::default(), Label::default(), report);
        history
    }

    #[test]
    fn an_attach_stamps_no_ticks_and_a_live_flip_does() {
        let mut history = history();
        let flips = Flips {
            checked: vec![1, 2],
            ..Default::default()
        };
        tick(&mut history, 1, &flips, false, 100).unwrap();
        assert!(history.get(1).unwrap().ticks.is_empty());
        tick(&mut history, 1, &flips, true, 200).unwrap();
        assert_eq!(
            history.get(1).unwrap().ticks,
            BTreeMap::from([(1, 200), (2, 200)])
        );
        // Either way, an unchecked spot forgets its time.
        let flips = Flips {
            unchecked: vec![1],
            ..Default::default()
        };
        tick(&mut history, 1, &flips, false, 300).unwrap();
        assert_eq!(history.get(1).unwrap().ticks, BTreeMap::from([(2, 200)]));
    }
}

//! The Checks tab: a run's checks and shuffled doors, where each stands
//! in logic, the player's marks and picks, and the seed's gossip stones.
//! The run playing is kept current by the watcher; another is read from
//! its last save.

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
use zootr::savefile::Change;
use zootr::standing::{CheckStatus, Details, Standing};
use zootr::tracker::stones::{self, Stone, StoneRead};
use zootr::tracker::{self, By, DoorRow, Flips, Row, Tracker};
use zootr_live::live::Baseline;

use crate::live_tab::Live;
use crate::tracked::{self, Source, Tracked};
use crate::{Res, blocking, edit_history, romfs};
use zootr::savefile;

/// A spot checked or unchecked in the seed playing.
#[derive(Clone, Serialize, Type)]
pub(crate) struct ChecksEvent {
    /// The seed's History id.
    seed: u32,
    hash: String,
    checked: bool,
    /// Who checked it, when Link's game didn't.
    by: Option<By>,
    /// When it ticked, in Unix seconds. None once unchecked.
    ticked: Option<u32>,
}

/// The Archipelago room's hints at the playing seed's checks, and at its
/// items in other worlds, all of them.
#[derive(Clone, Serialize, Type)]
pub(crate) struct RoomHintsEvent {
    seed: u32,
    hints: Vec<RoomHint>,
    elsewhere: Vec<Elsewhere>,
}

impl tauri_specta::Event for RoomHintsEvent {
    const NAME: &'static str = "room-hints-event";
}

impl tauri_specta::Event for ChecksEvent {
    const NAME: &'static str = "checks-event";
}

/// Every spot known in the seed playing, once one is or no longer is: Link
/// saw its item out in the world.
#[derive(Clone, Serialize, Type)]
pub(crate) struct KnownEvent {
    /// The seed's History id.
    seed: u32,
    /// The known spots, as placement hashes.
    hashes: Vec<String>,
}

impl tauri_specta::Event for KnownEvent {
    const NAME: &'static str = "known-event";
}

/// A seed's doors, once one is revealed or hidden again, or a gossip stone
/// says where one leads.
#[derive(Clone, Serialize, Type)]
pub(crate) struct DoorsEvent {
    seed: u32,
    doors: Vec<DoorRow>,
}

impl tauri_specta::Event for DoorsEvent {
    const NAME: &'static str = "doors-event";
}

/// A gossip stone of the playing seed read in the game, and its hint.
#[derive(Clone, Serialize, Type)]
pub(crate) struct StoneReadEvent {
    seed: u32,
    name: String,
    hint: StoneRead,
}

impl tauri_specta::Event for StoneReadEvent {
    const NAME: &'static str = "stone-read-event";
}

/// Checks of a seed whose standing in logic changed, and the maps out of
/// Link's reach now.
#[derive(Clone, Serialize, Type)]
pub(crate) struct StandingEvent {
    seed: u32,
    statuses: Vec<StatusOf>,
    unreached: Unreached,
}

/// The game maps logic says Link can't get into with what he holds, for
/// the child, then the adult ([`Standing::unreached`]). None with no
/// logic.
pub(crate) type Unreached = [Vec<String>; 2];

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
    /// The run's seed's history entry, once it has one.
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
    unreached: Unreached,
}

/// The runs' trackers and logic, and what the Archipelago room said
/// about the seed playing.
#[derive(Default)]
pub(crate) struct Checks(Mutex<Trackers>, Mutex<Room>);

/// The trackers kept: the run playing's, kept current by the watcher's
/// rows, the last run opened that isn't playing, read from its save, and
/// the last boot opened, read from its own.
#[derive(Default)]
struct Trackers {
    live: Option<Seed>,
    saved: Option<Seed>,
    boot: Option<Seed>,
}

impl Trackers {
    /// The runs' trackers of seed `id`, which take what the player does on
    /// it. Never a boot's.
    fn of(&mut self, id: u32) -> impl Iterator<Item = &mut Seed> {
        [&mut self.live, &mut self.saved]
            .into_iter()
            .filter_map(Option::as_mut)
            .filter(move |s| s.id == id)
    }
}

/// What the Archipelago room said about the seed playing, kept for a
/// tracker built after it said it.
#[derive(Default)]
struct Room {
    checked: BTreeSet<u64>,
    hints: Vec<RoomHint>,
    elsewhere: Vec<Elsewhere>,
}

pub(crate) struct Seed {
    run: String,
    id: u32,
    /// The stamp of the save it was read from, for a run not playing.
    from: Option<u64>,
    tracker: Tracker,
    report: Report,
    /// Where each gossip stone stands, by name.
    stands: BTreeMap<String, String>,
    /// None when its logic couldn't be built: every check shows unknown.
    standing: Option<Standing>,
    /// The maps out of reach as last sent.
    unreached: Unreached,
}

impl Seed {
    /// Builds its logic again for the doors as the player knows them now,
    /// reading what Link holds from `value`.
    fn stand(&mut self, app: &AppHandle, entry: &Entry, value: impl Fn(u32) -> Option<u32>) {
        let built = (|| -> anyhow::Result<Standing> {
            let config = Config::load()?;
            let doors = self.tracker.door_rows(&entry.noted(), &self.report);
            let known: Vec<(&str, &str)> = (doors.iter())
                .filter_map(|d| Some((d.id.as_str(), d.known()?)))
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
        let doors = flips.doors || flips.stones.iter().any(|s| self.tells_a_way(s));
        if doors
            && let Ok(history) = History::load()
            && let Ok(entry) = history.get(self.id)
        {
            self.doors_moved(app, entry);
        }
        let at = self.tick(flips, live);
        send(app, self.id, flips, None, at);
        if flips.known {
            let _ = KnownEvent {
                seed: self.id,
                hashes: self.tracker.known().iter().map(u64::to_string).collect(),
            }
            .emit(app);
        }
        for name in &flips.stones {
            let hint = self.report.stones.iter().find(|h| &h.name == name);
            if let Some(hint) = hint {
                let _ = StoneReadEvent {
                    seed: self.id,
                    name: name.clone(),
                    hint: hint.into(),
                }
                .emit(app);
            }
        }
        if held || doors || !flips.checked.is_empty() || !flips.unchecked.is_empty() {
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
        let unreached = s.unreached();
        if changed.is_empty() && unreached == self.unreached {
            return;
        }
        self.unreached = unreached.clone();
        let statuses = (changed.into_iter())
            .map(|(hash, status)| StatusOf {
                hash: hash.to_string(),
                status,
            })
            .collect();
        let _ = StandingEvent {
            seed: self.id,
            statuses,
            unreached,
        }
        .emit(app);
    }
}

impl Checks {
    /// `source`'s checks: kept current while its run plays, else read from
    /// its last save.
    pub(crate) fn state(&self, app: &AppHandle, source: &Source) -> anyhow::Result<ChecksState> {
        let elsewhere = self.1.lock().unwrap().elsewhere.clone();
        let mut history = History::load()?;
        let tracked = tracked::tracked(source, &history)?;
        let Some((tracked, id)) = tracked.and_then(|t| t.seed.map(move |id| (t, id))) else {
            return Ok(ChecksState {
                id: None,
                rows: vec![],
                doors: vec![],
                start: vec![],
                stones: vec![],
                elsewhere,
                unreached: Unreached::default(),
            });
        };
        let mut held = self.0.lock().unwrap();
        let from = (!tracked.playing).then(|| tracked.save_stamp()).flatten();
        let slot = match (tracked.boot, tracked.playing) {
            (true, _) => &mut held.boot,
            (_, true) => &mut held.live,
            (_, false) => &mut held.saved,
        };
        let kept = slot.as_ref().is_some_and(|s| {
            s.run == tracked.run && s.id == id && (tracked.playing || s.from == from)
        });
        if !kept {
            *slot = Some(self.build(app, &mut history, &tracked, id, from)?);
        }
        let s = slot.as_ref().expect("just built");
        let gd = app.state::<Live>().loaded();
        let entry = &*tracked.entry(&history, id)?;
        Ok(ChecksState {
            id: Some(id),
            rows: s
                .tracker
                .rows(&entry.noted(), &s.report, s.standing.as_ref(), |f| {
                    gd.as_ref()?.label(f)
                }),
            doors: s.tracker.door_rows(&entry.noted(), &s.report),
            start: s.report.start.items.clone(),
            stones: stones::stones(&s.report, &entry.read, s.tracker.read_in_game(), &s.stands),
            // The room speaks for the seed playing alone.
            elsewhere: if tracked.playing { elsewhere } else { vec![] },
            unreached: s.unreached.clone(),
        })
    }

    /// The tracker of `tracked`'s seed `id`, read from its last save (its
    /// stamp `from`), first finding places for a seed saved before they
    /// were kept. The run playing takes what the room said too.
    fn build(
        &self,
        app: &AppHandle,
        history: &mut History,
        tracked: &Tracked,
        id: u32,
        from: Option<u64>,
    ) -> anyhow::Result<Seed> {
        let config = Config::load()?;
        let mut report = history.report(id)?;
        let unplaced = report.spots.iter().all(|s| s.place.is_empty());
        if unplaced || report.spots.iter().any(|s| s.kind.is_none()) {
            let romfs = romfs(&config)?;
            History::edit(|h| h.place(id, &romfs))?;
            *history = History::load()?;
            report = history.report(id)?;
        }
        let gd = app.state::<Live>().gamedata(&config)?;
        let mut tracker = (Tracker::new(&gd, &report.spots)?)
            .with_doors(&report.entrances)
            .with_stones(&report.stones);
        let save = tracked.last_save()?.map(|(_, save)| save);
        if let Some(save) = &save {
            tracker.load(tracker::in_save(save));
        }
        if tracked.playing {
            let room = self.1.lock().unwrap();
            tracker.room(room.checked.iter().copied());
            tracker.hints(room.hints.iter().cloned());
        }
        let entry = &*tracked.entry(history, id)?;
        let got = entry.marks.iter().filter(|(_, m)| **m == Mark::Got);
        tracker.hand(got.map(|(h, _)| *h), true);
        let stands = match report.stones.is_empty() {
            true => BTreeMap::new(),
            false => {
                let pins = zootr::map::pins::stones(&romfs(&config)?, &HashMap::new())?;
                stones::stands(&pins, &report.spots)
            }
        };
        let mut s = Seed {
            run: tracked.run.clone(),
            id,
            from,
            tracker,
            report,
            stands,
            standing: None,
            unreached: Unreached::default(),
        };
        s.stand(app, entry, |h| {
            save.as_ref().and_then(|save| savefile::in_save(save)(h))
        });
        if let Some(standing) = &mut s.standing {
            standing.update(&s.report.start.items, &s.report.spots, s.tracker.checked());
            s.unreached = standing.unreached();
        }
        Ok(s)
    }

    /// Builds the run playing's tracker, if it isn't held already, so the
    /// watcher's rows have somewhere to go.
    pub(crate) fn live(&self, app: &AppHandle) -> anyhow::Result<()> {
        match tracked::playing()? {
            Some((run, _)) => self.state(app, &Source::Run(run)).map(drop),
            None => Ok(()),
        }
    }

    /// The seed of the run playing, as its tracker holds it.
    pub(crate) fn live_seed(&self) -> Option<u32> {
        self.0.lock().unwrap().live.as_ref().map(|s| s.id)
    }

    /// Every spot checked in seed `id`, when a tracker holds it: the
    /// save's and the game's, not only the ones that ticked.
    pub(crate) fn checked(&self, id: u32) -> Option<BTreeSet<u64>> {
        let mut held = self.0.lock().unwrap();
        let s = held.of(id).next()?;
        Some(s.tracker.checked().clone())
    }

    pub(crate) fn change(&self, app: &AppHandle, change: &Change) {
        let Some(s) = &mut self.0.lock().unwrap().live else {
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
        if let Err(e) = self.live(app) {
            log::debug!("Tracker not ready for the game: {e:#}");
        }
        let Some(s) = &mut self.0.lock().unwrap().live else {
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

    /// Takes what the Archipelago room says about the seed playing.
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
        let Some(s) = &mut self.0.lock().unwrap().live else {
            return;
        };
        match note {
            Note::RoomChecked(spots) => {
                let flips = s.tracker.room(spots.iter().copied());
                let at = s.tick(&flips, true);
                send(app, s.id, &flips, Some(By::Room), at);
                if !flips.checked.is_empty() {
                    s.update(app);
                }
            }
            Note::RoomHints(hints) => {
                s.tracker.hints(hints.ours.iter().cloned());
                let _ = RoomHintsEvent {
                    seed: s.id,
                    hints: hints.ours.clone(),
                    elsewhere: hints.elsewhere.clone(),
                }
                .emit(app);
            }
            _ => {}
        }
    }

    /// Takes a check of seed `id` marked got by hand, or no longer, in
    /// each tracker of it. The first stamps its time.
    fn hand(&self, app: &AppHandle, id: u32, spot: u64, got: bool) {
        let mut held = self.0.lock().unwrap();
        let mut sent = false;
        for s in held.of(id) {
            let flips = s.tracker.hand([spot], got);
            if !std::mem::replace(&mut sent, true) {
                let at = s.tick(&flips, true);
                send(app, s.id, &flips, Some(By::Hand), at);
            }
            if !flips.checked.is_empty() || !flips.unchecked.is_empty() {
                s.update(app);
            }
        }
    }

    /// The seed playing changed: what the room said was about the last.
    pub(crate) fn forget_room(&self) {
        *self.1.lock().unwrap() = Room::default();
    }

    /// Builds seed `id`'s logic again once a door guess changes.
    fn picked(&self, app: &AppHandle, id: u32) -> anyhow::Result<()> {
        let history = History::load()?;
        for s in self.0.lock().unwrap().of(id) {
            s.restand(app, history.get(id)?);
            s.update(app);
        }
        Ok(())
    }

    /// Sends seed `id`'s doors, and its logic again, once gossip stone
    /// `name` is read or unread, if it tells of a way.
    fn told(&self, app: &AppHandle, id: u32, name: &str) -> anyhow::Result<()> {
        let history = History::load()?;
        for s in self.0.lock().unwrap().of(id) {
            if s.tells_a_way(name) {
                s.doors_moved(app, history.get(id)?);
                s.update(app);
            }
        }
        Ok(())
    }

    /// What a check of `source`'s seed `id` lacks.
    fn details(&self, source: &Source, id: u32, hash: u64) -> Details {
        let mut held = self.0.lock().unwrap();
        let seed = match source {
            Source::Boot(_) => held.boot.as_mut().filter(|s| s.id == id),
            _ => held.of(id).next(),
        };
        (seed.as_ref())
            .and_then(|s| s.standing.as_ref())
            .map(|st| st.details(hash))
            .unwrap_or_default()
    }
}

impl Seed {
    /// Whether gossip stone `name` says where a way leads.
    fn tells_a_way(&self, name: &str) -> bool {
        (self.report.stones.iter()).any(|s| s.name == name && s.way.is_some())
    }

    /// Sends the doors as the player knows them now, and builds the logic
    /// again for them.
    fn doors_moved(&mut self, app: &AppHandle, entry: &Entry) {
        let _ = DoorsEvent {
            seed: self.id,
            doors: self.tracker.door_rows(&entry.noted(), &self.report),
        }
        .emit(app);
        self.restand(app, entry);
    }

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

/// Sends each spot `flips` checked or unchecked in seed `seed`, those
/// checked `by` whoever checked them when not the game, ticked `at`.
fn send(app: &AppHandle, seed: u32, flips: &Flips, by: Option<By>, at: Option<u32>) {
    let events = flips.checked.iter().map(|h| (h, true));
    for (hash, checked) in events.chain(flips.unchecked.iter().map(|h| (h, false))) {
        let _ = ChecksEvent {
            seed,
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
            seed,
            hash: hash.to_string(),
            checked: true,
            by: None,
            ticked: None,
        }
        .emit(app);
    }
}

/// The Checks tab's rows for `source`'s seed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn checks_state(app: AppHandle, source: Source) -> Res<ChecksState> {
    blocking(move || match source {
        Source::Bench => Ok(bench_state(&app)),
        _ => app.state::<Checks>().state(&app, &source),
    })
    .await
}

/// The bench seed's rows, none before its first shuffle. It has no run,
/// no History entry and no save.
fn bench_state(app: &AppHandle) -> ChecksState {
    let held = app.state::<crate::bench::Benches>().held();
    ChecksState {
        id: None,
        rows: held.map(|b| b.rows()).unwrap_or_default(),
        doors: vec![],
        start: vec![],
        stones: vec![],
        elsewhere: vec![],
        unreached: Unreached::default(),
    }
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
pub(crate) async fn checks_read_stone(
    app: AppHandle,
    id: u32,
    name: String,
    read: bool,
) -> Res<Option<StoneRead>> {
    let hint = edit_history(|h| {
        h.read_stone(id, &name, read)?;
        let stones = h.report(id)?.stones;
        let hint = stones.iter().find(|s| s.name == name).filter(|_| read);
        Ok(hint.map(StoneRead::from))
    })?;
    blocking(move || {
        app.state::<Checks>().told(&app, id, &name)?;
        Ok(hint)
    })
    .await
}

/// What a check of `source`'s seed `id` lacks, by logic.
#[tauri::command]
#[specta::specta]
pub(crate) fn checks_details(
    app: AppHandle,
    source: Source,
    id: u32,
    hash: String,
) -> Res<Details> {
    let hash = hash.parse().map_err(|_| format!("{hash} isn't a spot"))?;
    Ok(app.state::<Checks>().details(&source, id, hash))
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

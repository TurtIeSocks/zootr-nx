//! The Checks tab: a run's checks and shuffled doors, where each stands
//! in logic, the player's marks and picks, and the seed's gossip stones.
//! The run playing is kept current by the watcher; another is read from
//! its last save.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard};

use ounce_romfs::Romfs;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr_ap::client::{Elsewhere, Note, RoomHint};
use zootr_game::gamedata::GameData;
use zootr_game::savefile::Change;
use zootr_live::live::Baseline;
use zootr_seed::generate::Held;
use zootr_seed::standing::{CheckStatus, Details};
use zootr_seed::tracker::stones::{self, Stone, StoneRead};
use zootr_seed::tracker::{By, DoorRow, Flips, Row, Tracker};
use zootr_services::config::Config;
use zootr_services::history::{Entry, History, Mark};
use zootr_services::tracking::{Tracking, Unreached};

use crate::live_tab::Live;
use crate::tracked::{self, Source};
use crate::{Res, blocking};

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

/// A check marked in the app, or its mark cleared. Every window keeps its
/// own rows, so the one that didn't mark it hears it here.
#[derive(Clone, Serialize, Type)]
pub(crate) struct MarkEvent {
    /// The seed's History id.
    seed: u32,
    hash: String,
    mark: Option<Mark>,
}

impl tauri_specta::Event for MarkEvent {
    const NAME: &'static str = "mark-event";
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

#[derive(Clone, Serialize, Type)]
struct StatusOf {
    hash: String,
    status: CheckStatus,
}

impl tauri_specta::Event for StandingEvent {
    const NAME: &'static str = "standing-event";
}

#[derive(Default, Serialize, Type)]
pub(crate) struct ChecksState {
    /// The run's seed's history entry, once it has one.
    id: Option<u32>,
    rows: Vec<Row>,
    /// The Skulltulas and heart pieces it leaves unshuffled, which the map
    /// can show beside its checks.
    unshuffled: Vec<Row>,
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
pub(crate) struct Checks {
    trackers: Mutex<Trackers>,
    room: Mutex<RoomSaid>,
}

/// The trackers kept: the run playing's, kept current by the watcher's
/// rows, the last run opened that isn't playing, read from its save, and
/// the last boot opened, read from its own.
#[derive(Default)]
struct Trackers {
    live: Option<Tracking>,
    saved: Option<Tracking>,
    boot: Option<Tracking>,
}

impl Trackers {
    /// The runs' trackers of seed `id`, which take what the player does on
    /// it. Never a boot's.
    fn of(&mut self, id: u32) -> impl Iterator<Item = &mut Tracking> {
        [&mut self.live, &mut self.saved]
            .into_iter()
            .filter_map(Option::as_mut)
            .filter(move |s| s.id == id)
    }
}

/// What the Archipelago room said about the seed playing, kept for a
/// tracker built after it said it.
#[derive(Default)]
struct RoomSaid {
    /// The seed it spoke of.
    seed: Option<u32>,
    checked: BTreeSet<u64>,
    hints: Vec<RoomHint>,
    elsewhere: Vec<Elsewhere>,
}

impl RoomSaid {
    /// Forgets what the room said of any other seed than `seed`.
    fn about(&mut self, seed: u32) {
        if self.seed != Some(seed) {
            *self = RoomSaid {
                seed: Some(seed),
                ..RoomSaid::default()
            };
        }
    }
}

/// The game's files and GameData, for a seed's logic.
fn game(app: &AppHandle) -> anyhow::Result<(Romfs, Arc<GameData>)> {
    let config = Config::load()?;
    Ok((config.romfs()?, app.state::<Live>().gamedata(&config)?))
}

/// Sends what `flips` changed in `s`: doors, checks, stones read, and logic
/// again when Link's `held` items or the checks moved. Checks `live` are
/// stamped with the time they ticked, else none: they were done while
/// nothing watched. What changed `beside` them, in what the seed leaves
/// unshuffled, never gets a time.
fn flipped(
    app: &AppHandle,
    s: &mut Tracking,
    flips: &Flips,
    beside: &Flips,
    held: bool,
    live: bool,
) {
    let doors = flips.doors || flips.stones.iter().any(|name| s.tells_a_way(name));
    if doors {
        let moved = History::load().and_then(|history| {
            doors_moved(app, s, history.get(s.id)?);
            Ok(())
        });
        if let Err(e) = moved {
            log::warn!("Seed {}'s doors weren't updated: {e:#}", s.id);
        }
    }
    let at = s.tick(flips, live);
    send(app, s.id, flips, None, at);
    send(app, s.id, beside, None, None);
    if flips.known {
        let _ = KnownEvent {
            seed: s.id,
            hashes: s.tracker.known().iter().map(u64::to_string).collect(),
        }
        .emit(app);
    }
    for name in &flips.stones {
        let hint = s.report.stones.iter().find(|h| &h.name == name);
        if let Some(hint) = hint {
            let _ = StoneReadEvent {
                seed: s.id,
                name: name.clone(),
                hint: hint.into(),
            }
            .emit(app);
        }
    }
    if held || doors || [flips, beside].into_iter().any(Flips::ticked) {
        update(app, s);
    }
}

/// Asks `s`'s logic again, and sends what changed.
fn update(app: &AppHandle, s: &mut Tracking) {
    let Some(moved) = s.update() else {
        return;
    };
    let statuses = (moved.statuses.into_iter())
        .map(|(hash, status)| StatusOf {
            hash: hash.to_string(),
            status,
        })
        .collect();
    let _ = StandingEvent {
        seed: s.id,
        statuses,
        unreached: moved.unreached,
    }
    .emit(app);
}

/// Sends `s`'s doors as the player knows them now, and builds its logic
/// again for them.
fn doors_moved(app: &AppHandle, s: &mut Tracking, entry: &Entry) {
    let _ = DoorsEvent {
        seed: s.id,
        doors: s.doors(entry),
    }
    .emit(app);
    s.restand(entry, game(app));
}

impl Checks {
    /// The trackers, all dropped after a panic held them, since it may have
    /// left one half changed. Each is built again when next asked for.
    fn trackers(&self) -> MutexGuard<'_, Trackers> {
        crate::lock_fresh(&self.trackers)
    }

    /// What the room said, kept through a panic: it won't say it again.
    fn room_said(&self) -> MutexGuard<'_, RoomSaid> {
        crate::lock_kept(&self.room)
    }

    /// `source`'s checks: kept current while its run plays, else read from
    /// its last save.
    pub(crate) fn state(&self, app: &AppHandle, source: &Source) -> anyhow::Result<ChecksState> {
        let mut history = History::load()?;
        let tracked = tracked::tracked(app, source, &history)?;
        let Some((tracked, id)) = tracked.and_then(|t| t.seed.map(move |id| (t, id))) else {
            return Ok(ChecksState::default());
        };
        let mut held = self.trackers();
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
            let (romfs, gd) = game(app)?;
            let told = |t: &mut Tracker| {
                let room = self.room_said();
                if tracked.playing && room.seed == Some(id) {
                    t.room(room.checked.iter().copied());
                    t.hints(room.hints.iter().cloned());
                }
            };
            *slot = Some(Tracking::new(
                &romfs,
                &gd,
                &mut history,
                &tracked,
                id,
                from,
                told,
            )?);
        }
        let s = slot.as_ref().expect("just built");
        // The room speaks for its own seed, while it plays, alone.
        let room = self.room_said();
        let elsewhere = match tracked.playing && room.seed == Some(id) {
            true => room.elsewhere.clone(),
            false => vec![],
        };
        drop(room);
        let gd = app.state::<Live>().loaded();
        let entry = &*tracked.entry(&history, id)?;
        Ok(ChecksState {
            id: Some(id),
            rows: s.rows(entry, |f| gd.as_ref()?.label(f)),
            unshuffled: s.unshuffled(),
            doors: s.doors(entry),
            start: s.report.start.items.clone(),
            stones: stones::stones(&s.report, &entry.read, s.tracker.read_in_game(), &s.stands),
            elsewhere,
            unreached: s.unreached.clone(),
        })
    }

    /// Builds the run playing's tracker, if it isn't held already, so the
    /// watcher's rows have somewhere to go. With no run playing none is
    /// held: a game holding no run's seed never marks the last run's.
    pub(crate) fn live(&self, app: &AppHandle) -> anyhow::Result<()> {
        match tracked::playing(app)? {
            Some((run, _)) => self.state(app, &Source::Run(run)).map(drop),
            None => {
                self.trackers().live = None;
                Ok(())
            }
        }
    }

    /// The seed of the run playing, as its tracker holds it.
    pub(crate) fn live_seed(&self) -> Option<u32> {
        self.trackers().live.as_ref().map(|s| s.id)
    }

    /// Every spot checked in seed `id`, when a tracker holds it: the
    /// save's and the game's, not only the ones that ticked.
    pub(crate) fn checked(&self, id: u32) -> Option<BTreeSet<u64>> {
        let mut held = self.trackers();
        let s = held.of(id).next()?;
        Some(s.tracker.checked().clone())
    }

    pub(crate) fn change(&self, app: &AppHandle, change: &Change) {
        let Some(s) = &mut self.trackers().live else {
            return;
        };
        let flips = s.tracker.change(change);
        let beside = s.change_unshuffled(change);
        let held = s.standing.as_mut().is_some_and(|st| st.change(change));
        flipped(app, s, &flips, &beside, held, true);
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
        let Some(s) = &mut self.trackers().live else {
            return;
        };
        let flips = s.tracker.attach(base.flags(), base.in_play);
        let beside = s.attach_unshuffled(base.flags(), base.in_play);
        let mut held = false;
        if base.in_play
            && let Some(st) = &mut s.standing
        {
            st.load(|h| base.scalar(h));
            held = true;
        }
        flipped(app, s, &flips, &beside, held, false);
    }

    /// Keeps what the Archipelago room says about seed `seed`. Done before
    /// [`Checks::tell_room`], so a tracker built meanwhile still gets it.
    pub(crate) fn keep_room(&self, seed: u32, note: &Note) {
        let mut room = self.room_said();
        room.about(seed);
        match note {
            Note::RoomChecked(spots) => room.checked.extend(spots),
            Note::RoomHints(hints) => {
                room.hints.clone_from(&hints.ours);
                room.elsewhere.clone_from(&hints.elsewhere);
            }
            _ => {}
        }
    }

    /// Tells the tracker of the run playing what the Archipelago room says
    /// about seed `seed`. A tracker of another one, played since, isn't
    /// told.
    pub(crate) fn tell_room(&self, app: &AppHandle, seed: u32, note: &Note) {
        let mut held = self.trackers();
        let Some(s) = held.live.as_mut().filter(|s| s.id == seed) else {
            return;
        };
        match note {
            Note::RoomChecked(spots) => {
                let flips = s.tracker.room(spots.iter().copied());
                let at = s.tick(&flips, true);
                send(app, s.id, &flips, Some(By::Room), at);
                if !flips.checked.is_empty() {
                    update(app, s);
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
        let mut held = self.trackers();
        let mut sent = false;
        for s in held.of(id) {
            let flips = s.tracker.hand([spot], got);
            if !std::mem::replace(&mut sent, true) {
                let at = s.tick(&flips, true);
                send(app, s.id, &flips, Some(By::Hand), at);
            }
            if !flips.checked.is_empty() || !flips.unchecked.is_empty() {
                update(app, s);
            }
        }
    }

    /// The seed playing changed: what the room said was about the last.
    pub(crate) fn forget_room(&self) {
        *self.room_said() = RoomSaid::default();
    }

    /// Builds seed `id`'s logic again once a door guess changes.
    fn picked(&self, app: &AppHandle, id: u32) -> anyhow::Result<()> {
        let history = History::load()?;
        for s in self.trackers().of(id) {
            s.restand(history.get(id)?, game(app));
            update(app, s);
        }
        Ok(())
    }

    /// Sends seed `id`'s doors, and its logic again, once gossip stone
    /// `name` is read or unread, if it tells of a way.
    fn told(&self, app: &AppHandle, id: u32, name: &str) -> anyhow::Result<()> {
        let history = History::load()?;
        for s in self.trackers().of(id) {
            if s.tells_a_way(name) {
                doors_moved(app, s, history.get(id)?);
                update(app, s);
            }
        }
        Ok(())
    }

    /// What a check of `source`'s seed `id` lacks.
    fn details(&self, source: &Source, id: u32, hash: u64) -> Details {
        let mut held = self.trackers();
        let seed = match source {
            Source::Boot(_) => held.boot.as_mut().filter(|s| s.id == id),
            _ => held.of(id).next(),
        };
        seed.map(|s| s.details(hash)).unwrap_or_default()
    }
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
        rows: held
            .map(|b| crate::bench::rows(&b.bench))
            .unwrap_or_default(),
        ..ChecksState::default()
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
    let got = mark == Some(Mark::Got);
    blocking(move || {
        let spot = crate::check_hash(&hash)?;
        History::edit(|h| h.mark(id, spot, mark.clone()))?;
        let _ = MarkEvent {
            seed: id,
            hash,
            mark,
        }
        .emit(&app);
        app.state::<Checks>().hand(&app, id, spot, got);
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
    blocking(move || {
        History::edit(|h| h.pick(id, &door, dungeon.as_deref()))?;
        app.state::<Checks>().picked(&app, id)
    })
    .await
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
    blocking(move || {
        let hint = History::edit(|h| {
            h.read_stone(id, &name, read)?;
            let stones = h.report(id)?.stones;
            let hint = stones.iter().find(|s| s.name == name).filter(|_| read);
            Ok(hint.map(StoneRead::from))
        })?;
        app.state::<Checks>().told(&app, id, &name)?;
        Ok(hint)
    })
    .await
}

/// What a check of `source`'s seed `id` lacks, by logic.
#[tauri::command]
#[specta::specta]
pub(crate) async fn checks_details(
    app: AppHandle,
    source: Source,
    id: u32,
    hash: String,
) -> Res<Details> {
    blocking(move || {
        let hash = crate::check_hash(&hash)?;
        Ok(app.state::<Checks>().details(&source, id, hash))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_room_said_of_another_seed_is_forgotten() {
        let mut room = RoomSaid::default();
        room.about(1);
        room.checked.insert(7);
        room.about(1);
        assert_eq!(room.checked.len(), 1);
        room.about(2);
        assert!(room.checked.is_empty() && room.seed == Some(2));
    }

    /// Panics while `held` is locked, as a bug in a held section would.
    fn poison<T>(held: &Mutex<T>) {
        let broke = std::panic::AssertUnwindSafe(|| {
            let _held = held.lock();
            panic!("FakeTracker broke");
        });
        assert!(std::panic::catch_unwind(broke).is_err());
    }

    #[test]
    fn a_panic_while_a_tracker_was_held_breaks_no_later_call() {
        let checks = Checks::default();
        poison(&checks.trackers);
        assert_eq!(checks.live_seed(), None);
        assert_eq!(checks.checked(1), None);
        checks.details(&Source::Installed, 1, 7);
    }

    #[test]
    fn a_panic_while_the_room_was_held_keeps_what_it_said() {
        let checks = Checks::default();
        checks.room_said().about(1);
        poison(&checks.room);
        assert_eq!(checks.room_said().seed, Some(1));
        checks.forget_room();
        assert_eq!(checks.room_said().seed, None);
    }
}

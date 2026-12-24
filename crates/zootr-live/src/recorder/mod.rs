//! Recording for the app's Live tab: live reads when the game allows them,
//! autosave diffs otherwise. Every row goes to the app and to the session's
//! log file. [`Watch`] starts a session whenever the game runs.

use std::collections::{HashSet, VecDeque};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use ounce_romfs::Romfs;
use serde::Serialize;

use crate::live::{self, Baseline, Game, Poll};
use zootr_game::gamedata::GameData;
use zootr_game::savefile::{self, Change, Watcher};
use zootr_services::config::Target;

mod watch;
pub use watch::{Next, Watch, decide};

// The session log files, which are the logging module's to keep.
pub use zootr_game::logging::{keep_newest, logs, open};

/// Why a session ends when the game does.
const CLOSED: &str = "the game closed";
/// Autosaves are looked at every this many ticks.
const SAVE_TICKS: u32 = 20;
/// Events kept for a page that loads mid-session.
pub const CAP: usize = 2000;
/// How often [`Watch`] looks for the game.
const WATCH: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Source {
    Live,
    Saves,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Session {
    pub source: Source,
    /// Why live reads aren't used.
    pub reason: Option<String>,
    pub log: Option<PathBuf>,
    /// Why the log isn't being written.
    pub unsaved: Option<String>,
    /// Local time it started, `HH:MM`.
    pub started: String,
}

/// What recording is doing between sessions.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "state")]
pub enum LiveStatus {
    /// The game isn't running, or can't be read until it starts again, with
    /// the reason.
    Waiting {
        reason: Option<String>,
    },
    /// The game is running but live reads aren't ready yet.
    Attaching {
        reason: String,
    },
    Recording {
        session: Session,
    },
}

impl Default for LiveStatus {
    fn default() -> Self {
        Self::Waiting { reason: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type")]
pub enum Event {
    Started {
        session: Session,
    },
    /// A change `at` seconds into the session, from an autosave if `save`.
    Row {
        at: u64,
        save: bool,
        change: Change,
    },
    /// A value muted for changing too often, or by hand if `manual`.
    Muted {
        hash: u32,
        name: String,
        manual: bool,
    },
    /// A marker `at` seconds into the session, saying what happened.
    Marked {
        at: u64,
        text: String,
    },
    Unsaved {
        reason: String,
    },
    Ended {
        reason: String,
    },
    Status {
        status: LiveStatus,
    },
}

/// An event and where it falls in the stream, so a page that loads
/// mid-session can tell which events its snapshot already holds.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Numbered {
    pub seq: u64,
    pub event: Event,
}

/// Everything a page needs to pick up where the stream is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Snapshot {
    pub status: LiveStatus,
    /// The newest [`CAP`] events, across sessions.
    pub events: Vec<Numbered>,
    /// Events that fell off the top.
    pub dropped: u64,
    /// The next event's number.
    pub next: u64,
}

/// Numbers events and keeps the newest, along with the status they lead to.
#[derive(Debug, Default)]
pub struct Backlog {
    events: VecDeque<Numbered>,
    dropped: u64,
    next: u64,
    status: LiveStatus,
}

impl Backlog {
    /// Numbers `event`, and follows it with a status event when it changes
    /// the status. A status that changes nothing is dropped.
    pub fn push(&mut self, event: Event) -> Vec<Numbered> {
        let status = match &event {
            Event::Status { status } => Some(status.clone()),
            Event::Started { session } => Some(LiveStatus::Recording {
                session: session.clone(),
            }),
            Event::Ended { .. } => Some(LiveStatus::default()),
            _ => None,
        }
        .filter(|s| *s != self.status);
        let mut out = Vec::new();
        if !matches!(event, Event::Status { .. }) {
            let n = self.number(event);
            self.events.push_back(n.clone());
            if self.events.len() > CAP {
                self.events.pop_front();
                self.dropped += 1;
            }
            out.push(n);
        }
        if let Some(status) = status {
            self.status = status.clone();
            out.push(self.number(Event::Status { status }));
        }
        out
    }

    fn number(&mut self, event: Event) -> Numbered {
        self.next += 1;
        Numbered {
            seq: self.next - 1,
            event,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            status: self.status.clone(),
            events: self.events.iter().cloned().collect(),
            dropped: self.dropped,
            next: self.next,
        }
    }
}

/// What the app asks of the running session.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Mark the log with what happened.
    Mark(String),
    /// Leave this value out for the rest of the session.
    Mute(u32),
}

/// What a session's asks come from.
type Asks = Box<dyn Fn() -> Vec<Ask> + Send>;

/// The [`Backlog`], where its events go as they're numbered, and what the
/// app has asked of the session.
pub struct Hub {
    backlog: Mutex<Backlog>,
    emit: Box<dyn Fn(&Numbered) + Send + Sync>,
    attach: Box<dyn Fn(&Baseline) + Send + Sync>,
    asks: Mutex<Vec<Ask>>,
    /// The target whose game a session records.
    recorded: Mutex<Option<String>>,
}

impl Hub {
    /// Sends each event to `emit`, and what the game already holds as a
    /// live session attaches to `attach`.
    pub fn new(
        emit: impl Fn(&Numbered) + Send + Sync + 'static,
        attach: impl Fn(&Baseline) + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            backlog: Mutex::default(),
            emit: Box::new(emit),
            attach: Box::new(attach),
            asks: Mutex::default(),
            recorded: Mutex::default(),
        })
    }

    /// The target whose game is being recorded, from just before its
    /// values are handed on until its session ends.
    pub fn recorded(&self) -> Option<String> {
        self.recorded.lock().unwrap().clone()
    }

    /// A session of `target`'s game starts.
    fn records(&self, target: &str) {
        *self.recorded.lock().unwrap() = Some(target.to_owned());
    }

    /// Hands on what a live session found set as it attached, which no
    /// change will report.
    pub fn attached(&self, base: &Baseline) {
        (self.attach)(base);
    }

    /// Emits while still locked, so events go out in number order.
    fn with(&self, f: impl FnOnce(&mut Backlog) -> Vec<Numbered>) {
        let mut backlog = self.backlog.lock().unwrap();
        f(&mut backlog).iter().for_each(&self.emit);
    }

    pub fn send(&self, event: Event) {
        if matches!(event, Event::Ended { .. }) {
            *self.recorded.lock().unwrap() = None;
        }
        self.with(|b| b.push(event));
    }

    pub fn snapshot(&self) -> Snapshot {
        self.backlog.lock().unwrap().snapshot()
    }

    /// Queues `ask` for the session, which takes it at its next tick.
    pub fn ask(&self, ask: Ask) -> Result<()> {
        let status = &self.backlog.lock().unwrap().status;
        if !matches!(status, LiveStatus::Recording { .. }) {
            bail!("Nothing is recording");
        }
        self.asks.lock().unwrap().push(ask);
        Ok(())
    }

    /// Takes what the session's been asked since it last looked.
    pub fn asks(self: &Arc<Self>) -> Asks {
        let hub = self.clone();
        Box::new(move || std::mem::take(&mut *hub.asks.lock().unwrap()))
    }

    /// Sends to this hub from a session's thread.
    pub fn sender(self: &Arc<Self>) -> impl Fn(Event) + Send + 'static {
        let hub = self.clone();
        move |e| hub.send(e)
    }

    /// Hands on, from a session's thread, what the game holds once a save
    /// comes into play.
    pub fn attacher(self: &Arc<Self>) -> impl Fn(&Baseline) + Send + 'static {
        let hub = self.clone();
        move |base| hub.attached(base)
    }
}

#[derive(Debug)]
pub enum Pick<G> {
    Live(G),
    Saves(PathBuf),
}

/// The game is gone, or goes within a second. Its memory can go before
/// its process does, so a failed read waits a moment before blaming itself.
fn closing(running: impl Fn() -> bool) -> bool {
    (0..10).any(|_| {
        let gone = !running();
        if !gone {
            std::thread::sleep(live::TICK);
        }
        gone
    })
}

/// What Live shows for `e`: its player wording, or its first line.
fn why(e: &anyhow::Error) -> String {
    match zootr_game::plain::split(e) {
        Some((plain, _)) => plain.into(),
        None => e.to_string().lines().next().unwrap_or_default().into(),
    }
}

/// The game's GameData names, which take a while to gather.
pub fn gamedata(romfs: &Romfs) -> Result<GameData> {
    GameData::named(romfs)
}

type Rows = (Vec<Change>, Vec<u32>);

/// Where a session's rows go, and what it's asked.
struct Out<S> {
    send: S,
    asks: Asks,
    log: Option<File>,
    start: Instant,
    save: bool,
    gd: Arc<GameData>,
}

impl<S: Fn(Event)> Out<S> {
    fn write(&mut self, line: String) {
        let at = live::stamp(self.at());
        let Some(file) = &mut self.log else { return };
        if let Err(e) = writeln!(file, "{at} {line}") {
            self.log = None;
            (self.send)(Event::Unsaved {
                reason: e.to_string(),
            });
        }
    }

    fn at(&self) -> u64 {
        self.start.elapsed().as_secs()
    }

    fn rows(&mut self, (changes, muted): Rows) {
        for change in changes {
            self.write(format!("{}{change}", if self.save { "save " } else { "" }));
            let (at, save) = (self.at(), self.save);
            (self.send)(Event::Row { at, save, change });
        }
        for hash in muted {
            let name = self.gd.name(hash);
            (self.send)(Event::Muted {
                hash,
                name,
                manual: false,
            });
        }
    }

    /// Does what the app asked. A hand mute joins `muted`, which every
    /// later read leaves out.
    fn ask(&mut self, ask: Ask, muted: &mut HashSet<u32>) {
        match ask {
            Ask::Mark(text) => {
                let text = match text.trim() {
                    "" => "Mark".to_string(),
                    t => t.to_string(),
                };
                self.write(format!("mark: {text}"));
                let at = self.at();
                (self.send)(Event::Marked { at, text });
            }
            Ask::Mute(hash) if muted.insert(hash) => {
                let name = self.gd.name(hash);
                self.write(format!("muted: {name}"));
                (self.send)(Event::Muted {
                    hash,
                    name,
                    manual: true,
                });
            }
            Ask::Mute(_) => {}
        }
    }

    fn end(&mut self, reason: String) {
        self.write(format!("ended: {reason}"));
        (self.send)(Event::Ended { reason });
    }
}

/// Calls `next` every `every` ticks until `stop` is set or it fails, and
/// then ends the session with `why` it failed. Takes the app's asks every
/// tick, and hands `next` the values muted by hand.
fn record<S: Fn(Event)>(
    mut next: impl FnMut(&HashSet<u32>) -> Result<Rows>,
    every: u32,
    out: &mut Out<S>,
    stop: &AtomicBool,
    why: impl Fn(anyhow::Error) -> String,
) {
    let mut muted = HashSet::new();
    for tick in 1.. {
        std::thread::sleep(live::TICK);
        for ask in (out.asks)() {
            out.ask(ask, &mut muted);
        }
        if stop.load(Ordering::Relaxed) {
            // Looks apart may have missed what was saved since the last.
            if every > 1
                && let Ok(rows) = next(&muted)
            {
                out.rows(rows);
            }
            return out.end("stopped".into());
        }
        if tick % every != 0 {
            continue;
        }
        match next(&muted) {
            Ok(rows) => out.rows(rows),
            Err(e) => return out.end(why(e)),
        }
    }
}

/// A thread told to stop, and waited for, when this is dropped.
struct Worker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// Start `run`, which returns once the flag it's handed is set.
    fn spawn(run: impl FnOnce(&AtomicBool) + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || run(&flag));
        Self {
            stop,
            thread: Some(thread),
        }
    }

    /// The thread ended on its own.
    fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A running session. Dropping it stops the session.
pub struct Recorder {
    pub session: Session,
    worker: Worker,
}

impl Recorder {
    /// Records from `pick`, which [`Watch`] chooses, to `hub`, handing it a
    /// live game's values each time a save comes into play.
    fn run(
        pick: Pick<Poll<Game>>,
        reason: Option<String>,
        target: &Target,
        gd: Arc<GameData>,
        logs: &Path,
        hub: &Arc<Hub>,
    ) -> Self {
        let (send, attach, asks) = (hub.sender(), hub.attacher(), hub.asks());
        let source = match pick {
            Pick::Live(_) => Source::Live,
            Pick::Saves(_) => Source::Saves,
        };
        let mut session = Session {
            source,
            reason,
            log: None,
            unsaved: None,
            started: jiff::ZonedDateTime::now().strftime("%H:%M").to_string(),
        };
        let log = match open(logs, "live") {
            Ok((path, file)) => {
                session.log = Some(path);
                Some(file)
            }
            Err(e) => {
                session.unsaved = Some(format!("{e:#}"));
                None
            }
        };
        // Anything asked before this session is for one that's gone. The
        // hub takes asks for this one from the moment it's started.
        asks();
        send(Event::Started {
            session: session.clone(),
        });
        let mut out = Out {
            send,
            asks,
            log,
            start: Instant::now(),
            save: source == Source::Saves,
            gd: gd.clone(),
        };
        let target = target.clone();
        let worker = Worker::spawn(move |stop| match pick {
            Pick::Live(mut poll) => {
                let why = |e: anyhow::Error| {
                    if closing(|| target.running()) {
                        CLOSED.into()
                    } else {
                        format!("reading the game failed: {e:#}")
                    }
                };
                let next = |muted: &HashSet<u32>| {
                    let rows = poll.next(&gd, false, |h| !muted.contains(&h))?;
                    if poll.entered() {
                        attach(&poll.baseline());
                    }
                    Ok(rows)
                };
                record(next, 1, &mut out, stop, why);
            }
            Pick::Saves(dir) => {
                let (mut watcher, mut closed) = (Watcher::default(), false);
                let next = |muted: &HashSet<u32>| {
                    if closed {
                        bail!(CLOSED);
                    }
                    // Asked before the look, so one look comes after the
                    // game's last save.
                    closed = !target.running();
                    let wanted = |e: ounce_formats::SaveEntry| !muted.contains(&e.hash);
                    let looked = watcher.look(&gd, &savefile::files(&dir)?, wanted);
                    Ok((looked.into_iter().flat_map(|(_, c)| c).collect(), vec![]))
                };
                record(next, SAVE_TICKS, &mut out, stop, |e| format!("{e:#}"));
            }
        });
        Self { session, worker }
    }

    /// The session ended on its own.
    pub fn finished(&self) -> bool {
        self.worker.finished()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> scratch::Scratch {
        scratch::dir(&format!("zootr-rec-{name}"))
    }

    #[test]
    fn a_session_logs_its_rows_and_why_it_ended() {
        let dir = scratch("log");
        let (path, log) = open(&dir, "live").unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let sent = events.clone();
        let gd = Arc::new(GameData::default());
        let mut out = Out {
            send: move |e| sent.lock().unwrap().push(e),
            asks: Box::new(Vec::new),
            log: Some(log),
            start: Instant::now(),
            save: true,
            gd: gd.clone(),
        };
        let mut left = vec![(vec![Change::new(&gd, 1, "Int", "1 -> 2")], vec![2])];
        let next = |_: &HashSet<u32>| match left.pop() {
            Some(rows) => Ok(rows),
            None => bail!("gone"),
        };
        record(next, 1, &mut out, &AtomicBool::new(false), |e| {
            e.to_string()
        });
        let kinds: Vec<_> = events
            .lock()
            .unwrap()
            .iter()
            .map(|e| match e {
                Event::Row { save, .. } => format!("row {save}"),
                Event::Muted { name, .. } => format!("muted {name}"),
                Event::Unsaved { .. } => "unsaved".into(),
                Event::Ended { reason } => format!("ended {reason}"),
                e => format!("{e:?}"),
            })
            .collect();
        assert_eq!(kinds, ["row true", "muted #00000002", "ended gone"]);
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = text.lines().map(|l| &l[8..]).collect();
        assert!(lines[0].starts_with("save #00000001 ") && lines[0].ends_with("1 -> 2"));
        assert_eq!(lines[1], "ended: gone");
    }

    #[test]
    fn a_session_marks_and_mutes_by_hand_when_asked() {
        let dir = scratch("asks");
        let (path, log) = open(&dir, "live").unwrap();
        let sent = Arc::new(Mutex::new(Vec::new()));
        let events = sent.clone();
        let asked = Mutex::new(vec![vec![
            Ask::Mark("  ".into()),
            Ask::Mute(7),
            Ask::Mute(7),
        ]]);
        let gd = Arc::new(GameData::default());
        let mut out = Out {
            send: move |e| events.lock().unwrap().push(e),
            asks: Box::new(move || asked.lock().unwrap().pop().unwrap_or_default()),
            log: Some(log),
            start: Instant::now(),
            save: false,
            gd: gd.clone(),
        };
        let mut reads = 0;
        let next = |muted: &HashSet<u32>| {
            reads += 1;
            assert!(muted.contains(&7), "a hand mute reaches the read");
            match reads {
                1 => Ok((vec![Change::new(&gd, 1, "Int", "1 -> 2")], vec![])),
                _ => bail!("gone"),
            }
        };
        record(next, 1, &mut out, &AtomicBool::new(false), |e| {
            e.to_string()
        });
        let kinds: Vec<_> = sent
            .lock()
            .unwrap()
            .iter()
            .map(|e| match e {
                Event::Marked { text, .. } => format!("marked {text}"),
                Event::Muted { name, manual, .. } => format!("muted {name} {manual}"),
                Event::Row { .. } => "row".into(),
                Event::Ended { reason } => format!("ended {reason}"),
                e => format!("{e:?}"),
            })
            .collect();
        assert_eq!(
            kinds,
            ["marked Mark", "muted #00000007 true", "row", "ended gone"]
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = text.lines().map(|l| &l[8..]).collect();
        assert_eq!(lines[..2], ["mark: Mark", "muted: #00000007"]);
    }

    #[test]
    fn the_hub_takes_asks_only_while_recording() {
        let hub = Hub::new(|_| {}, |_| {});
        let err = hub.ask(Ask::Mute(1)).unwrap_err();
        assert_eq!(err.to_string(), "Nothing is recording");
        let session = Session {
            source: Source::Live,
            reason: None,
            log: None,
            unsaved: None,
            started: "12:00".into(),
        };
        hub.send(Event::Started { session });
        hub.ask(Ask::Mark("door".into())).unwrap();
        let asks = hub.asks();
        assert_eq!(asks(), [Ask::Mark("door".into())]);
        assert!(asks().is_empty());
    }

    #[test]
    fn the_hub_names_the_recorded_target_until_its_session_ends() {
        let hub = Hub::new(|_| {}, |_| {});
        assert_eq!(hub.recorded(), None);
        hub.records("FakeTarget");
        hub.send(Event::Marked {
            at: 1,
            text: "door".into(),
        });
        assert_eq!(hub.recorded().as_deref(), Some("FakeTarget"));
        let reason = "gone".into();
        hub.send(Event::Ended { reason });
        assert_eq!(hub.recorded(), None);
    }

    #[test]
    fn stopping_ends_a_session_without_reading() {
        let sent = Mutex::new(Vec::new());
        let mut out = Out {
            send: |e| sent.lock().unwrap().push(e),
            asks: Box::new(Vec::new),
            log: None,
            start: Instant::now(),
            save: false,
            gd: Arc::default(),
        };
        let next = |_: &HashSet<u32>| -> Result<Rows> { bail!("never read") };
        record(next, 1, &mut out, &AtomicBool::new(true), |e| e.to_string());
        let reason = "stopped".into();
        assert_eq!(sent.into_inner().unwrap(), [Event::Ended { reason }]);
    }

    #[test]
    fn stopping_looks_once_more_when_looks_are_apart() {
        let sent = Mutex::new(Vec::new());
        let gd = Arc::new(GameData::default());
        let mut out = Out {
            send: |e| sent.lock().unwrap().push(e),
            asks: Box::new(Vec::new),
            log: None,
            start: Instant::now(),
            save: true,
            gd: gd.clone(),
        };
        let next = |_: &HashSet<u32>| -> Result<Rows> {
            Ok((vec![Change::new(&gd, 1, "Int", "1 -> 2")], vec![]))
        };
        let stop = AtomicBool::new(true);
        record(next, SAVE_TICKS, &mut out, &stop, |e| e.to_string());
        let sent = sent.into_inner().unwrap();
        assert!(matches!(sent[0], Event::Row { .. }), "{sent:?}");
        let reason = "stopped".into();
        assert_eq!(sent[1..], [Event::Ended { reason }]);
    }

    #[test]
    fn a_read_that_fails_as_the_game_exits_blames_the_exit() {
        let left = std::cell::Cell::new(3);
        assert!(closing(|| {
            left.set(left.get() - 1);
            left.get() > 0
        }));
        assert!(!closing(|| true));
    }

    fn session() -> Session {
        Session {
            source: Source::Live,
            reason: None,
            log: None,
            unsaved: None,
            started: "22:51".into(),
        }
    }

    #[test]
    fn the_backlog_numbers_events_and_follows_the_status() {
        let mut b = Backlog::default();
        let seqs = |ns: Vec<Numbered>| ns.iter().map(|n| n.seq).collect::<Vec<_>>();
        assert_eq!(b.snapshot().status, LiveStatus::Waiting { reason: None });
        let waiting = Event::Status {
            status: LiveStatus::Waiting { reason: None },
        };
        assert!(b.push(waiting).is_empty());
        let started = b.push(Event::Started { session: session() });
        assert_eq!(seqs(started), [0, 1]);
        let session = session();
        assert_eq!(b.snapshot().status, LiveStatus::Recording { session });
        let reason = "the game closed".into();
        assert_eq!(seqs(b.push(Event::Ended { reason })), [2, 3]);
        let snap = b.snapshot();
        assert_eq!(snap.status, LiveStatus::Waiting { reason: None });
        assert_eq!((seqs(snap.events), snap.next), (vec![0, 2], 4));
    }

    #[test]
    fn the_backlog_keeps_the_newest_events() {
        let mut b = Backlog::default();
        for _ in 0..CAP + 5 {
            b.push(Event::Unsaved { reason: "x".into() });
        }
        let snap = b.snapshot();
        assert_eq!((snap.events.len(), snap.dropped), (CAP, 5));
        assert_eq!(snap.events[0].seq, 5);
    }

    #[test]
    fn an_autosave_session_ends_when_the_game_closes() {
        let dir = scratch("closed");
        let saves = dir.join("saves");
        std::fs::create_dir_all(&saves).unwrap();
        let target = Target {
            name: "gone".into(),
            app: dir.join("never-running.app"),
            mod_dir: dir.join("mods"),
            ..Default::default()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let hub = Hub::new(
            // The hub's own statuses aren't the session's.
            move |n| {
                if !matches!(n.event, Event::Status { .. }) {
                    let _ = tx.send(n.event.clone());
                }
            },
            |_| {},
        );
        let rec = Recorder::run(
            Pick::Saves(saves),
            None,
            &target,
            Arc::default(),
            &dir,
            &hub,
        );
        assert_eq!(rec.session.source, Source::Saves);
        let started = rx.recv().unwrap();
        assert!(matches!(started, Event::Started { .. }));
        let ended = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let reason = CLOSED.into();
        assert_eq!(ended, Event::Ended { reason });
        drop(rec);
    }
}

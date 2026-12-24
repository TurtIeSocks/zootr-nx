//! The Archipelago client on the Play page: the installed seed's slot
//! connected to a room, its notes sent to the page as events.

use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;
use zootr_ap::client::{self, Note, Room};
use zootr_live::live;
use zootr_services::config::{Config, Target};
use zootr_services::history::History;
use zootr_services::playthroughs::Runs;

use crate::checks::Checks;
use crate::{Live, Res, blocking};

/// The most log lines kept for a page opened mid-run.
const KEPT: usize = 200;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ApStatus {
    #[default]
    Offline,
    Connecting,
    Connected,
    Refused,
}

/// What the page shows: the status and the log so far.
#[derive(Clone, Default, Serialize, Type)]
pub(crate) struct ApState {
    status: ApStatus,
    log: Vec<String>,
}

/// A status change or a log line, or the page's log started over.
#[derive(Clone, Serialize, Type)]
pub(crate) struct ApEvent {
    status: ApStatus,
    line: Option<String>,
    /// The log so far is another seed's: drop it before taking `line`.
    clear: bool,
}

impl tauri_specta::Event for ApEvent {
    const NAME: &'static str = "ap-event";
}

/// The running client: what stops it, and what the page shows.
#[derive(Default)]
pub(crate) struct Ap(Mutex<Held>);

#[derive(Default)]
struct Held {
    /// Dropped to stop the running client.
    stop: Option<Sender<()>>,
    /// A run's thread hasn't ended yet, stopped or not. One stopped by
    /// Disconnect can be mid-give for seconds, so no new run starts until it
    /// ends: two on one game would give the same item twice.
    running: bool,
    /// The latest run's number. A run stopped by Disconnect can still be
    /// winding down when the next one starts, and must leave it alone.
    run: u64,
    state: ApState,
}

impl Ap {
    /// The latest run's number.
    fn latest(&self) -> u64 {
        self.0.lock().unwrap().run
    }

    /// Start a run stopped by dropping `stop`, its number, unless one is
    /// running or still stopping, or the latest run's number has moved on
    /// from `since`: what was loaded since then is another seed's.
    fn start(&self, stop: Sender<()>, since: u64) -> Res<u64> {
        let mut held = self.0.lock().unwrap();
        if held.stop.is_some() {
            return Err("The client is already running".into());
        }
        if held.running {
            return Err("The last connection is still closing. Try again in a moment.".into());
        }
        if held.run != since {
            return Err("The seed changed while connecting. Connect again.".into());
        }
        held.run += 1;
        held.running = true;
        held.stop = Some(stop);
        held.state.log.clear();
        Ok(held.run)
    }

    /// Applies `change` to what's held and sends the event it returns. The
    /// change and the send share one lock, so a run's check that it's still
    /// the latest can't go stale before its change lands.
    fn apply(&self, app: &AppHandle, change: impl FnOnce(&mut Held) -> Option<ApEvent>) {
        let mut held = self.0.lock().unwrap();
        if let Some(event) = change(&mut held) {
            let _ = event.emit(app);
        }
    }

    /// The installed seed changed: stop the running client and start the page
    /// over, so the new seed's panel never shows the old slot's run.
    pub(crate) fn reset(&self, app: &AppHandle) {
        self.apply(app, |held| {
            app.state::<Checks>().forget_room();
            Some(held.reset())
        });
    }

    /// Takes run `run`'s note, about seed `seed`.
    fn note(&self, app: &AppHandle, run: u64, seed: u32, note: &Note) {
        // What the room knows goes to the Checks tab, not the log.
        if let Note::RoomChecked(_) | Note::RoomHints(_) = note {
            let checks = app.state::<Checks>();
            let mut latest = false;
            self.apply(app, |held| {
                latest = held.run == run;
                if latest {
                    checks.keep_room(seed, note);
                }
                None
            });
            // The trackers can be held while one is built, so they're told
            // with the client let go: its page and Disconnect never wait.
            if latest {
                checks.tell_room(app, seed, note);
            }
            return;
        }
        let status = match note {
            Note::Connecting | Note::Lost(..) => Some(ApStatus::Connecting),
            Note::Connected => Some(ApStatus::Connected),
            Note::Refused(_) => Some(ApStatus::Refused),
            _ => None,
        };
        // The server's confirmations are for timings, not the page.
        let line =
            (!matches!(note, Note::Connecting | Note::Confirmed(_))).then(|| note.to_string());
        self.apply(app, |held| held.say(run, status, line));
    }
}

impl Held {
    /// Keep `run`'s status, and a line when there is one, and the event that
    /// sends them. `None` when a newer run owns the page now.
    fn say(&mut self, run: u64, status: Option<ApStatus>, line: Option<String>) -> Option<ApEvent> {
        if self.run != run {
            return None;
        }
        let state = &mut self.state;
        state.status = status.unwrap_or(state.status);
        if let Some(l) = &line {
            state.log.push(l.clone());
            let over = state.log.len().saturating_sub(KEPT);
            state.log.drain(..over);
        }
        Some(ApEvent {
            status: state.status,
            line,
            clear: false,
        })
    }

    /// Stop the client and forget its run. A new run number leaves the old
    /// thread, still winding down, unable to write to the page. It still
    /// holds off the next run until it ends.
    fn reset(&mut self) -> ApEvent {
        self.stop = None;
        self.run += 1;
        self.state = ApState::default();
        ApEvent {
            status: ApStatus::Offline,
            line: None,
            clear: true,
        }
    }

    /// `run` ended: it reads as disconnected unless it was refused. `None`
    /// when there's nothing to send, or a newer run owns the page now.
    fn end(&mut self, run: u64) -> Option<ApEvent> {
        // Only one thread runs at a time, so this is the one that just ended.
        self.running = false;
        if self.run != run {
            return None;
        }
        self.stop = None;
        if self.state.status == ApStatus::Refused {
            return None;
        }
        self.say(run, Some(ApStatus::Offline), Some("disconnected".into()))
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn ap_state(app: AppHandle) -> ApState {
    app.state::<Ap>().0.lock().unwrap().state.clone()
}

/// Connect the game of the run playing to `server` as its seed's slot,
/// refused unless that's run `run`, when named. It keeps reconnecting until
/// [`ap_disconnect`], or a refusal.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ap_connect(
    app: AppHandle,
    run: Option<String>,
    server: String,
    password: Option<String>,
) -> Res<()> {
    let since = app.state::<Ap>().latest();
    let handle = app.clone();
    let (mut parts, seed) = blocking(move || {
        let config = Config::load()?;
        let (target, id) = playing(&config, run.as_deref())?;
        let gd = handle.state::<Live>().gamedata(&config)?;
        let target = live::Game::attach(&target)?;
        let parts = zootr_live::ap::live::of_seed(&config.romfs()?, gd, target, id)?;
        Ok((parts, id))
    })
    .await?;
    let (send, stop) = channel();
    let run = app.state::<Ap>().start(send, since)?;
    let room = Room {
        server,
        slot: parts.slot.clone(),
        password: password.filter(|p| !p.is_empty()),
    };
    std::thread::spawn(move || {
        let ap = app.state::<Ap>();
        let client = || {
            client::run(&room, &parts.book, &mut parts.game, &stop, &mut |n| {
                ap.note(&app, run, seed, &n);
            });
        };
        until_done(client, || ap.apply(&app, |held| held.end(run)));
    });
    Ok(())
}

/// Does `work`, then `end`, a panic in `work` going on after it.
fn until_done(work: impl FnOnce(), end: impl FnOnce()) {
    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
    end();
    if let Err(panic) = done {
        std::panic::resume_unwind(panic);
    }
}

/// The target and seed of the run playing, refused unless it's `run`,
/// when named.
fn playing(config: &Config, run: Option<&str>) -> anyhow::Result<(Target, u32)> {
    let history = History::load()?;
    let runs = Runs::load()?;
    let now = runs.playing_now(config, &history, Target::running);
    let now = now.filter(|p| run.is_none_or(|r| r == p.id));
    let now = now.context("Play this run first")?;
    let id = now
        .seed_id()
        .context("Generate this run's seed on Play first.")?;
    Ok((config.named(&now.target)?.clone(), id))
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn ap_disconnect(app: AppHandle) {
    // Dropping the sender stops the client at its next look.
    app.state::<Ap>().0.lock().unwrap().stop = None;
}

/// This build's znx.apworld, or empty when it has none (see build.rs).
const APWORLD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/znx.apworld"));

/// Whether this build carries its znx.apworld. Release builds do.
#[tauri::command]
#[specta::specta]
pub(crate) fn apworld_bundled() -> bool {
    !APWORLD.is_empty()
}

/// Saves this build's znx.apworld to `path`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn save_apworld(path: String) -> Res<()> {
    blocking(move || {
        anyhow::ensure!(!APWORLD.is_empty(), "This build has no znx.apworld");
        zootr_game::durable::replace(path.as_ref(), APWORLD)
            .with_context(|| format!("Couldn't save {path}"))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_run_waits_for_the_stopped_one_to_end() {
        let ap = Ap::default();
        let (send, _old) = channel();
        let old = ap.start(send, ap.latest()).unwrap();
        let (send, _) = channel();
        assert!(ap.start(send, ap.latest()).is_err(), "one run at a time");
        ap.0.lock().unwrap().stop = None;
        let (send, _) = channel();
        assert!(
            ap.start(send, ap.latest()).is_err(),
            "a stopped run winding down could still give an item"
        );
        let ended = ap.0.lock().unwrap().end(old).expect("an ended run says so");
        assert!(ended.status == ApStatus::Offline);
        assert_eq!(ended.line.as_deref(), Some("disconnected"));
        let (send, _new_stop) = channel();
        let new = ap.start(send, ap.latest()).unwrap();
        let mut held = ap.0.lock().unwrap();
        assert!(
            held.say(new, Some(ApStatus::Connected), Some("in".into()))
                .is_some()
        );
        assert!(held.say(old, Some(ApStatus::Connecting), None).is_none());
        assert_eq!(held.state.log, ["in"]);
    }

    #[test]
    fn a_new_install_stops_the_run_and_clears_the_page() {
        let ap = Ap::default();
        let (send, stop) = channel();
        let run = ap.start(send, ap.latest()).unwrap();
        let mut held = ap.0.lock().unwrap();
        held.say(run, Some(ApStatus::Refused), Some("refused".into()));
        let event = held.reset();
        assert!(event.clear && event.status == ApStatus::Offline);
        assert!(held.stop.is_none(), "the sender is dropped");
        assert!(stop.recv().is_err(), "the client sees the stop");
        assert!(held.state.status == ApStatus::Offline);
        assert!(held.state.log.is_empty());
        assert!(held.say(run, Some(ApStatus::Connected), None).is_none());
        drop(held);
        let (send, _) = channel();
        assert!(
            ap.start(send, ap.latest()).is_err(),
            "the old run is still winding down"
        );
        assert!(
            ap.0.lock().unwrap().end(run).is_none(),
            "the old run can't write back"
        );
        let (send, _stop) = channel();
        assert!(
            ap.start(send, ap.latest()).is_ok(),
            "a new seed can connect"
        );
    }

    /// A client that panics still ends its run, or no later one could start
    /// until the app restarts.
    #[test]
    fn a_run_that_panics_still_ends() {
        let ap = Ap::default();
        let (send, _stop) = channel();
        let run = ap.start(send, ap.latest()).unwrap();
        let ended = |ap: &Ap| drop(ap.0.lock().unwrap().end(run));
        let client = std::panic::AssertUnwindSafe(|| {
            until_done(|| panic!("FakeClient broke"), || ended(&ap));
        });
        assert!(std::panic::catch_unwind(client).is_err());
        let (send, _) = channel();
        assert!(ap.start(send, ap.latest()).is_ok());
    }

    #[test]
    fn a_refused_run_ends_without_a_disconnect() {
        let ap = Ap::default();
        let (send, _stop) = channel();
        let run = ap.start(send, ap.latest()).unwrap();
        let mut held = ap.0.lock().unwrap();
        held.say(run, Some(ApStatus::Refused), Some("refused".into()));
        assert!(held.end(run).is_none());
        assert!(held.stop.is_none());
        assert!(held.state.status == ApStatus::Refused);
    }

    #[test]
    fn a_connect_overtaken_by_a_new_install_gives_up() {
        let ap = Ap::default();
        let since = ap.latest();
        // A new seed installed while the connect was loading.
        ap.0.lock().unwrap().reset();
        let (send, stop) = channel();
        assert!(ap.start(send, since).is_err(), "it loaded the old seed");
        assert!(stop.recv().is_err());
        let (send, _stop) = channel();
        assert!(ap.start(send, ap.latest()).is_ok());
    }
}

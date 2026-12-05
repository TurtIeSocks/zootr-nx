//! The pop outs the game's window places: docked beside it ([`super::dock`])
//! or overlays on it ([`super::overlay`]). While any is, a thread reads
//! where the game's window is ten times a second, says so when it changes
//! ([`GameFrame`]), and moves them to fit. For overlays it also reads the
//! left stick's clicks, shows and hides each by its [`Show`] (all show
//! with no game, so none is out of reach), and hides the
//! game's minimap while the app's own is one.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewWindow};
use tauri_specta::Event as _;
use zootr::config::Config;
use zootr_live::game_window::{self, Frame};

use super::dock::{self, DockSide};
use super::overlay::{OnGame, OverlayShape, Show, Toggle};

/// How often the game's window is read.
const TICK: Duration = Duration::from_millis(100);
/// Every this many ticks the game's processes are found again, since the
/// target can change and the game can restart, and a hidden minimap is
/// asked for again, for a game started since.
const PIDS_EVERY: u32 = 20;
/// The pop out that stands in for the game's minimap.
pub(crate) const MINIMAP: &str = "minimap";
/// Whether the game's minimap is hidden, as the app last asked.
static HID_MINIMAP: AtomicBool = AtomicBool::new(false);

/// Whether the app is hiding the game's minimap.
pub(crate) fn hides_minimap() -> bool {
    HID_MINIMAP.load(Ordering::Relaxed)
}

/// Where the game's window is, or none while there's no game.
#[derive(Clone, Serialize, Type)]
pub(crate) struct GameFrame(Option<Frame>);

impl tauri_specta::Event for GameFrame {
    const NAME: &'static str = "game-frame";
}

/// Whether the overlays are being arranged: each shows its bar and takes
/// clicks, to be dragged and resized.
#[derive(Clone, Serialize, Type)]
pub(crate) struct Arranging(bool);

impl tauri_specta::Event for Arranging {
    const NAME: &'static str = "arranging";
}

/// The docked pop outs, in the order they docked (the order they stack
/// in), the overlays, and the game's window as last seen.
#[derive(Default)]
pub(crate) struct Placed(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    docked: Vec<(String, DockSide)>,
    overlays: Vec<(String, OverlayShape)>,
    arranging: bool,
    watching: bool,
    frame: Option<Frame>,
}

impl Placed {
    /// Docks `label` to `side` (moving it there if it was placed
    /// otherwise), starts the watch if it isn't running, and returns the
    /// game's window as last seen.
    pub(crate) fn dock(&self, app: &AppHandle, label: String, side: DockSide) -> Option<Frame> {
        let mut inner = self.0.lock().unwrap();
        inner.overlays.retain(|(l, _)| *l != label);
        match inner.docked.iter_mut().find(|(l, _)| *l == label) {
            Some(entry) => entry.1 = side,
            None => inner.docked.push((label, side)),
        }
        inner.watch(app);
        inner.frame
    }

    /// Makes `label` an overlay: `on` the game where it says, or where
    /// `window` is now, which it returns once the game is seen.
    pub(crate) fn overlay(
        &self,
        app: &AppHandle,
        window: &WebviewWindow,
        mut overlay: OverlayShape,
    ) -> (Option<Frame>, Option<OnGame>) {
        let mut inner = self.0.lock().unwrap();
        let label = window.label().to_string();
        inner.docked.retain(|(l, _)| *l != label);
        if overlay.on.is_none()
            && let Some(game) = inner.frame
        {
            overlay.on = dock::logical_frame(window).map(|w| OnGame::from(&w, &game));
        }
        match inner.overlays.iter_mut().find(|(l, _)| *l == label) {
            Some(entry) => entry.1 = overlay,
            None => inner.overlays.push((label, overlay)),
        }
        let passes = !overlay.clicks && !inner.arranging;
        if let Err(e) = window.set_ignore_cursor_events(passes) {
            log::warn!("{}: couldn't let clicks through: {e}", window.label());
        }
        inner.watch(app);
        (inner.frame, overlay.on)
    }

    /// Takes `label` out of the placed, if it was there. Says whether it
    /// was an overlay, which the watch may have hidden.
    pub(crate) fn unplace(&self, label: &str) -> (Option<Frame>, bool) {
        let mut inner = self.0.lock().unwrap();
        inner.docked.retain(|(l, _)| l != label);
        let was = inner.overlays.len();
        inner.overlays.retain(|(l, _)| l != label);
        (inner.frame, inner.overlays.len() != was)
    }

    /// Starts or ends arranging the overlays, letting clicks through each
    /// again as its own setting says once it ends.
    pub(crate) fn arrange(&self, app: &AppHandle, on: bool) {
        let mut inner = self.0.lock().unwrap();
        inner.arranging = on;
        for (label, overlay) in &inner.overlays {
            if let Some(window) = app.get_webview_window(label)
                && let Err(e) = window.set_ignore_cursor_events(!overlay.clicks && !on)
            {
                log::warn!("{label}: couldn't let clicks through: {e}");
            }
        }
        if let Err(e) = Arranging(on).emit(app) {
            log::warn!("Couldn't say the overlays are being arranged: {e}");
        }
    }

    /// Where `window` is now, as a part of the game's window, kept as the
    /// overlay's spot: while arranging, or when it has none yet (made an
    /// overlay before the game was seen). None otherwise (the watch's own
    /// moves aren't a new spot), with no game, or for no overlay.
    pub(crate) fn spot(&self, window: &WebviewWindow) -> Option<OnGame> {
        let mut inner = self.0.lock().unwrap();
        let (game, arranging) = (inner.frame?, inner.arranging);
        let (_, overlay) = (inner.overlays.iter_mut()).find(|(l, _)| l == window.label())?;
        if !arranging && overlay.on.is_some() {
            return None;
        }
        let on = OnGame::from(&dock::logical_frame(window)?, &game);
        overlay.on = Some(on);
        Some(on)
    }

    pub(crate) fn arranging(&self) -> bool {
        self.0.lock().unwrap().arranging
    }
}

impl Inner {
    /// Starts the watch if it isn't running.
    fn watch(&mut self, app: &AppHandle) {
        if !self.watching {
            self.watching = true;
            let app = app.clone();
            std::thread::spawn(move || watch(&app));
        }
    }
}

/// What the watch keeps between reads.
#[derive(Default)]
struct Seen {
    pids: Vec<i32>,
    told: Option<Option<Frame>>,
    toggle: Toggle,
    /// Each overlay's window as last shown or hidden.
    up: HashMap<String, bool>,
}

/// Reads the game's window until nothing is placed, moving the placed
/// windows after it.
fn watch(app: &AppHandle) {
    let placed = app.state::<Placed>();
    let mut seen = Seen::default();
    for tick in 0u32.. {
        let (docked, overlays, arranging) = {
            let mut inner = placed.0.lock().unwrap();
            // A pop out closed while placed never unplaces itself.
            let open = |l: &String| app.get_webview_window(l).is_some();
            inner.docked.retain(|(l, _)| open(l));
            inner.overlays.retain(|(l, _)| open(l));
            (
                inner.docked.clone(),
                inner.overlays.clone(),
                inner.arranging,
            )
        };
        let minimap = overlays.iter().any(|(l, _)| l == MINIMAP);
        if minimap != hides_minimap() || (minimap && tick % PIDS_EVERY == 0) {
            hide_minimap(minimap);
        }
        if docked.is_empty() && overlays.is_empty() {
            let mut inner = placed.0.lock().unwrap();
            // Checked again under the lock, so a pop out placed meanwhile
            // isn't left with no watch.
            if inner.docked.is_empty() && inner.overlays.is_empty() {
                inner.watching = false;
                return;
            }
            continue;
        }
        if tick % PIDS_EVERY == 0 {
            seen.pids = target_app()
                .and_then(|app| game_window::pids(&app).ok())
                .unwrap_or_default();
        }
        let frame = game_window::main_window(&seen.pids)
            .ok()
            .flatten()
            .map(|w| w.frame);
        placed.0.lock().unwrap().frame = frame;
        if seen.told != Some(frame) {
            seen.told = Some(frame);
            if let Err(e) = GameFrame(frame).emit(app) {
                log::warn!("Couldn't say where the game's window is: {e}");
            }
        }
        if frame.is_some() && overlays.iter().any(|(_, o)| o.show != Show::Always) {
            match crate::dev_panel::dev_game().and_then(|dev| dev.stick()) {
                Ok(stick) => seen.toggle.read(stick),
                Err(e) => log::debug!("The left stick can't be read: {e:#}"),
            }
        }
        if let Some(game) = frame {
            dock::place_all(app, game, &docked);
            if !arranging {
                place_overlays(app, game, &overlays);
            }
        }
        show_overlays(app, &mut seen, frame.is_some(), &overlays, arranging);
        std::thread::sleep(TICK);
    }
}

/// Hides the game's minimap, or gives it back.
fn hide_minimap(hide: bool) {
    match crate::dev_panel::dev_game().and_then(|dev| dev.hide_minimap(hide)) {
        Ok(()) => HID_MINIMAP.store(hide, Ordering::Relaxed),
        Err(e) => log::debug!("The game's minimap can't be switched: {e:#}"),
    }
}

/// The selected target's app, the one Play starts.
fn target_app() -> Option<PathBuf> {
    Some(Config::load().ok()?.target().ok()?.app)
}

/// Moves each overlay to its part of `game`, and sizes it to it unless it
/// sizes itself.
fn place_overlays(app: &AppHandle, game: Frame, overlays: &[(String, OverlayShape)]) {
    for (label, overlay) in overlays {
        let (Some(window), Some(on)) = (app.get_webview_window(label), overlay.on) else {
            continue;
        };
        let to = on.of(&game);
        let Some(now) = dock::logical_frame(&window) else {
            continue;
        };
        let off = |a: f64, b: f64| (a - b).abs() > 1.0;
        if (off(now.x, to.x) || off(now.y, to.y))
            && let Err(e) = window.set_position(LogicalPosition::new(to.x, to.y))
        {
            log::warn!("Couldn't place {label} on the game: {e}");
        }
        if !overlay.fits
            && (off(now.width, to.width) || off(now.height, to.height))
            && let Err(e) = window.set_size(LogicalSize::new(to.width, to.height))
        {
            log::warn!("Couldn't size {label} to the game: {e}");
        }
    }
}

/// Shows each overlay that's up and hides the rest. While there's no game
/// every one shows where it sits, so its menu can still be reached.
fn show_overlays(
    app: &AppHandle,
    seen: &mut Seen,
    game: bool,
    overlays: &[(String, OverlayShape)],
    arranging: bool,
) {
    seen.up.retain(|l, _| overlays.iter().any(|(o, _)| o == l));
    for (label, overlay) in overlays {
        let up = !game || seen.toggle.shows(overlay.show, arranging);
        if seen.up.get(label) == Some(&up) {
            continue;
        }
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        let done = match up {
            true => window.show(),
            false => window.hide(),
        };
        match done {
            Ok(()) => {
                seen.up.insert(label.clone(), up);
            }
            Err(e) => log::warn!("Couldn't show or hide {label}: {e}"),
        }
    }
}

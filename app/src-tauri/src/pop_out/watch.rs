//! The pop outs the game's window places: docked beside it ([`super::dock`])
//! or overlays on it ([`super::overlay`]). While any is, a thread reads
//! where the game's window is ten times a second, says so when it changes
//! ([`GameFrame`]), and moves them to fit. For overlays it also reads the
//! left stick's clicks, shows and hides each by its [`Show`], and hides the
//! game's minimap while the app's own is one, and tells each overlay when
//! the cursor moves on it ([`Hovered`]). Overlays live with the game:
//! they show only while its window is on screen (not with no game, nor
//! with the game on another desktop), and while being arranged, on the
//! game's last frame when it's gone.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, LogicalPosition, Manager, PhysicalPosition, WebviewWindow};
use tauri_specta::Event as _;
use zootr_live::game_window::{self, Frame};
use zootr_services::config::{Config, Target};

use super::dock::{self, DockSide};
use super::overlay::{self, OnGame, OverlayShape, Show, Toggle};
use super::panel::{self, Seat};
use super::{DEV, MINIMAP, pixels};

/// How often the game's window is read.
const TICK: Duration = Duration::from_millis(100);
/// Every this many ticks the game's processes are found again, since the
/// target can change and the game can restart.
const PIDS_EVERY: u32 = 20;
/// Every this many ticks a hidden minimap is hidden again: a loaded save, an
/// age swap or a restart shows it.
const HIDE_EVERY: u32 = 5;
/// The part of `ui.json` that keeps the game's window as last seen still.
const LAST_FRAME: &str = "gameFrame";
/// How long the cursor rests on an overlay before it's no longer hovered,
/// as when the game is played with a controller.
const RESTS: Duration = Duration::from_secs(2);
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

/// Whether the cursor is on overlay `label` and moving. A panel that isn't
/// the key window gets no mouse moves, so its page can't tell by itself.
#[derive(Clone, Serialize, Type)]
pub(crate) struct Hovered {
    label: String,
    on: bool,
}

impl tauri_specta::Event for Hovered {
    const NAME: &'static str = "hovered";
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
    /// The system's number for that window: what overlays are put over.
    game: Option<u32>,
    /// The game's window as last seen, kept across runs: where overlays
    /// are arranged while there's no game.
    last: Option<Frame>,
    /// That window fills a monitor: the game is fullscreen, with no title
    /// bar over its picture.
    full: bool,
    /// The dev panel asked to be put down, as a click would.
    close_toggled: bool,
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
            && let Some((game, picture)) = inner.picture()
        {
            overlay.on = frame_of(window).map(|w| OnGame::of_window(&w, &game, &picture));
        }
        match inner.overlays.iter_mut().find(|(l, _)| *l == label) {
            Some(entry) => entry.1 = overlay,
            None => inner.overlays.push((label, overlay)),
        }
        let passes = !overlay.clicks && !inner.arranging;
        if let Err(e) = panel::passes(window, passes) {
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
                && let Err(e) = panel::passes(&window, !overlay.clicks && !on)
            {
                log::warn!("{label}: couldn't let clicks through: {e}");
            }
        }
        drop(inner);
        if let Err(e) = Arranging(on).emit(app) {
            log::warn!("Couldn't say the overlays are being arranged: {e}");
        }
        super::menu::refresh(app, None);
    }

    /// Where `window` is now, as a part of the game's window, kept as the
    /// overlay's spot: while arranging, or when it has none yet (made an
    /// overlay before the game was seen). None otherwise (the watch's own
    /// moves aren't a new spot), with no game, or for no overlay.
    pub(crate) fn spot(&self, window: &WebviewWindow) -> Option<OnGame> {
        let mut inner = self.0.lock().unwrap();
        let ((game, picture), arranging) = (inner.picture()?, inner.arranging);
        let (_, overlay) = (inner.overlays.iter_mut()).find(|(l, _)| l == window.label())?;
        if !arranging && overlay.on.is_some() {
            return None;
        }
        let on = OnGame::of_window(&frame_of(window)?, &game, &picture);
        overlay.on = Some(on);
        Some(on)
    }

    /// Puts toggled overlays down on the next read, as a left stick click
    /// would: the dev panel's way out by controller.
    pub(crate) fn close_toggled(&self) {
        self.0.lock().unwrap().close_toggled = true;
    }

    /// The overlays' labels.
    pub(crate) fn overlays(&self) -> Vec<String> {
        let inner = self.0.lock().unwrap();
        inner.overlays.iter().map(|(l, _)| l.clone()).collect()
    }

    pub(crate) fn arranging(&self) -> bool {
        self.0.lock().unwrap().arranging
    }

    /// The game's window the overlays are over, if any.
    pub(crate) fn game_id(&self) -> Option<u32> {
        self.0.lock().unwrap().game
    }

    /// The frame overlays sit on now, if any.
    pub(crate) fn game(&self) -> Option<Frame> {
        self.0.lock().unwrap().on()
    }
}

impl Inner {
    /// The frame overlays sit on: the game's window, or while arranging
    /// with no game, where it last was.
    fn on(&self) -> Option<Frame> {
        self.frame.or(self.last.filter(|_| self.arranging))
    }

    /// The frame overlays sit on, and the game's picture in it.
    fn picture(&self) -> Option<(Frame, Frame)> {
        let game = self.on()?;
        Some((game, overlay::picture(&game, self.full)))
    }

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
    /// The harness started the game, for an agent's run: the overlays
    /// treat it as no game, so they stay down and take nothing from it.
    harness: bool,
    told: Option<Option<Frame>>,
    toggle: Toggle,
    /// Link is in play, or the game can't be asked.
    in_play: bool,
    /// The game's window a tick ago, and as last kept in `ui.json`: a frame
    /// is kept once it holds still for a tick.
    steady: Option<Frame>,
    kept: Option<Frame>,
    /// Whether the overlays were being arranged a tick ago.
    arranged: bool,
    /// The minimap switch that last failed: asked again only as the
    /// processes are, since each try attaches.
    unswitched: Option<bool>,
    /// Each overlay's window as last shown or hidden.
    up: HashMap<String, bool>,
    /// Each overlay's window a tick ago, while arranging: one that held
    /// still has been let go.
    held: HashMap<String, Frame>,
    /// The cursor as last read, when it last moved, and each overlay as
    /// last told whether it's hovered.
    cursor: Option<LogicalPosition<f64>>,
    moved: Option<Instant>,
    hovered: HashMap<String, bool>,
    /// Other apps' windows in front of the game: an overlay one covers
    /// steps aside.
    above: Vec<Frame>,
}

impl Seen {
    /// Whether `overlay` is up as far as the game says, while arranging or
    /// not.
    fn shows(&self, overlay: &OverlayShape, arranging: bool) -> bool {
        self.toggle.shows(overlay.show, arranging)
            && (arranging || self.in_play || !overlay.in_play)
    }
}

/// Reads the game's window until nothing is placed, moving the placed
/// windows after it.
fn watch(app: &AppHandle) {
    let placed = app.state::<Placed>();
    let mut seen = Seen {
        kept: crate::ui::saved(LAST_FRAME).and_then(|v| serde_json::from_value(v).ok()),
        ..Seen::default()
    };
    placed.0.lock().unwrap().last = seen.kept;
    if let Some(last) = &seen.kept {
        pixels::recall(app, last);
    }
    for tick in 0u32.. {
        let (docked, overlays, arranging, close) = {
            let mut inner = placed.0.lock().unwrap();
            // A pop out closed while placed never unplaces itself.
            let open = |l: &String| app.get_webview_window(l).is_some();
            inner.docked.retain(|(l, _)| open(l));
            inner.overlays.retain(|(l, _)| open(l));
            (
                inner.docked.clone(),
                inner.overlays.clone(),
                inner.arranging,
                std::mem::take(&mut inner.close_toggled),
            )
        };
        let minimap = overlays.iter().any(|(l, _)| l == MINIMAP);
        let due = tick % PIDS_EVERY == 0;
        let wanted = minimap != hides_minimap() || (minimap && tick % HIDE_EVERY == 0);
        if !seen.harness && wanted && (due || seen.unswitched != Some(minimap)) {
            seen.unswitched = (!hide_minimap(minimap)).then_some(minimap);
        }
        if docked.is_empty() && overlays.is_empty() {
            super::pad::drive(app, false);
            let mut inner = placed.0.lock().unwrap();
            // Checked again under the lock, so a pop out placed meanwhile
            // isn't left with no watch.
            if inner.docked.is_empty() && inner.overlays.is_empty() {
                inner.watching = false;
                inner.game = None;
                return;
            }
            continue;
        }
        if due {
            seen.pids = target()
                .and_then(|target| game_window::pids(&target).ok())
                .unwrap_or_default();
            seen.harness = game_window::harnessed(&seen.pids);
        }
        let screen = match seen.harness {
            true => None,
            false => game_window::on_screen(&seen.pids).ok().flatten(),
        }
        .map(|s| pixels::logical(app, s));
        let frame = screen.as_ref().map(|s| s.game.frame);
        let (id, outer) = (screen.as_ref()).map(|s| (s.game.id, s.outer)).unzip();
        seen.above = screen.map(|s| s.above).unwrap_or_default();
        // Read off the lock: it waits on the main thread, which may be
        // waiting on the lock.
        let last = frame.or(placed.0.lock().unwrap().last);
        let full = last.is_some_and(|f| fills_monitor(app, &f));
        let on = {
            let mut inner = placed.0.lock().unwrap();
            inner.frame = frame;
            inner.game = id;
            inner.last = last;
            inner.full = full;
            inner.picture()
        };
        keep_frame(app, &mut seen, frame);
        if seen.told != Some(frame) {
            seen.told = Some(frame);
            if let Err(e) = GameFrame(frame).emit(app) {
                log::warn!("Couldn't say where the game's window is: {e}");
            }
        }
        if frame.is_some() && overlays.iter().any(|(_, o)| o.show != Show::Always) {
            match crate::dev_panel::watched_game().and_then(|dev| dev.stick()) {
                Ok(stick) => seen.toggle.read(stick),
                Err(e) => log::debug!("The left stick can't be read: {e:#}"),
            }
        }
        if frame.is_some() && overlays.iter().any(|(_, o)| o.in_play) {
            let read = crate::dev_panel::watched_game().and_then(|dev| dev.in_play());
            seen.in_play = read.unwrap_or_else(|e| {
                log::debug!("Whether Link is in play can't be read: {e:#}");
                true
            });
        }
        if close {
            seen.toggle.close();
        }
        if let Some(outer) = outer {
            dock::place_all(app, outer, &docked);
        }
        if panel::staged() {
            seat_overlays(app, &mut seen, on, outer, &overlays);
            super::pad::drive(app, drives(&seen, &overlays, false));
            std::thread::sleep(TICK);
            continue;
        }
        // Arranged where they'd sit on the game, then left to be dragged.
        let started = arranging && !seen.arranged;
        seen.arranged = arranging;
        if let Some((game, picture)) = on {
            if !arranging || (started && frame.is_none()) {
                place_overlays(app, game, picture, &overlays);
            } else if !started {
                snap_let_go(app, &mut seen, game, picture, &overlays);
            }
        }
        if !arranging {
            seen.held.clear();
        }
        show_overlays(app, &mut seen, id, &overlays, arranging);
        super::pad::drive(app, drives(&seen, &overlays, arranging));
        hover_overlays(app, &mut seen, &overlays);
        super::drawer::follow(app, seen.up.get(MINIMAP).copied());
        std::thread::sleep(TICK);
    }
}

/// Where `window` is, to take a spot on the game from. In game mode it
/// never shows, so it's in the top left corner at the size it was built.
fn frame_of(window: &WebviewWindow) -> Option<Frame> {
    if !panel::staged() {
        return pixels::of(window);
    }
    let size = window.inner_size().ok()?;
    Some(Frame {
        x: 0.0,
        y: 0.0,
        width: size.width.into(),
        height: size.height.into(),
    })
}

/// Keeps the game's window in `ui.json` once it has held still for a tick,
/// so overlays can be arranged on it after it's gone, in this run or the
/// next. A fullscreen game slides in and out over a few ticks.
fn keep_frame(app: &AppHandle, seen: &mut Seen, frame: Option<Frame>) {
    let steady = frame.is_some() && frame == seen.steady;
    seen.steady = frame;
    if !steady || frame == seen.kept {
        return;
    }
    let file = app.state::<crate::ui::UiFile>();
    match serde_json::to_value(frame).map_err(anyhow::Error::from) {
        Ok(value) => match crate::ui::keep(&file, LAST_FRAME, value) {
            Ok(()) => seen.kept = frame,
            Err(e) => log::warn!("Couldn't keep where the game's window is: {e:#}"),
        },
        Err(e) => log::warn!("Couldn't keep where the game's window is: {e}"),
    }
}

/// Hides the game's minimap, or gives it back. Whether the game took it.
fn hide_minimap(hide: bool) -> bool {
    match crate::dev_panel::watched_game().and_then(|dev| dev.hide_minimap(hide)) {
        Ok(()) => {
            HID_MINIMAP.store(hide, Ordering::Relaxed);
            true
        }
        Err(e) => {
            log::debug!("The game's minimap can't be switched: {e:#}");
            false
        }
    }
}

/// The selected target, the one Play starts.
fn target() -> Option<Target> {
    Config::load().ok()?.target().ok()
}

/// Moves each overlay to its part of `game`, stuck to the edges of its
/// `picture` it's stuck to, and sizes it to it unless it sizes itself.
fn place_overlays(
    app: &AppHandle,
    game: Frame,
    picture: Frame,
    overlays: &[(String, OverlayShape)],
) {
    for (label, overlay) in overlays {
        let (Some(window), Some(on)) = (app.get_webview_window(label), overlay.on) else {
            continue;
        };
        if let Some(now) = pixels::of(&window) {
            place(
                &window,
                now,
                on.frame_in(&game, &picture, own(overlay, now)),
                overlay.fits,
            );
        }
    }
}

/// The size `overlay` gives itself, `now` where it is, if it sizes itself.
fn own(overlay: &OverlayShape, now: Frame) -> Option<(f64, f64)> {
    overlay.fits.then_some((now.width, now.height))
}

/// Moves `window`, `now` where it is, `to` a frame, and sizes it to it
/// unless it `fits` (sizes itself).
fn place(window: &WebviewWindow, now: Frame, to: Frame, fits: bool) {
    let label = window.label();
    if (dock::off(now.x, to.x) || dock::off(now.y, to.y))
        && let Err(e) = window.set_position(pixels::place(to.x, to.y))
    {
        log::warn!("Couldn't place {label} on the game: {e}");
    }
    if !fits
        && (dock::off(now.width, to.width) || dock::off(now.height, to.height))
        && let Err(e) = window.set_size(pixels::size(to.width, to.height))
    {
        log::warn!("Couldn't size {label} to the game: {e}");
    }
}

/// While arranging, puts each overlay stuck to an edge flush with it once
/// it's let go: once its window holds still for a tick. A drag can't be
/// told apart from its end any other way.
fn snap_let_go(
    app: &AppHandle,
    seen: &mut Seen,
    game: Frame,
    picture: Frame,
    overlays: &[(String, OverlayShape)],
) {
    for (label, overlay) in overlays {
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        let Some(now) = pixels::of(&window) else {
            continue;
        };
        let still = seen.held.insert(label.clone(), now) == Some(now);
        if let Some(on) = overlay
            .on
            .filter(|o| still && (o.snap_x.or(o.snap_y)).is_some())
        {
            place(
                &window,
                now,
                on.frame_in(&game, &picture, own(overlay, now)),
                overlay.fits,
            );
        }
    }
}

/// Whether `frame` fills a monitor, as a fullscreen window does.
fn fills_monitor(app: &AppHandle, frame: &Frame) -> bool {
    let close = |a: f64, b: f64| (a - b).abs() <= 1.0;
    app.available_monitors().is_ok_and(|monitors| {
        monitors.iter().any(|m| {
            let whole = pixels::whole(m);
            close(whole.x, frame.x)
                && close(whole.y, frame.y)
                && close(whole.width, frame.width)
                && close(whole.height, frame.height)
        })
    })
}

/// Shows each overlay that's up, over the `game`'s window, and hides the
/// rest. With no game on screen none is up, unless they're being arranged.
fn show_overlays(
    app: &AppHandle,
    seen: &mut Seen,
    game: Option<u32>,
    overlays: &[(String, OverlayShape)],
    arranging: bool,
) {
    seen.up.retain(|l, _| overlays.iter().any(|(o, _)| o == l));
    for (label, overlay) in overlays {
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        // Another app's window over it is over the game there: it steps
        // aside, as if it were part of the picture.
        let covered =
            || pixels::of(&window).is_some_and(|f| seen.above.iter().any(|a| a.overlaps(&f)));
        let up = (game.is_some() || arranging)
            && seen.shows(overlay, arranging)
            && (arranging || !covered());
        if seen.up.get(label) == Some(&up) {
            // The game may have opened another window since.
            if up && let Err(e) = panel::over(&window, game) {
                log::warn!("Couldn't put {label} over the game: {e}");
            }
            continue;
        }
        let done = match up {
            true => panel::show(&window, game),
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

/// Shows each overlay that's up in game mode's one window, at its part of
/// the `game` and its picture, on the whole `screen`. They can't be
/// arranged there, nor covered or hovered.
fn seat_overlays(
    app: &AppHandle,
    seen: &mut Seen,
    game: Option<(Frame, Frame)>,
    screen: Option<Frame>,
    overlays: &[(String, OverlayShape)],
) {
    let up = |o: &OverlayShape| game.is_some() && seen.shows(o, false);
    let ups: HashMap<_, _> = (overlays.iter())
        .map(|(label, o)| (label.clone(), up(o)))
        .collect();
    let seats = (overlays.iter().filter(|(_, o)| up(o)))
        .filter_map(|(label, o)| {
            Some(Seat {
                label: label.clone(),
                on: o.on?,
                game: game?,
                fits: o.fits,
            })
        })
        .collect();
    seen.up = ups;
    panel::seat(app, screen, seats);
}

/// Whether the controller drives the dev panel: it's an overlay a click
/// brought up, showing, and not being arranged.
fn drives(seen: &Seen, overlays: &[(String, OverlayShape)], arranging: bool) -> bool {
    let toggled = (overlays.iter()).any(|(l, o)| l == DEV && o.show == Show::Toggle);
    toggled && seen.toggle.opened && !arranging && seen.up.get(DEV) == Some(&true)
}

/// Tells each shown overlay whether the cursor is on it, when that changes.
/// It counts only while the cursor moves: one left resting there while the
/// game is played lets the controls fade.
fn hover_overlays(app: &AppHandle, seen: &mut Seen, overlays: &[(String, OverlayShape)]) {
    let Ok(cursor) = app.cursor_position() else {
        return;
    };
    let primary = app.primary_monitor().ok().flatten();
    let scale = pixels::or(primary.map_or(1.0, |m| m.scale_factor()));
    let cursor = in_points(cursor, scale);
    if seen.cursor != Some(cursor) {
        seen.cursor = Some(cursor);
        seen.moved = Some(Instant::now());
    }
    let moving = seen.moved.is_some_and(|t| t.elapsed() < RESTS);
    seen.hovered
        .retain(|l, _| overlays.iter().any(|(o, _)| o == l));
    for (label, _) in overlays {
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        let on = moving
            && seen.up.get(label) == Some(&true)
            && pixels::of(&window).is_some_and(|f| f.contains(cursor.x, cursor.y));
        if seen.hovered.get(label) == Some(&on) {
            continue;
        }
        let told = Hovered {
            label: label.clone(),
            on,
        };
        match told.emit(app) {
            Ok(()) => {
                seen.hovered.insert(label.clone(), on);
            }
            Err(e) => log::warn!("Couldn't tell {label} it's hovered: {e}"),
        }
    }
}

/// The cursor in points, as windows' frames are. On the Mac the app reads
/// it in pixels at the primary monitor's scale, wherever it is, where a
/// window's pixels are at its own monitor's: on a second monitor of
/// another scale the two never lined up. Windows reads both in real
/// pixels, measured at the game's monitor's.
fn in_points(cursor: PhysicalPosition<f64>, scale: f64) -> LogicalPosition<f64> {
    cursor.to_logical(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_is_on_an_overlay_on_a_second_monitor_of_another_scale() {
        // A 1x monitor right of a 2x primary: the overlay sits at 2000 pt,
        // and the cursor at 2100 pt reads as 4200 px, at the primary's 2x.
        let overlay = Frame {
            x: 2000.0,
            y: 100.0,
            width: 280.0,
            height: 280.0,
        };
        let cursor = in_points(PhysicalPosition::new(4200.0, 400.0), 2.0);
        assert!(overlay.contains(cursor.x, cursor.y));
        let cursor = in_points(PhysicalPosition::new(3900.0, 400.0), 2.0);
        assert!(!overlay.contains(cursor.x, cursor.y));
    }

    const GAME: Frame = Frame {
        x: 0.0,
        y: 39.0,
        width: 1800.0,
        height: 1130.0,
    };

    #[test]
    fn an_overlay_only_for_play_hides_out_of_it_but_not_while_arranged() {
        let mut seen = Seen::default();
        let overlay = |in_play| OverlayShape {
            on: None,
            show: Show::Always,
            in_play,
            clicks: false,
            fits: false,
        };
        assert!(!seen.shows(&overlay(true), false));
        assert!(seen.shows(&overlay(false), false));
        assert!(seen.shows(&overlay(true), true));
        seen.in_play = true;
        assert!(seen.shows(&overlay(true), false));
    }

    #[test]
    fn overlays_sit_on_the_game_or_while_arranging_on_where_it_last_was() {
        let mut inner = Inner {
            last: Some(GAME),
            ..Inner::default()
        };
        // No game on screen: nowhere, so they stay hidden.
        assert_eq!(inner.on(), None);
        inner.arranging = true;
        assert_eq!(inner.on(), Some(GAME));
        // The game itself wins over where it last was.
        let moved = Frame { x: 50.0, ..GAME };
        inner.frame = Some(moved);
        assert_eq!(inner.on(), Some(moved));
        inner.arranging = false;
        assert_eq!(inner.on(), Some(moved));
    }
}

//! The logical pixels the game's window and the pop outs placed by it are
//! measured in. The Mac has one space of them for every monitor, and X11
//! one scale. On Windows each monitor has its own scale and places are in
//! real pixels, so everything placed is measured at the scale of the
//! monitor the game is on, whichever one a pop out is on now.

use std::sync::atomic::{AtomicU64, Ordering};

use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Monitor, PhysicalPosition, PhysicalSize, Position,
    Size, WebviewWindow,
};
use zootr_live::game_window::{Frame, OnScreen};

/// The scale of the monitor the game is on, as an `f64`'s bits: 0 until
/// it's seen, and off Windows.
static GAMES: AtomicU64 = AtomicU64::new(0);

/// The one scale everything is measured at, or `own` where there's no one
/// scale.
pub(super) fn or(own: f64) -> f64 {
    games().unwrap_or(own)
}

fn games() -> Option<f64> {
    let scale = f64::from_bits(GAMES.load(Ordering::Relaxed));
    (scale > 0.0).then_some(scale)
}

/// A place as a window is moved there.
pub(super) fn place(x: f64, y: f64) -> Position {
    let at = LogicalPosition::new(x, y);
    match games() {
        Some(scale) => at.to_physical::<i32>(scale).into(),
        None => at.into(),
    }
}

/// A size as a window is given it.
pub(super) fn size(width: f64, height: f64) -> Size {
    let size = LogicalSize::new(width, height);
    match games() {
        Some(scale) => size.to_physical::<u32>(scale).into(),
        None => size.into(),
    }
}

/// Where `window` is.
pub(super) fn of(window: &WebviewWindow) -> Option<Frame> {
    let scale = or(window.scale_factor().ok()?);
    let (at, size) = (window.outer_position().ok()?, window.outer_size().ok()?);
    Some(frame(at, size, scale))
}

/// The whole of `monitor`.
pub(super) fn whole(monitor: &Monitor) -> Frame {
    let scale = or(monitor.scale_factor());
    frame(*monitor.position(), *monitor.size(), scale)
}

/// The usable part of the monitor the middle of `game` is on.
pub(super) fn work_area(app: &AppHandle, game: &Frame) -> Option<Frame> {
    let (x, y) = game.middle();
    let real = games().unwrap_or(1.0);
    let monitor = app.monitor_from_point(x * real, y * real).ok()??;
    let area = monitor.work_area();
    let scale = or(monitor.scale_factor());
    Some(frame(area.position, area.size, scale))
}

fn frame(at: PhysicalPosition<i32>, size: PhysicalSize<u32>, scale: f64) -> Frame {
    Frame {
        x: at.x.into(),
        y: at.y.into(),
        width: size.width.into(),
        height: size.height.into(),
    }
    .shrunk(scale)
}

/// What's on `screen` in logical pixels. The Mac says it in those already.
pub(super) fn logical(app: &AppHandle, screen: OnScreen) -> OnScreen {
    if cfg!(target_os = "macos") {
        return screen;
    }
    let scale = if cfg!(windows) {
        measure(scale_at(&monitors(app, |_| 1.0), &screen.game.frame));
        or(1.0)
    } else {
        // X11 has one for every monitor.
        let monitor = app.primary_monitor().ok().flatten();
        let monitor = monitor.or_else(|| app.available_monitors().ok()?.into_iter().next());
        monitor.map_or(1.0, |m| m.scale_factor())
    };
    let mut game = screen.game;
    game.frame = game.frame.shrunk(scale);
    OnScreen {
        game,
        outer: screen.outer.shrunk(scale),
        above: screen.above.iter().map(|f| f.shrunk(scale)).collect(),
    }
}

/// Measures at the scale of the monitor the game was `last` on, for
/// overlays arranged before it's seen again.
pub(super) fn recall(app: &AppHandle, last: &Frame) {
    if cfg!(windows) && games().is_none() {
        measure(scale_at(&monitors(app, |scale| scale), last));
    }
}

/// Measures at `scale` from now on, if there's one.
fn measure(scale: Option<f64>) {
    if let Some(scale) = scale {
        GAMES.store(scale.to_bits(), Ordering::Relaxed);
    }
}

/// Each monitor where it is, measured at what `by` makes of its scale, and
/// its scale.
fn monitors(app: &AppHandle, by: impl Fn(f64) -> f64) -> Vec<(Frame, f64)> {
    let monitors = app.available_monitors().unwrap_or_default();
    (monitors.iter())
        .map(|m| {
            let scale = m.scale_factor();
            (frame(*m.position(), *m.size(), by(scale)), scale)
        })
        .collect()
}

/// The scale of the one of `monitors` the middle of `game` is on.
fn scale_at(monitors: &[(Frame, f64)], game: &Frame) -> Option<f64> {
    let (x, y) = game.middle();
    let on = monitors.iter().find(|(m, _)| m.contains(x, y));
    on.map(|(_, scale)| *scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_is_measured_at_its_own_monitors_scale() {
        // A 1x monitor, and a 1.5x one right of it.
        let at = |x| PhysicalPosition::new(x, 0);
        let size = |w, h| PhysicalSize::new(w, h);
        let real = [
            (frame(at(0), size(1920, 1080), 1.0), 1.0),
            (frame(at(1920), size(3840, 2160), 1.0), 1.5),
        ];
        let game = frame(at(2100), size(1920, 1080), 1.0);
        assert_eq!(scale_at(&real, &game), Some(1.5));
        // Mostly on the first, it's still the first's.
        let game = frame(at(900), size(1920, 1080), 1.0);
        assert_eq!(scale_at(&real, &game), Some(1.0));
        let gone = frame(at(9000), size(1920, 1080), 1.0);
        assert_eq!(scale_at(&real, &gone), None);
    }
}

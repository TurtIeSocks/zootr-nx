//! Docked pop outs: held against a side of the game's window, following it.
//! While any pop out is docked a thread reads where the game's window is,
//! ten times a second, says so when it changes ([`GameFrame`]), and moves
//! the docked windows to fit. The game's window is never moved: that would
//! take the Accessibility permission on the Mac.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, LogicalPosition, Manager, WebviewWindow};
use tauri_specta::Event as _;
use zootr::config::Config;
use zootr_live::game_window::{self, Frame};

/// How often the game's window is read.
const TICK: Duration = Duration::from_millis(100);
/// Every this many ticks the game's processes are found again, since the
/// target can change and the game can restart.
const PIDS_EVERY: u32 = 20;

/// The side of the game a pop out docks to.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Type)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DockSide {
    Left,
    Right,
    Top,
    Bottom,
}

/// Where the game's window is, or none while there's no game to dock to.
#[derive(Clone, Serialize, Type)]
pub(crate) struct GameFrame(Option<Frame>);

impl tauri_specta::Event for GameFrame {
    const NAME: &'static str = "game-frame";
}

/// The docked pop outs, in the order they docked, which is the order they
/// stack in, and the game's window as last seen.
#[derive(Default)]
pub(crate) struct Docks(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    docked: Vec<(String, DockSide)>,
    watching: bool,
    frame: Option<Frame>,
}

impl Docks {
    /// Docks `label` to `side` (moving it there if it was docked
    /// elsewhere), starts the watch if it isn't running, and returns the
    /// game's window as last seen.
    pub(crate) fn dock(&self, app: &AppHandle, label: String, side: DockSide) -> Option<Frame> {
        let mut inner = self.0.lock().unwrap();
        match inner.docked.iter_mut().find(|(l, _)| *l == label) {
            Some(entry) => entry.1 = side,
            None => inner.docked.push((label, side)),
        }
        if !inner.watching {
            inner.watching = true;
            let app = app.clone();
            std::thread::spawn(move || watch(&app));
        }
        inner.frame
    }

    /// Takes `label` out of the docked, if it was there. The watch ends on
    /// its own once none are left.
    pub(crate) fn undock(&self, label: &str) -> Option<Frame> {
        let mut inner = self.0.lock().unwrap();
        inner.docked.retain(|(l, _)| l != label);
        inner.frame
    }
}

/// Reads the game's window until nothing is docked, moving the docked
/// windows after it.
fn watch(app: &AppHandle) {
    let docks = app.state::<Docks>();
    let mut pids = Vec::new();
    let mut told: Option<Option<Frame>> = None;
    for tick in 0u32.. {
        let docked = {
            let mut inner = docks.0.lock().unwrap();
            // A pop out closed while docked never undocks itself.
            inner
                .docked
                .retain(|(l, _)| app.get_webview_window(l).is_some());
            if inner.docked.is_empty() {
                inner.watching = false;
                return;
            }
            inner.docked.clone()
        };
        if tick % PIDS_EVERY == 0 {
            pids = target_app()
                .and_then(|app| game_window::pids(&app).ok())
                .unwrap_or_default();
        }
        let frame = game_window::main_window(&pids)
            .ok()
            .flatten()
            .map(|w| w.frame);
        docks.0.lock().unwrap().frame = frame;
        if told != Some(frame) {
            told = Some(frame);
            if let Err(e) = GameFrame(frame).emit(app) {
                log::warn!("Couldn't say where the game's window is: {e}");
            }
        }
        if let Some(game) = frame {
            place_all(app, game, &docked);
        }
        std::thread::sleep(TICK);
    }
}

/// The selected target's app, the one Play starts.
fn target_app() -> Option<PathBuf> {
    Some(Config::load().ok()?.target().ok()?.app)
}

/// Moves each docked window to its place beside `game`.
fn place_all(app: &AppHandle, game: Frame, docked: &[(String, DockSide)]) {
    let work = work_area(app, &game).unwrap_or(game);
    for side in [
        DockSide::Left,
        DockSide::Right,
        DockSide::Top,
        DockSide::Bottom,
    ] {
        let windows: Vec<WebviewWindow> = docked
            .iter()
            .filter(|(_, s)| *s == side)
            .filter_map(|(l, _)| app.get_webview_window(l))
            .collect();
        let sizes: Vec<(f64, f64)> = windows.iter().filter_map(logical_size).collect();
        if sizes.len() != windows.len() {
            continue;
        }
        for (window, (x, y)) in windows.iter().zip(place(&game, side, &sizes, &work)) {
            let at = window
                .outer_position()
                .ok()
                .zip(window.scale_factor().ok())
                .map(|(p, scale)| p.to_logical::<f64>(scale));
            let moved = at.is_none_or(|at| (at.x - x).abs() > 1.0 || (at.y - y).abs() > 1.0);
            if moved && let Err(e) = window.set_position(LogicalPosition::new(x, y)) {
                log::warn!("Couldn't dock {}: {e}", window.label());
            }
        }
    }
}

fn logical_size(window: &WebviewWindow) -> Option<(f64, f64)> {
    let size = window
        .outer_size()
        .ok()?
        .to_logical::<f64>(window.scale_factor().ok()?);
    Some((size.width, size.height))
}

/// The usable part of the screen the game is on, in logical pixels.
fn work_area(app: &AppHandle, game: &Frame) -> Option<Frame> {
    let (x, y) = (game.x + game.width / 2.0, game.y + game.height / 2.0);
    let monitor = app.monitor_from_point(x, y).ok()??;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let at = area.position.to_logical::<f64>(scale);
    let size = area.size.to_logical::<f64>(scale);
    Some(Frame {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    })
}

/// Where windows of `sizes` go on `side` of `game`, in order: left and
/// right stack downward from the game's top, top and bottom rightward from
/// its left. One that won't fit on `work` beside the game is moved back
/// onto it, over the game.
fn place(game: &Frame, side: DockSide, sizes: &[(f64, f64)], work: &Frame) -> Vec<(f64, f64)> {
    let mut along = 0.0;
    sizes
        .iter()
        .map(|&(width, height)| {
            let (x, y) = match side {
                DockSide::Left => (game.x - width, game.y + along),
                DockSide::Right => (game.x + game.width, game.y + along),
                DockSide::Top => (game.x + along, game.y - height),
                DockSide::Bottom => (game.x + along, game.y + game.height),
            };
            along += match side {
                DockSide::Left | DockSide::Right => height,
                DockSide::Top | DockSide::Bottom => width,
            };
            (
                clamp(x, work.x, work.x + work.width - width),
                clamp(y, work.y, work.y + work.height - height),
            )
        })
        .collect()
}

/// `v` within `low..=high`, or at `low` when the window is bigger than the
/// room.
fn clamp(v: f64, low: f64, high: f64) -> f64 {
    v.min(high).max(low)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Frame = Frame {
        x: 0.0,
        y: 25.0,
        width: 1920.0,
        height: 1055.0,
    };
    const GAME: Frame = Frame {
        x: 400.0,
        y: 100.0,
        width: 1280.0,
        height: 720.0,
    };

    #[test]
    fn right_stacks_down_from_the_games_top() {
        let at = place(
            &GAME,
            DockSide::Right,
            &[(200.0, 300.0), (200.0, 28.0)],
            &SCREEN,
        );
        assert_eq!(at, vec![(1680.0, 100.0), (1680.0, 400.0)]);
    }

    #[test]
    fn left_lines_each_up_by_its_own_width() {
        let at = place(
            &GAME,
            DockSide::Left,
            &[(300.0, 100.0), (150.0, 100.0)],
            &SCREEN,
        );
        assert_eq!(at, vec![(100.0, 100.0), (250.0, 200.0)]);
    }

    #[test]
    fn top_and_bottom_stack_rightward_from_the_games_left() {
        let sizes = [(300.0, 50.0), (200.0, 60.0)];
        let top = place(&GAME, DockSide::Top, &sizes, &SCREEN);
        assert_eq!(top, vec![(400.0, 50.0), (700.0, 40.0)]);
        let bottom = place(&GAME, DockSide::Bottom, &sizes, &SCREEN);
        assert_eq!(bottom, vec![(400.0, 820.0), (700.0, 820.0)]);
    }

    #[test]
    fn a_window_with_no_room_comes_back_onto_the_screen_over_the_game() {
        // 1680 + 400 runs off a 1920 screen, so it sits flush on its right.
        let at = place(&GAME, DockSide::Right, &[(400.0, 300.0)], &SCREEN);
        assert_eq!(at, vec![(1520.0, 100.0)]);
        // Stacked past the bottom, it rests on the bottom edge.
        let at = place(
            &GAME,
            DockSide::Right,
            &[(200.0, 900.0), (200.0, 300.0)],
            &SCREEN,
        );
        assert_eq!(at[1], (1680.0, 780.0));
    }

    #[test]
    fn a_fullscreen_game_keeps_docked_windows_on_the_screen() {
        let at = place(&SCREEN, DockSide::Left, &[(250.0, 400.0)], &SCREEN);
        assert_eq!(at, vec![(0.0, 25.0)]);
    }

    #[test]
    fn a_window_bigger_than_the_room_starts_at_its_edge() {
        assert_eq!(clamp(500.0, 25.0, -100.0), 25.0);
    }
}

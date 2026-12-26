//! Docked pop outs: held against a side of the game's window, following it
//! as [`super::watch`] reads it. The game's window is never moved: that
//! would take the Accessibility permission on the Mac.

use serde::Deserialize;
use specta::Type;
use tauri::{AppHandle, Manager, WebviewWindow};
use zootr_live::game_window::Frame;

use super::pixels;

/// The side of the game a pop out docks to.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Type)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DockSide {
    Left,
    Right,
    Top,
    Bottom,
}

/// Moves each docked window to its place beside `game`.
pub(super) fn place_all(app: &AppHandle, game: Frame, docked: &[(String, DockSide)]) {
    let work = pixels::work_area(app, &game).unwrap_or(game);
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
        let frames: Vec<Frame> = windows.iter().filter_map(pixels::of).collect();
        if frames.len() != windows.len() {
            continue;
        }
        let sizes: Vec<_> = frames.iter().map(|f| (f.width, f.height)).collect();
        let places = place(&game, side, &sizes, &work);
        for ((window, at), (x, y)) in windows.iter().zip(&frames).zip(places) {
            let moved = off(at.x, x) || off(at.y, y);
            if moved && let Err(e) = window.set_position(pixels::place(x, y)) {
                log::warn!("Couldn't dock {}: {e}", window.label());
            }
        }
    }
}

/// Whether `a` and `b` are more than a pixel apart: worth moving or sizing
/// a window for.
pub(super) fn off(a: f64, b: f64) -> bool {
    (a - b).abs() > 1.0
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

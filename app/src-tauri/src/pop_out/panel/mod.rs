//! A floating, docked or overlay pop out takes no focus from the game, so
//! the game keeps reading the controller, and shows over it in fullscreen.
//! A plain window did neither (PR #981). On the Mac it's a non-activating
//! panel ([`mac`]), and on Linux an X11 window the window manager keeps on
//! the game's ([`linux`]), or in the Steam Deck's game mode a part of the
//! one window that shows over the game ([`stage`]). On Windows it's an
//! always-on-top window ([`windows`]).
//!
//! It's built borderless and see-through, which a window can't become
//! later: Window and Floating are different windows, and switching between
//! them opens the pop out again.

use tauri::WebviewWindow;
use zootr_live::game_window::Frame;
#[cfg(not(target_os = "macos"))]
use {zootr_live::game_window, zootr_services::config::Config};

use super::overlay::OnGame;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "linux")]
mod stage;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as imp;
#[cfg(target_os = "macos")]
use mac as imp;
#[cfg(windows)]
use windows as imp;

pub(super) use imp::{forget, is, menu_opens, over, passes, refused, set, show, typing};
#[cfg(target_os = "linux")]
pub(super) use stage::{seat, staged};

/// An overlay that shows in game mode, where all share one window.
#[cfg_attr(not(target_os = "linux"), expect(dead_code))]
pub(super) struct Seat {
    pub label: String,
    /// Its part of the game.
    pub on: OnGame,
    /// Where the game and its picture are on the screen.
    pub game: (Frame, Frame),
    /// It sizes itself, so only its spot is the game's.
    pub fits: bool,
}

/// Whether the overlays share one window, as in the Steam Deck's game mode.
#[cfg(not(target_os = "linux"))]
pub(super) fn staged() -> bool {
    false
}

#[cfg(not(target_os = "linux"))]
pub(super) fn seat(_: &tauri::AppHandle, _: Option<Frame>, _: Vec<Seat>) {}

/// Whether `window` must be opened again to float, or to stop: it was
/// built with a title bar for a window, without one to float.
pub(super) fn reopens(window: &WebviewWindow, floats: bool) -> tauri::Result<bool> {
    Ok(window.is_decorated()? == floats)
}

/// The game's window now, if there is one.
#[cfg(not(target_os = "macos"))]
fn game() -> Option<u32> {
    let target = Config::load().ok()?.target().ok()?;
    let pids = game_window::pids(&target).ok()?;
    Some(game_window::main_window(&pids).ok()??.id)
}

/// Runs `f` on the main thread and waits for it (inline when already
/// there): the system's windows are its alone, and touching one from
/// another thread takes the app down.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn on_main<T: Send + 'static>(
    window: &WebviewWindow,
    f: impl FnOnce(&WebviewWindow) -> tauri::Result<T> + Send + 'static,
) -> tauri::Result<T> {
    let (done, result) = std::sync::mpsc::channel();
    let on_main = window.clone();
    window.run_on_main_thread(move || {
        let _ = done.send(f(&on_main));
    })?;
    result
        .recv()
        .map_err(|_| anyhow::anyhow!("the main thread dropped the window change"))?
}

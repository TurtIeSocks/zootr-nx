//! Windows' floating pop outs: always-on-top windows that never take focus,
//! both from their config. They cover every normal window, so the watch
//! hides one where another app covers the game.

use tauri::{AppHandle, WebviewWindow};
use zootr_live::game_window;

use super::game;

pub(in crate::pop_out) fn refused() -> Option<String> {
    None
}

pub(in crate::pop_out) fn set(_: &WebviewWindow, _: bool) -> tauri::Result<()> {
    Ok(())
}

/// A plain window, which can change shape.
pub(in crate::pop_out) fn is(_: &WebviewWindow) -> bool {
    false
}

/// Keeps `window` in front of the `game`'s window, which fullscreen may put
/// always on top too.
pub(in crate::pop_out) fn over(window: &WebviewWindow, game: Option<u32>) -> tauri::Result<()> {
    match game {
        Some(game) => Ok(game_window::over(id(window)?, game)?),
        None => Ok(()),
    }
}

pub(in crate::pop_out) fn show(window: &WebviewWindow, game: Option<u32>) -> tauri::Result<()> {
    window.show()?;
    over(window, game)
}

/// Whether clicks go through `window` to what's behind it.
pub(in crate::pop_out) fn passes(window: &WebviewWindow, through: bool) -> tauri::Result<()> {
    window.set_ignore_cursor_events(through)
}

/// Lets `window` take the keyboard while a field in it has focus, and gives
/// it back to the game once none does.
pub(in crate::pop_out) fn typing(window: &WebviewWindow, typing: bool) -> tauri::Result<()> {
    window.set_focusable(typing)?;
    if typing {
        return window.set_focus();
    }
    give_back(window)
}

/// A menu takes the keyboard while it's open, from whichever window opens
/// it: the game gets it back after.
pub(in crate::pop_out) fn menu_opens(window: &WebviewWindow, open: bool) -> tauri::Result<()> {
    if open {
        return Ok(());
    }
    give_back(window)
}

pub(in crate::pop_out) fn forget(_: &AppHandle, _: &str) {}

/// Gives the keyboard to the game if `window` has it. A click on another
/// app has already given it to that one.
fn give_back(window: &WebviewWindow) -> tauri::Result<()> {
    if game_window::focused(id(window)?)
        && let Some(game) = game()
    {
        game_window::focus(game);
    }
    Ok(())
}

/// `window`'s handle, as the game's window's is said.
fn id(window: &WebviewWindow) -> tauri::Result<u32> {
    Ok(window.hwnd()?.0 as usize as u32)
}

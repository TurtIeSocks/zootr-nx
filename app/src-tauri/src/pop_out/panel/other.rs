//! Pop outs where nothing holds them on the game yet: plain windows.

use tauri::{AppHandle, WebviewWindow};

pub(in crate::pop_out) fn set(_: &WebviewWindow, _: bool) -> tauri::Result<()> {
    Ok(())
}

pub(in crate::pop_out) fn is(_: &WebviewWindow) -> bool {
    false
}

pub(in crate::pop_out) fn typing(window: &WebviewWindow, typing: bool) -> tauri::Result<()> {
    window.set_focusable(typing)?;
    if typing { window.set_focus() } else { Ok(()) }
}

pub(in crate::pop_out) fn menu_opens(_: &WebviewWindow, _: bool) -> tauri::Result<()> {
    Ok(())
}

pub(in crate::pop_out) fn forget(_: &AppHandle, _: &str) {}

pub(in crate::pop_out) fn refused() -> Option<String> {
    None
}

pub(in crate::pop_out) fn over(_: &WebviewWindow, _: Option<u32>) -> tauri::Result<()> {
    Ok(())
}

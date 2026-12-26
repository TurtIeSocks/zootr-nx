//! Linux's floating pop outs: X11 windows that take no focus. Always on top
//! doesn't reach over a fullscreen game on every desktop (KDE's keeps it
//! under), but a window that belongs to the game's does, and other apps'
//! windows still cover it. The app is on X11 for this (`lib.rs`'s `run`),
//! through Xwayland on a Wayland desktop, where an app can't place its own
//! windows otherwise.

use std::collections::HashMap;
use std::sync::Mutex;

use gtk::prelude::*;
use tauri::{AppHandle, WebviewWindow};
use zootr_live::game_window;
use zootr_services::config::Config;

use super::on_main;
use super::stage::{self, staged};

/// The game's window each pop out was last put over, by label.
static OVER: Mutex<Option<HashMap<String, Option<u32>>>> = Mutex::new(None);

/// Why the app can't place its own windows, if it can't: it's on Wayland.
/// Asked on the main thread.
pub(in crate::pop_out) fn refused() -> Option<String> {
    let x11 = gtk::gdk::Display::default().is_some_and(|d| d.is::<gdkx11::X11Display>());
    (!x11).then(|| "The app runs on Wayland, which won't let it place its windows".into())
}

/// Keeps a floating `window` from taking focus as it shows. Its config
/// already keeps a click from giving it any, and it off the taskbar.
pub(in crate::pop_out) fn set(window: &WebviewWindow, floats: bool) -> tauri::Result<()> {
    on_main(window, move |w| {
        let gtk = w.gtk_window()?;
        gtk.set_focus_on_map(!floats);
        gtk.set_skip_pager_hint(floats);
        Ok(())
    })
}

/// A plain window, which can change shape.
pub(in crate::pop_out) fn is(_: &WebviewWindow) -> bool {
    false
}

/// Puts `window` over the `game`'s window, or with none over everything,
/// as while it's arranged with no game. Before it shows, so it never shows
/// under the game first.
pub(in crate::pop_out) fn over(window: &WebviewWindow, game: Option<u32>) -> tauri::Result<()> {
    let label = window.label().to_string();
    let last = (OVER.lock().unwrap().as_ref()).and_then(|o| o.get(&label).copied());
    if last == Some(game) {
        return Ok(());
    }
    let id = on_main(window, id)?;
    game_window::belong(id, game)?;
    window.set_always_on_top(game.is_none())?;
    (OVER.lock().unwrap().get_or_insert_default()).insert(label, game);
    Ok(())
}

/// Shows `window` over the `game`'s window ([`over`]). A desktop minimizes
/// it with the game, and may bring it back as it was before that: minimized
/// still, or over every app.
pub(in crate::pop_out) fn show(window: &WebviewWindow, game: Option<u32>) -> tauri::Result<()> {
    over(window, game)?;
    window.unminimize()?;
    window.show()?;
    window.set_always_on_top(game.is_none())
}

/// Whether clicks go through `window` to what's behind it. Tauri's own call
/// panics on a window that hasn't shown yet: GTK keeps this one until it
/// does. Doesn't wait for the main thread, which may be waiting on the
/// caller's lock.
pub(in crate::pop_out) fn passes(window: &WebviewWindow, through: bool) -> tauri::Result<()> {
    let gtk = window.clone();
    window.run_on_main_thread(move || match gtk.gtk_window() {
        Ok(gtk) => {
            let none = through.then(gtk::cairo::Region::create);
            gtk.input_shape_combine_region(none.as_ref());
        }
        Err(e) => log::warn!("{}: couldn't let clicks through: {e}", gtk.label()),
    })
}

/// Lets `window` take the keyboard while a field in it has focus, and gives
/// it back to the game once none does.
pub(in crate::pop_out) fn typing(window: &WebviewWindow, typing: bool) -> tauri::Result<()> {
    // Game mode's overlays never have the keyboard.
    if staged() {
        return Ok(());
    }
    let id = on_main(window, move |w| {
        w.gtk_window()?.set_accept_focus(typing);
        id(w)
    })?;
    let to = if typing { Some(id) } else { game() };
    match to {
        Some(to) => Ok(game_window::focus(to)?),
        None => Ok(()),
    }
}

/// The game's window now, if there is one.
fn game() -> Option<u32> {
    let target = Config::load().ok()?.target().ok()?;
    let pids = game_window::pids(&target).ok()?;
    Some(game_window::main_window(&pids).ok()??.id)
}

/// `window`'s X11 id, known to the display once this returns. On the main
/// thread.
fn id(window: &WebviewWindow) -> tauri::Result<u32> {
    let gtk = window.gtk_window()?;
    gtk.realize();
    let id = gtk
        .window()
        .and_then(|w| w.downcast::<gdkx11::X11Window>().ok())
        .and_then(|w| u32::try_from(w.xid()).ok())
        .ok_or_else(|| anyhow::anyhow!("{} isn't an X11 window", window.label()))?;
    gtk.display().sync();
    Ok(id)
}

pub(in crate::pop_out) fn menu_opens(_: &WebviewWindow, _: bool) -> tauri::Result<()> {
    Ok(())
}

/// Forgets what a closed pop out was over: opened again it's a new window.
pub(in crate::pop_out) fn forget(_: &AppHandle, label: &str) {
    stage::forget(label);
    if let Some(over) = OVER.lock().unwrap().as_mut() {
        over.remove(label);
    }
}

//! The pop outs (the items window, a section's window, the map, the dev
//! panel): opening them, and their modes. A pop out is a titled Window, or
//! Floating (borderless, over everything, on every desktop, with the
//! frontend's bar on top that it collapses to), or Docked: floating and
//! held against a side of the game's window ([`dock`]). On the Mac a
//! floating one is a non-activating panel ([`panel`]).

mod dock;
mod panel;

use serde::Deserialize;
use specta::Type;
use tauri::utils::config::WindowConfig;
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalSize, Size, State, WebviewWindow, WindowEvent,
};
use zootr_live::game_window::Frame;

pub(crate) use dock::{DockSide, Docks, GameFrame};

use crate::Res;

/// How tall a collapsed pop out is, in logical pixels: its bar alone.
pub(crate) const BAR: f64 = 28.0;
/// A section's own window is built from the tracker's entry, and named
/// after it with this in front.
pub(crate) const SECTION: &str = "section-";
/// The entry a section's window is built from.
const TRACKER: &str = "tracker";

/// How a pop out sits on the screen.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Type)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PopMode {
    Window,
    Floating,
    Docked,
}

/// A pop out's mode, the side it docks to, and whether it's collapsed to
/// its bar, with the size it goes back to when it opens.
#[derive(Debug, Deserialize, Type)]
pub(crate) struct PopShape {
    mode: PopMode,
    side: DockSide,
    collapsed: bool,
    /// The size it was last given, in physical pixels, or none for its
    /// `tauri.conf.json` size.
    size: Option<(u32, u32)>,
}

/// The `tauri.conf.json` entry for `label`, or the error naming it. A
/// section's window has the tracker's.
pub(crate) fn window_config<'a>(app: &'a AppHandle, label: &str) -> Res<&'a WindowConfig> {
    let entry = if label.starts_with(SECTION) {
        TRACKER
    } else {
        label
    };
    app.config()
        .app
        .windows
        .iter()
        .find(|w| w.label == entry)
        .ok_or_else(|| format!("no {entry} window in tauri.conf.json"))
}

/// Opens the pop out named `label`, or brings it forward. It's built from
/// its `tauri.conf.json` entry (a section's from the tracker's) and starts
/// hidden: the page puts it back where it last sat, in the mode it had,
/// then shows it, so it never lands somewhere and jumps.
pub(crate) fn open(app: &AppHandle, label: &str) -> Res<()> {
    if let Some(window) = app.get_webview_window(label) {
        return window.set_focus().map_err(|e| e.to_string());
    }
    let mut config = window_config(app, label)?.clone();
    config.label = label.to_string();
    config.visible = false;
    let window = tauri::WebviewWindowBuilder::from_config(app, &config)
        .and_then(|b| b.build())
        .map_err(|e| e.to_string())?;
    let (app, label) = (app.clone(), label.to_string());
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            panel::forget(&app, &label);
        }
    });
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_pop_out(app: AppHandle) -> Res<()> {
    open(&app, "dev")
}

/// Gives the calling pop out `shape`: its frame and level for the mode,
/// its size for collapsed or not, and its place among the docked. Returns
/// where the game's window is, as last seen, for a docked bar to say
/// whether it's waiting for the game.
#[tauri::command]
#[specta::specta]
pub(crate) fn pop_out_shape(
    app: AppHandle,
    window: WebviewWindow,
    docks: State<'_, Docks>,
    shape: PopShape,
) -> Res<Option<Frame>> {
    apply(&app, &window, &shape).map_err(|e| e.to_string())?;
    let label = window.label().to_string();
    Ok(match shape.mode {
        PopMode::Docked => docks.dock(&app, label, shape.side),
        _ => docks.undock(&label),
    })
}

/// Why docking can't work here, or none when it can.
#[tauri::command]
#[specta::specta]
pub(crate) fn dock_refused() -> Option<String> {
    zootr_live::game_window::REFUSED.map(str::to_string)
}

fn apply(app: &AppHandle, window: &WebviewWindow, shape: &PopShape) -> tauri::Result<()> {
    let floats = shape.mode != PopMode::Window;
    // A window first stops being a panel, then takes its level back; a
    // floating one becomes a panel last, so the panel's level stands.
    if !floats {
        panel::set(window, false)?;
    }
    window.set_decorations(!floats)?;
    window.set_always_on_top(floats)?;
    window.set_visible_on_all_workspaces(floats)?;
    if floats {
        panel::set(window, true)?;
    }
    let config = window_config(app, window.label()).ok();
    if floats && shape.collapsed {
        window.set_min_size(None::<Size>)?;
        let width = window
            .inner_size()?
            .to_logical::<f64>(window.scale_factor()?)
            .width;
        window.set_size(LogicalSize::new(width, BAR))
    } else {
        let least = config.and_then(|c| Some(LogicalSize::new(c.min_width?, c.min_height?)));
        window.set_min_size(least)?;
        match (shape.size, config) {
            (Some((width, height)), _) => window.set_size(PhysicalSize::new(width, height)),
            (None, Some(c)) if was_collapsed(window)? => {
                window.set_size(LogicalSize::new(c.width, c.height))
            }
            _ => Ok(()),
        }
    }
}

/// Whether the window is no taller than its bar, so opening it needs a
/// size even with none kept.
fn was_collapsed(window: &WebviewWindow) -> tauri::Result<bool> {
    let height = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?)
        .height;
    Ok(height <= BAR + 1.0)
}

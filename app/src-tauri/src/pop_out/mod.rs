//! The pop outs (the items window, a section's window, the map, the dev
//! panel): opening them, and their modes. A pop out is a titled Window, or
//! Floating (borderless, over everything, on every desktop, with the
//! frontend's bar on top that it collapses to), Docked: floating and held
//! against a side of the game's window ([`dock`]), or an Overlay: floating
//! and on the game's picture ([`overlay`]). The game's window places both
//! ([`watch`]). A floating one takes no focus from the game ([`panel`]),
//! and the Overlays menu reaches every overlay ([`menu`]). The
//! minimap overlay shows a check's card in a drawer beside it
//! ([`drawer`]). The ones open at quit open again at launch ([`kept`]).

mod dock;
pub(crate) mod drawer;
mod kept;
pub(crate) mod menu;
mod overlay;
mod pad;
mod panel;
mod pixels;
mod watch;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::utils::config::WindowConfig;
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalSize, Size, State, WebviewWindow, WindowEvent,
};
use zootr_live::game_window::{self, Frame};
use zootr_services::config::Config;

pub(crate) use dock::DockSide;
pub(crate) use drawer::{Drawer, DrawerCard};
pub(crate) use kept::{Kept, reopen as reopen_kept};
pub(crate) use menu::{install as install_menu, picked as menu_picked};
pub(crate) use overlay::{OnGame, OverlayShape};
pub(crate) use pad::PadPressed;
pub(crate) use watch::{Arranging, GameFrame, Hovered, Placed, hides_minimap};

use crate::Res;

/// How tall a collapsed pop out is, in logical pixels: its bar alone.
pub(crate) const BAR: f64 = 28.0;
/// A section's own window is built from the tracker's entry, and named
/// after it with this in front.
pub(crate) const SECTION: &str = "section-";
// The windows' labels, as `tauri.conf.json` has them.
/// The main window.
pub(crate) const MAIN: &str = "main";
/// The items window, whose entry a section's window is built from too.
pub(crate) const TRACKER: &str = "tracker";
/// The map pop out.
pub(crate) const MAP: &str = "map";
/// The pop out that stands in for the game's minimap.
pub(crate) const MINIMAP: &str = "minimap";
/// The dev panel's: the overlay the controller can drive.
pub(crate) const DEV: &str = "dev";

/// How a pop out sits on the screen.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Type)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PopMode {
    Window,
    Floating,
    Docked,
    Overlay,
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
    /// Where it sits on the game and when it shows, as an overlay.
    overlay: OverlayShape,
}

/// What shaping a pop out came to: where the game's window is, as last
/// seen, or that the pop out must be opened again for its mode.
#[derive(Debug, Serialize, Type)]
pub(crate) struct Shaped {
    /// The mode needs the other kind of window (on the Mac, a panel for a
    /// floating one): save the view and call `pop_out_reopen`.
    reopen: bool,
    game: Option<Frame>,
    /// Where an overlay with no spot of its own was put on the game: the
    /// page keeps it.
    on: Option<OnGame>,
    /// The page shows without its window, which must stay hidden: an
    /// overlay in game mode, where a second window would replace the game.
    staged: bool,
}

/// Why some modes can't be picked here, each none when they can.
#[derive(Debug, Serialize, Type)]
pub(crate) struct Refused {
    /// The game's window can't be found: no Overlay, no Docked.
    game: Option<String>,
    /// Only one window shows: no Floating, no Docked, no arranging.
    beside: Option<String>,
}

/// The mode `label` was last in, as `ui.json` has it: what it's built for.
fn saved_mode(label: &str) -> PopMode {
    crate::ui::saved(label)
        .and_then(|part| serde_json::from_value(part.pointer("/state/pop/mode")?.clone()).ok())
        .unwrap_or(match label {
            MINIMAP => PopMode::Overlay,
            _ => PopMode::Window,
        })
}

/// The `tauri.conf.json` entry for `label`, or the error naming it. A
/// section's window has the tracker's.
fn window_config<'a>(app: &'a AppHandle, label: &str) -> Res<&'a WindowConfig> {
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

/// Closes every pop out once the main window is gone, so the app quits
/// with it: an overlay hidden while there's no game is still a window,
/// and kept the app running with nothing to show and no main window for
/// the Dock icon to bring back. Each closes as a window (its
/// CloseRequested), and stays listed to open again at launch ([`kept`]).
pub(crate) fn close_with_main(app: &AppHandle) {
    let Some(main) = app.get_webview_window(MAIN) else {
        return;
    };
    let app = app.clone();
    main.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            app.state::<Kept>().quit();
            for (label, window) in app.webview_windows() {
                if label != MAIN
                    && let Err(e) = window.close()
                {
                    log::warn!("{label} didn't close with the app: {e}");
                }
            }
        }
    });
}

/// Opens the pop out named `label`, or brings it forward. It's built from
/// its `tauri.conf.json` entry (a section's from the tracker's) for the
/// mode it was last in, and starts hidden: the page puts it back where it
/// last sat, then shows it, so it never lands somewhere and jumps.
pub(crate) fn open(app: &AppHandle, label: &str) -> Res<()> {
    if let Some(window) = app.get_webview_window(label) {
        // Focusing it would show the window its page has left.
        if panel::staged() && app.state::<Placed>().overlays().iter().any(|l| l == label) {
            return Ok(());
        }
        return window.set_focus().map_err(|e| e.to_string());
    }
    let window = build(app, label, saved_mode(label) != PopMode::Window)?;
    app.state::<Kept>().opened(app, label);
    menu::refresh(app, None);
    let (app, label) = (app.clone(), label.to_string());
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            menu::refresh(&app, Some(&label));
            if label == MINIMAP {
                drawer::close(&app);
            }
        }
    });
    Ok(())
}

/// Builds `label` hidden from its `tauri.conf.json` entry: as a window, or
/// `floats` (borderless, over everything, on every desktop, a panel on the
/// Mac). However it closes, a panel closes as a window.
fn build(app: &AppHandle, label: &str, floats: bool) -> Res<WebviewWindow> {
    let mut config = window_config(app, label)?.clone();
    config.label = label.to_string();
    config.visible = false;
    config.decorations &= !floats;
    config.always_on_top = floats;
    config.visible_on_all_workspaces = floats;
    // A floating one never takes the game's key window, so the click that
    // reaches it must act, not only focus it.
    config.accept_first_mouse |= floats;
    // Nor is it built focused: a focused web view activates the app as
    // it's made, which brings the main window up over the game. The
    // drawer, built on the first check picked, did that.
    config.focus &= !floats;
    // Off the Mac, where no panel keeps focus with the game, it takes none.
    config.focusable &= !floats || cfg!(target_os = "macos");
    // Part of the game rather than an app of its own, so a desktop doesn't
    // announce it as it shows either.
    config.skip_taskbar |= floats;
    // On Windows a shadow brings a border with it, inside the window's size.
    config.shadow &= !floats || !cfg!(windows);
    // An overlay's page may be see-through, and a panel never changes
    // shape after it's built, so every floating one can be.
    config.transparent |= floats;
    let window = tauri::WebviewWindowBuilder::from_config(app, &config)
        .and_then(|b| b.build())
        .map_err(|e| e.to_string())?;
    if floats && let Err(e) = panel::set(&window, true) {
        log::warn!("{label} floats as a plain window: {e}");
    }
    let (app, label) = (app.clone(), label.to_string());
    window.on_window_event(move |event| match event {
        // A panel closes as a window, the plugin's way: WebKit lets go of
        // it through the window's own class. Closed as a panel, WebKit
        // throws and takes the app down.
        WindowEvent::CloseRequested { .. } => {
            if let Some(window) = app.get_webview_window(&label)
                && let Err(e) = panel::set(&window, false)
            {
                log::warn!("{label} closes as a panel: {e}");
            }
            app.state::<Kept>().closed(&app, &label);
        }
        WindowEvent::Destroyed => panel::forget(&app, &label),
        _ => {}
    });
    Ok(window)
}

/// Closes the calling pop out and opens it again, built for the mode the
/// page just saved: one it can't take where it stands.
#[tauri::command]
#[specta::specta]
pub(crate) fn pop_out_reopen(app: AppHandle, window: WebviewWindow) -> Res<()> {
    panel::set(&window, false).map_err(|e| e.to_string())?;
    let label = window.label().to_string();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            let (app, label) = (app.clone(), label.clone());
            std::thread::spawn(move || {
                // Its label is free once the old window is gone.
                for _ in 0..50 {
                    if app.get_webview_window(&label).is_none() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                if let Err(e) = open(&app, &label) {
                    log::warn!("Couldn't open {label} again: {e}");
                }
            });
        }
    });
    window.destroy().map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_pop_out(app: AppHandle) -> Res<()> {
    open(&app, DEV)
}

/// Gives the calling pop out `shape`: its frame and level for the mode,
/// its size for collapsed or not, and its place among the docked. Says
/// where the game's window is, as last seen, for a docked bar to say
/// whether it's waiting for the game, or that the pop out must be opened
/// again for the mode.
#[tauri::command]
#[specta::specta]
pub(crate) fn pop_out_shape(
    app: AppHandle,
    window: WebviewWindow,
    placed: State<'_, Placed>,
    shape: PopShape,
) -> Res<Shaped> {
    let floats = shape.mode != PopMode::Window;
    if panel::reopens(&window, floats).map_err(|e| e.to_string())? {
        return Ok(Shaped {
            reopen: true,
            game: None,
            on: None,
            staged: false,
        });
    }
    apply(&app, &window, &shape).map_err(|e| e.to_string())?;
    // The system traces a window's shadow round what its page draws, so
    // an overlay's see-through page would wear an outline that follows the
    // map about.
    if let Err(e) = window.set_shadow(shape.mode != PopMode::Overlay) {
        log::warn!("{}: couldn't set its shadow: {e}", window.label());
    }
    let label = window.label().to_string();
    if shape.mode == PopMode::Overlay {
        let (game, on) = placed.overlay(&app, &window, shape.overlay);
        return Ok(Shaped {
            reopen: false,
            game,
            on,
            staged: panel::staged(),
        });
    }
    let (game, was_overlay) = placed.unplace(&label);
    if was_overlay {
        panel::over(&window, None).map_err(|e| e.to_string())?;
        // The watch may have hidden it, and it may let clicks through.
        panel::passes(&window, false).map_err(|e| e.to_string())?;
        window.show().map_err(|e| e.to_string())?;
    }
    let game = match shape.mode {
        PopMode::Docked => placed.dock(&app, label, shape.side),
        _ => game,
    };
    Ok(Shaped {
        reopen: false,
        game,
        on: None,
        staged: false,
    })
}

/// Starts or ends arranging the overlays: while it lasts each shows its
/// bar, takes clicks and stays where it's dragged.
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_arrange(app: AppHandle, placed: State<'_, Placed>, on: bool) {
    placed.arrange(&app, on);
}

/// Where the calling overlay is now, as a part of the game's window: the
/// spot it keeps once it's been dragged or resized while arranging, or
/// once the game is first seen if it had none.
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_spot(window: WebviewWindow, placed: State<'_, Placed>) -> Option<OnGame> {
    placed.spot(&window)
}

/// Whether the overlays are being arranged.
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_arranging(placed: State<'_, Placed>) -> bool {
    placed.arranging()
}

/// Puts the toggled overlays down, as a left stick click would: B on the
/// dev panel by controller, with nothing open in it.
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_put_down(placed: State<'_, Placed>) {
    placed.close_toggled();
}

/// Says a menu is about to open from the calling pop out, or has closed,
/// so it opens over the fullscreen game ([`panel::menu_opens`]).
#[tauri::command]
#[specta::specta]
pub(crate) fn pop_out_menu(window: WebviewWindow, open: bool) -> Res<()> {
    panel::menu_opens(&window, open).map_err(|e| e.to_string())
}

/// Says whether a field in the calling pop out has focus. A floating one
/// takes the key window only then, and gives it back to the game after:
/// the game reads the controller only while its window is key.
#[tauri::command]
#[specta::specta]
pub(crate) fn pop_out_typing(window: WebviewWindow, typing: bool) -> Res<()> {
    panel::typing(&window, typing).map_err(|e| e.to_string())
}

/// Which modes a pop out can't take here, and why.
#[tauri::command]
#[specta::specta]
pub(crate) fn modes_refused() -> Refused {
    let target = Config::load().and_then(|c| c.target()).ok();
    Refused {
        game: panel::refused().or_else(|| game_window::refused(target.as_ref())),
        beside: panel::staged().then(|| "Game mode shows one window at a time".into()),
    }
}

fn apply(app: &AppHandle, window: &WebviewWindow, shape: &PopShape) -> tauri::Result<()> {
    let floats = shape.mode != PopMode::Window;
    // A panel was built floating and stays so: its level and desktops are
    // its own, and a new title bar would crash it.
    if !panel::is(window) {
        window.set_decorations(!floats)?;
        window.set_always_on_top(floats)?;
        window.set_visible_on_all_workspaces(floats)?;
    }
    // The game sizes an overlay, as a part of its own window.
    if shape.mode == PopMode::Overlay {
        return window.set_min_size(None::<Size>);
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

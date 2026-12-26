//! The Overlays menu: the way to every overlay while none shows (they hide
//! with no game on screen). Arrange overlays, a check per pop out that can
//! be one (opening or closing it), and Close all. It's in the Mac's menu
//! bar, and elsewhere the main window's top bar opens it.

use tauri::menu::{CheckMenuItem, Menu, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Manager, State, WebviewWindow, Wry};

use super::{MINIMAP, Placed, panel};
use crate::Res;

const ARRANGE: &str = "overlays-arrange";
const CLOSE_ALL: &str = "overlays-close-all";
/// A pop out's check is this and its label.
const POP: &str = "overlays-pop-";
/// The pop outs the menu opens and closes, and what it calls them.
const POPS: [(&str, &str); 4] = [
    (super::DEV, "Dev panel"),
    (super::MAP, "Map"),
    (MINIMAP, "Minimap"),
    (super::TRACKER, "Items"),
];

/// The menu, and its checks, kept to say what's open and whether arranging
/// is on.
pub(crate) struct Overlays {
    menu: Submenu<Wry>,
    arrange: CheckMenuItem<Wry>,
    pops: Vec<(&'static str, CheckMenuItem<Wry>)>,
}

/// Makes the menu, and on the Mac sets the app's menu bar: the system's
/// own, with Overlays before Window. Elsewhere a menu bar would sit on
/// every window, pop outs included.
pub(crate) fn install(app: &AppHandle) -> tauri::Result<()> {
    let check = |id: &str, text: &str, enabled| {
        CheckMenuItem::with_id(app, id, text, enabled, false, None::<&str>)
    };
    // Game mode's overlays take no clicks: they're arranged in desktop mode.
    let arrange = check(ARRANGE, "Arrange overlays", !panel::staged())?;
    let pops = POPS
        .iter()
        .map(|&(label, text)| Ok((label, check(&format!("{POP}{label}"), text, true)?)))
        .collect::<tauri::Result<Vec<_>>>()?;
    let mut overlays = SubmenuBuilder::new(app, "Overlays")
        .item(&arrange)
        .separator();
    for (_, item) in &pops {
        overlays = overlays.item(item);
    }
    let overlays = overlays
        .separator()
        .text(CLOSE_ALL, "Close all overlays")
        .build()?;
    if cfg!(target_os = "macos") {
        let menu = Menu::default(app)?;
        // The system's menus end with Window and Help.
        let at = menu.items()?.len().saturating_sub(2);
        menu.insert(&overlays, at)?;
        app.set_menu(menu)?;
    }
    app.manage(Overlays {
        menu: overlays,
        arrange,
        pops,
    });
    refresh(app, None);
    Ok(())
}

/// Opens the menu at the cursor, where no menu bar has it.
#[tauri::command]
#[specta::specta]
pub(crate) fn overlays_menu(window: WebviewWindow, overlays: State<'_, Overlays>) -> Res<()> {
    window.popup_menu(&overlays.menu).map_err(|e| e.to_string())
}

/// Acts on a pick from the menu bar, if it's one of the Overlays menu's.
pub(crate) fn picked(app: &AppHandle, id: &str) {
    let placed = app.state::<Placed>();
    match id {
        ARRANGE => placed.arrange(app, !placed.arranging()),
        CLOSE_ALL => {
            placed.arrange(app, false);
            for label in placed.overlays() {
                if let Some(window) = app.get_webview_window(&label)
                    && let Err(e) = window.close()
                {
                    log::warn!("Couldn't close {label}: {e}");
                }
            }
        }
        _ => {
            let Some(label) = id.strip_prefix(POP) else {
                return;
            };
            match app.get_webview_window(label) {
                Some(window) => {
                    if let Err(e) = window.close() {
                        log::warn!("Couldn't close {label}: {e}");
                    }
                }
                // Built off the menu's thread, which a new window's page
                // waits on.
                None => {
                    let (app, label) = (app.clone(), label.to_string());
                    std::thread::spawn(move || {
                        if let Err(e) = super::open(&app, &label) {
                            log::warn!("Couldn't open {label}: {e}");
                        }
                    });
                }
            }
        }
    }
    refresh(app, None);
}

/// Checks Arrange while arranging, and each pop out that's open, `gone`
/// aside (a window closing is still listed while it goes). Does nothing
/// where the menu isn't set.
pub(crate) fn refresh(app: &AppHandle, gone: Option<&str>) {
    let Some(checks) = app.try_state::<Overlays>() else {
        return;
    };
    let arranging = app.state::<Placed>().arranging();
    let open = |label: &str| Some(label) != gone && app.get_webview_window(label).is_some();
    let set = (std::iter::once((arranging, &checks.arrange)))
        .chain(checks.pops.iter().map(|(label, item)| (open(label), item)));
    for (on, item) in set {
        if let Err(e) = item.set_checked(on) {
            log::warn!("Couldn't check the Overlays menu: {e}");
        }
    }
}

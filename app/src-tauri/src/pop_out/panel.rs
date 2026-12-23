//! On the Mac a floating or docked pop out is a non-activating panel. A
//! click on it leaves the game the active app, so the game keeps reading
//! the controller, and it shows over the game in fullscreen. A plain
//! window did neither (PR #981). Elsewhere the window stays as it is.
//!
//! A window becomes a panel by a change of class, and WebKit watches the
//! window through the class it had. Any change to the panel's frame view
//! after that (its title bar, a close) throws in WebKit and takes the app
//! down. So a panel is built borderless and floating and never changes
//! shape: Window and Floating are different windows, and switching
//! between them opens the pop out again.

#[cfg(target_os = "macos")]
pub(super) use mac::{forget, is, menu_opens, reopens, set, typing};

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::atomic::{AtomicBool, Ordering};

    use objc2_app_kit::{
        NSApplication, NSApplicationActivationOptions, NSApplicationActivationPolicy,
        NSWindowAnimationBehavior, NSWorkspace,
    };
    use tauri::{AppHandle, Manager, WebviewWindow};
    use tauri_nspanel::{
        CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt, tauri_panel,
    };

    /// Whether a pop out has a field focused: only then may a panel take
    /// key. One flag for every panel, since only one field has focus.
    static TYPING: AtomicBool = AtomicBool::new(false);

    tauri_panel! {
        panel!(PopPanel {
            config: {
                // The game reads the controller only while its own window
                // is key, and the web view would take key on every click:
                // a panel takes it only while there's typing to do.
                can_become_key_window: TYPING.load(Ordering::Relaxed),
                can_become_main_window: false,
                is_floating_panel: true,
                hides_on_deactivate: false
            }
        })
    }

    /// Makes `window` a panel when it floats, and a window again when it
    /// doesn't.
    pub(in crate::pop_out) fn set(window: &WebviewWindow, floats: bool) -> tauri::Result<()> {
        on_main(window, move |w| set_here(w, floats))
    }

    /// Lets `window` take key while a field in it has focus, and gives
    /// key back to the game once none does. The panel is ordered out and
    /// straight back without key, which leaves key to the active app's
    /// window, and that app is asked to take it too, in case the system
    /// wants asking. That shows as one flicker, so it happens once a
    /// field loses focus, never on a click.
    pub(in crate::pop_out) fn typing(window: &WebviewWindow, typing: bool) -> tauri::Result<()> {
        // Under hands no window may take the keyboard.
        #[cfg(debug_assertions)]
        if crate::hands::on() {
            return Ok(());
        }
        TYPING.store(typing, Ordering::Relaxed);
        on_main(window, move |w| {
            let Ok(panel) = w.app_handle().get_webview_panel(w.label()) else {
                return Ok(());
            };
            let key = panel.as_panel().isKeyWindow();
            if typing && !key {
                panel.make_key_window();
            } else if !typing && key {
                if let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() {
                    front.activateWithOptions(NSApplicationActivationOptions::empty());
                }
                let w = w.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    let _ = on_main(&w, |w| {
                        hand_back(w);
                        Ok(())
                    });
                });
            }
            Ok(())
        })
    }

    /// The game asked to take key back may not have: then the panel goes
    /// out and straight back in, which can't be animated away entirely
    /// but is one frame with no animation.
    fn hand_back(window: &WebviewWindow) {
        let Ok(panel) = window.app_handle().get_webview_panel(window.label()) else {
            return;
        };
        if TYPING.load(Ordering::Relaxed) || !panel.as_panel().isKeyWindow() {
            log::debug!("{}: the game took key back when asked", window.label());
            return;
        }
        log::debug!("{}: key handed back by ordering out and in", window.label());
        panel.hide();
        panel.order_front_regardless();
    }

    /// Runs `f` on the main thread and waits for it (inline when already
    /// there). The plugin calls AppKit on whatever thread calls it, and
    /// AppKit off the main thread takes the app down.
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
            .map_err(|_| anyhow::anyhow!("the main thread dropped the panel change"))?
    }

    fn set_here(window: &WebviewWindow, floats: bool) -> tauri::Result<()> {
        let nonactivating = || StyleMask::empty().nonactivating_panel().into();
        match (
            floats,
            window.app_handle().get_webview_panel(window.label()).ok(),
        ) {
            (true, None) => {
                let panel = window.to_panel::<PopPanel>()?;
                panel.set_level(PanelLevel::Floating.value());
                // A panel fades in and out by default, which turns handing
                // key back into a visible blink.
                panel
                    .as_panel()
                    .setAnimationBehavior(NSWindowAnimationBehavior::None);
                panel
                    .add_style_mask(nonactivating())
                    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
                panel.set_collection_behavior(
                    CollectionBehavior::new()
                        .full_screen_auxiliary()
                        .can_join_all_spaces()
                        .into(),
                );
            }
            (false, Some(panel)) => {
                let mask = panel.as_panel().styleMask();
                panel
                    .set_style_mask(mask & !nonactivating())
                    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
                panel.set_collection_behavior(CollectionBehavior::new().into());
                panel.to_window();
            }
            _ => {}
        }
        Ok(())
    }

    /// Whether a menu made the app an accessory, to be undone once it
    /// closes.
    static ACCESSORY: AtomicBool = AtomicBool::new(false);

    /// A menu opens on the app's own desktop. Over the fullscreen game
    /// that's out of sight, and the menu held the input until it was
    /// dismissed. An accessory app's menu opens on the desktop showing, so
    /// while a menu is `open` and the app's main window isn't on the
    /// desktop showing, the app is one. That hides its Dock icon, which the
    /// fullscreen game hides anyway.
    pub(in crate::pop_out) fn menu_opens(window: &WebviewWindow, open: bool) -> tauri::Result<()> {
        let home = window.app_handle().get_webview_window(crate::pop_out::MAIN);
        on_main(window, move |_| {
            let Some(mtm) = MainThreadMarker::new() else {
                return Ok(());
            };
            let policy = if open {
                // SAFETY: a window's `ns_window` is its NSWindow.
                let showing = home
                    .and_then(|w| w.ns_window().ok())
                    .is_some_and(|w| unsafe { &*w.cast::<NSWindow>() }.isOnActiveSpace());
                if showing || ACCESSORY.swap(true, Ordering::Relaxed) {
                    return Ok(());
                }
                NSApplicationActivationPolicy::Accessory
            } else if ACCESSORY.swap(false, Ordering::Relaxed) {
                NSApplicationActivationPolicy::Regular
            } else {
                return Ok(());
            };
            if !NSApplication::sharedApplication(mtm).setActivationPolicy(policy) {
                log::warn!("The app couldn't become {policy:?} for a menu");
            }
            Ok(())
        })
    }

    /// Whether `window` is a panel now.
    pub(in crate::pop_out) fn is(window: &WebviewWindow) -> bool {
        window
            .app_handle()
            .get_webview_panel(window.label())
            .is_ok()
    }

    /// Whether `window` must be opened again to float, or to stop: it was
    /// built with a title bar for a window, without one to float.
    pub(in crate::pop_out) fn reopens(window: &WebviewWindow, floats: bool) -> tauri::Result<bool> {
        Ok(window.is_decorated()? == floats)
    }

    /// Forgets the panel a closed pop out was, so opening it again makes a
    /// new one: the plugin keeps it otherwise.
    pub(in crate::pop_out) fn forget(app: &AppHandle, label: &str) {
        app.remove_webview_panel(label);
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn is(_: &tauri::WebviewWindow) -> bool {
    false
}

/// Elsewhere a window changes mode where it stands.
#[cfg(not(target_os = "macos"))]
pub(super) fn reopens(_: &tauri::WebviewWindow, _: bool) -> tauri::Result<bool> {
    Ok(false)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn typing(_: &tauri::WebviewWindow, _: bool) -> tauri::Result<()> {
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub(super) fn set(_: &tauri::WebviewWindow, _: bool) -> tauri::Result<()> {
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub(super) fn menu_opens(_: &tauri::WebviewWindow, _: bool) -> tauri::Result<()> {
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub(super) fn forget(_: &tauri::AppHandle, _: &str) {}

//! On the Mac a floating or docked pop out is a non-activating panel. A
//! click on it leaves the game the active app, so the game keeps reading
//! the controller, and it shows over the game in fullscreen. A plain
//! window did neither (PR #981). Elsewhere the window stays as it is.

#[cfg(target_os = "macos")]
pub(super) use mac::{forget, set};

#[cfg(target_os = "macos")]
mod mac {
    use tauri::{AppHandle, Manager, WebviewWindow};
    use tauri_nspanel::{
        CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt, tauri_panel,
    };

    tauri_panel! {
        panel!(PopPanel {
            config: {
                can_become_key_window: true,
                can_become_main_window: false,
                is_floating_panel: true,
                hides_on_deactivate: false
            }
        })
    }

    /// Makes `window` a panel when it floats, and a window again when it
    /// doesn't.
    pub(in crate::pop_out) fn set(window: &WebviewWindow, floats: bool) -> tauri::Result<()> {
        let nonactivating = || StyleMask::empty().nonactivating_panel().into();
        match (
            floats,
            window.app_handle().get_webview_panel(window.label()).ok(),
        ) {
            (true, None) => {
                let panel = window.to_panel::<PopPanel>()?;
                panel.set_level(PanelLevel::Floating.value());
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

    /// Forgets the panel a closed pop out was, so opening it again makes a
    /// new one: the plugin keeps it otherwise.
    pub(in crate::pop_out) fn forget(app: &AppHandle, label: &str) {
        app.remove_webview_panel(label);
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn set(_: &tauri::WebviewWindow, _: bool) -> tauri::Result<()> {
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub(super) fn forget(_: &tauri::AppHandle, _: &str) {}

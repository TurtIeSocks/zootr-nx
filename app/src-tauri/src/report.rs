//! Report a bug: the zip the dialog saves.

use std::path::PathBuf;

use tauri::AppHandle;
use zootr::history::History;
use zootr::platform;
use zootr::report_bundle::{self, Input};

use crate::{Res, app_log, blocking};

/// The report's file name: the installed seed's name, or the app's.
#[tauri::command]
#[specta::specta]
pub(crate) fn report_name() -> String {
    let seed = History::load()
        .ok()
        .and_then(|h| Some(h.installed_entry().ok()?.label.name.clone()));
    report_bundle::file_name(seed.as_deref())
}

/// Saves the report zip at `path`, then shows it in the file browser.
#[tauri::command]
#[specta::specta]
pub(crate) async fn report_save(
    app: AppHandle,
    path: PathBuf,
    page: String,
    note: String,
) -> Res<()> {
    let version = app.package_info().version.to_string();
    blocking(move || {
        let input = Input::current(
            version,
            env!("ZNX_COMMIT").into(),
            page,
            note,
            app_log::current_file(),
        )?;
        report_bundle::write(&input, &path)?;
        // The zip is saved: failing to show it isn't a failure to save.
        if platform::reveal(&path).is_err() {
            log::warn!("couldn't show {}", path.display());
        }
        Ok(())
    })
    .await
}

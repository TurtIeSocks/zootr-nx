//! Report a bug: the zip the dialog saves, about the app or about a run.

use std::path::PathBuf;

use tauri::AppHandle;
use zootr_game::platform;
use zootr_services::history::History;
use zootr_services::playthroughs::Runs;
use zootr_services::report_bundle::{self, Input};

use crate::{Res, app_log, blocking};

/// The report's file name: run `run`'s name, else the installed seed's,
/// else the app's.
#[tauri::command]
#[specta::specta]
pub(crate) fn report_name(run: Option<String>) -> String {
    let name = match run {
        Some(id) => Runs::load()
            .ok()
            .and_then(|runs| Some(runs.get(&id).ok()?.name.clone())),
        None => History::load()
            .ok()
            .and_then(|h| Some(h.installed_entry().ok()?.label.name.clone())),
    };
    report_bundle::file_name(name.as_deref())
}

/// Saves the report zip at `path`, about run `run` when given, then shows
/// it in the file browser.
#[tauri::command]
#[specta::specta]
pub(crate) async fn report_save(
    app: AppHandle,
    path: PathBuf,
    page: String,
    note: String,
    run: Option<String>,
) -> Res<()> {
    let version = app.package_info().version.to_string();
    blocking(move || {
        let commit = env!("ZNX_COMMIT").into();
        let app_log = app_log::current_file();
        let input = match run {
            Some(id) => Input::for_run(version, commit, page, note, app_log, &id)?,
            None => Input::current(version, commit, page, note, app_log)?,
        };
        report_bundle::write(&input, &path)?;
        // The zip is saved: failing to show it isn't a failure to save.
        if platform::reveal(&path).is_err() {
            log::warn!("couldn't show {}", path.display());
        }
        Ok(())
    })
    .await
}

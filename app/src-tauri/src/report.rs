//! Report a bug: the zip the dialog saves, about the app or about a run.

use std::path::PathBuf;

use tauri::AppHandle;
use zootr_services::history::History;
use zootr_services::playthroughs::Runs;
use zootr_services::report_bundle::{self, Input};

use crate::{Res, app_log, blocking};

/// The report's file name: run `run`'s name, else the installed seed's,
/// else the app's.
#[tauri::command]
#[specta::specta]
pub(crate) async fn report_name(run: Option<String>) -> String {
    let name = match run {
        Some(id) => run_name(&id),
        None => History::load()
            .ok()
            .and_then(|h| Some(h.installed_entry().ok()?.label.name.clone())),
    };
    report_bundle::file_name(name.as_deref())
}

/// Run `id`'s name.
pub(crate) fn run_name(id: &str) -> Option<String> {
    Some(Runs::load().ok()?.get(id).ok()?.name.clone())
}

/// What a report made now holds, about run `run` when given.
pub(crate) fn input(
    app: &AppHandle,
    page: String,
    note: String,
    run: Option<&str>,
) -> anyhow::Result<Input> {
    let version = app.package_info().version.to_string();
    let commit = env!("ZNX_COMMIT").into();
    let app_log = app_log::current_file();
    match run {
        Some(id) => Input::for_run(version, commit, page, note, app_log, id),
        None => Input::current(version, commit, page, note, app_log),
    }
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
    blocking(move || {
        let input = input(&app, page, note, run.as_deref())?;
        report_bundle::write(&input, &path)?;
        // The zip is saved: failing to show it isn't a failure to save.
        if let Err(e) = crate::show(&path) {
            log::warn!("{e}");
        }
        Ok(())
    })
    .await
}

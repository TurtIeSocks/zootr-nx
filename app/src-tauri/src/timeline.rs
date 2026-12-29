//! The run timeline: any history entry's checks and area loads, in order.

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_live::timeline::{self, Timeline};
use zootr_services::config::Config;
use zootr_services::history::History;

use crate::checks::Checks;
use crate::{Res, blocking};

/// Link arrived in a map the playing seed's timeline hadn't just had.
#[derive(Clone, Serialize, Type)]
pub(crate) struct VisitEvent(pub(crate) String);

impl tauri_specta::Event for VisitEvent {
    const NAME: &'static str = "visit-event";
}

/// Seed `id`'s timeline. A seed a tracker holds counts every check it
/// has, those done before the app watched too, beside every kept tick.
#[tauri::command]
#[specta::specta]
pub(crate) async fn timeline(app: AppHandle, id: u32) -> Res<Timeline> {
    blocking(move || of(&app, &History::load()?, id)).await
}

/// Seed `id` of `history`'s timeline, as [`timeline`] gives it.
pub(crate) fn of(app: &AppHandle, history: &History, id: u32) -> anyhow::Result<Timeline> {
    let entry = history.get(id)?;
    let checked = (app.state::<Checks>().checked(id)).unwrap_or_default();
    let romfs = Config::load()?.romfs()?;
    timeline::timeline(entry, &history.report(id)?, &checked, &romfs)
}

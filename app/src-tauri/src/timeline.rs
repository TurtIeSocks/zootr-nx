//! The run timeline: any history entry's checks and area loads, in order.

use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::history::History;
use zootr::timeline::{self, Timeline};

use crate::checks::Checks;
use crate::{Res, blocking, romfs};

/// Seed `id`'s timeline. The installed seed's counts every check its
/// tracker has, those done before the app watched too.
#[tauri::command]
#[specta::specta]
pub(crate) async fn timeline(app: AppHandle, id: u32) -> Res<Timeline> {
    blocking(move || {
        let history = History::load()?;
        let entry = history.get(id)?;
        let checked = (app.state::<Checks>().checked(&app, id))
            .unwrap_or_else(|| timeline::checked_by(entry));
        let romfs = romfs(&Config::load()?)?;
        timeline::timeline(entry, &history.report(id)?, &checked, &romfs)
    })
    .await
}

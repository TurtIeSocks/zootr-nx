//! The map's Not mapped layer (unmapped signs spec): a warning sign on each
//! puzzle no rule names and each zone no link leads into.

use tauri::{AppHandle, Manager};
use zootr_derive::map::unmapped::{Warning, unmapped};
use zootr_game::known::MapName;
use zootr_logic::rules::rooms::set_mapped;
use zootr_services::config::Config;

use super::DevLogics;
use super::undo::saved;
use crate::map::Maps;
use crate::{Res, blocking};

/// Map `map`'s warning signs, by the logic dev mode reads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_map_signs(app: AppHandle, map: String) -> Res<Vec<Warning>> {
    blocking(move || {
        let map = MapName::of(&map);
        let (logic, _) = app.state::<DevLogics>().logic()?;
        let floors = app.state::<Maps>().heights(&app, &map)?;
        unmapped(
            &Config::load()?.romfs()?,
            &map,
            &logic.book,
            floors.as_ref(),
        )
    })
    .await
}

/// Notes in the room at `leaf` that the logic covers the puzzle of `graph`,
/// and `why`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_mapped(
    app: AppHandle,
    leaf: String,
    graph: u32,
    why: String,
) -> Res<()> {
    blocking(move || {
        saved(&app, "mapped puzzle", |dir| {
            set_mapped(dir, &leaf, graph, &why)
        })
        .map(drop)
    })
    .await
}

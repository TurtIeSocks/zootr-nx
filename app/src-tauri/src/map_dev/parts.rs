//! Dev mode's warps to a map's parts ([`parts`]).

use anyhow::Context;
use tauri::Manager;
use zootr::config::Config;
use zootr_live::dev::parts::{MapPart, parts};
use zootr_live::dev::stand::Spot;

use super::DevLogics;
use crate::map::Maps;
use crate::{Res, blocking, romfs};

/// Every part of the map a warp lands in, for the logic dev mode reads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_map_parts(app: tauri::AppHandle) -> Res<Vec<MapPart>> {
    blocking(move || {
        let config = Config::load()?;
        let romfs = romfs(&config)?;
        let (areas, regions) = app.state::<Maps>().areas(&app)?;
        let (logic, _) = app.state::<DevLogics>().logic()?;
        let places = app.state::<crate::dev_panel::Places>().get(&config)?;
        parts(&romfs, &areas, &regions, &logic.book.rooms, &places)
    })
    .await
}

/// Teleport Link to `place`, then beside the placement `beside` on its
/// `spot` when one is given: a warp to a map's part. Says what the game did.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_warp_part(
    place: String,
    beside: Option<String>,
    spot: Spot,
) -> Res<String> {
    blocking(move || {
        let config = Config::load()?;
        let romfs = romfs(&config)?;
        let game_dir = config.game.as_ref().context("Set the game dump first")?;
        let game = crate::dev_panel::dev_game()?;
        let went = game.teleport(&romfs, game_dir, &place, beside.as_deref(), spot, None)?;
        Ok(went.to_string())
    })
    .await
}

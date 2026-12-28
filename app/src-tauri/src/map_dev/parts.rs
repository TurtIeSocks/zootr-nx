//! Dev mode's warps to a map's parts ([`parts`]).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::Manager;
use zootr_live::dev::parts::{MapPart, parts};
use zootr_live::dev::stand::Spot;
use zootr_services::config::Config;

use super::DevLogics;
use crate::map::Maps;
use crate::{Res, blocking, held};

/// The parts last read, by the dump and the logic's version: reading them
/// takes every core for seconds, and a map first opened asks several times.
#[derive(Default)]
pub(crate) struct KeptParts(Mutex<Option<(Made, Arc<Vec<MapPart>>)>>);

/// What parts were read from: the dump and the logic's version.
type Made = (PathBuf, u32);

/// Every part of the map a warp lands in, for the logic dev mode reads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_map_parts(app: tauri::AppHandle) -> Res<Vec<MapPart>> {
    blocking(move || {
        let config = Config::load()?;
        let (logic, version) = app.state::<DevLogics>().logic()?;
        let made = (config.chosen_dump()?.to_owned(), version);
        let kept = held(&app.state::<KeptParts>().0, made, || {
            let romfs = config.romfs()?;
            let (areas, regions) = app.state::<Maps>().areas(&app)?;
            let places = app.state::<crate::dev_panel::Places>().get(&config)?;
            parts(&romfs, &areas, &regions, &logic.book.rooms, &places)
        })?;
        Ok(kept.as_ref().clone())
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
        let romfs = Config::load()?.romfs()?;
        let game = crate::dev_panel::dev_game()?;
        let went = game.teleport(&romfs, &place, beside.as_deref(), spot, None)?;
        Ok(went.to_string())
    })
    .await
}

//! Clearing the maps asked about of their zones (draw the logic spec, part 5):
//! what it would take, and the clear.

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_logic::rules::rooms::draw;
use zootr_seed::cleared;
use zootr_services::config::Config;

use super::DevLogics;
use super::undo::saved;
use crate::{Res, blocking};

/// What clearing a map takes away.
#[derive(Serialize, Type)]
pub(crate) struct DevClears {
    zones: u32,
    /// How many of them have an outline drawn by hand.
    drawn: u32,
    /// The links inside one room.
    links: u32,
    /// How many of them were reviewed.
    reviewed: u32,
    /// The other drafts no one has reviewed, as between two rooms.
    drafts: u32,
    /// The checks fetched from a zone that goes, which stay where they lie.
    fetched: u32,
    /// The small-key doors inside one room, which open with its zones gone.
    locks: u32,
    /// How many of the zones that stay lose their shape.
    shapes: u32,
    /// How many grottos stay, each a place of its own.
    grottos: u32,
    /// The other places that stay, by name: the rules use them.
    regions: Vec<String>,
}

/// What clearing map `map` would take away.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_clears(app: AppHandle, map: String) -> Res<DevClears> {
    blocking(move || {
        let logic = app.state::<DevLogics>().book()?;
        let c = draw::clears(&logic.book, &map)?;
        Ok(DevClears {
            zones: c.zones as u32,
            drawn: c.drawn as u32,
            links: c.links as u32,
            reviewed: c.reviewed as u32,
            drafts: c.drafts as u32,
            fetched: c.fetched as u32,
            locks: c.locks as u32,
            shapes: c.shapes as u32,
            grottos: c.kept.grottos as u32,
            regions: c.kept.regions,
        })
    })
    .await
}

/// Clears `maps` in the checkout, all or none, kept to undo as one. Returns
/// the version of the logic it makes.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_clear_maps(app: AppHandle, maps: Vec<String>) -> Res<u32> {
    blocking(move || {
        let romfs = Config::load()?.romfs()?;
        saved(&app, "clear", |dir| cleared::clear(&romfs, dir, &maps))?;
        Ok(app.state::<DevLogics>().refresh()?.version)
    })
    .await
}

//! Clearing the map shown of its zones (draw the logic spec, part 5):
//! what it would take, the clear, and its undo.

use std::sync::Mutex;

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_game::lock;
use zootr_logic::rules::rooms::draw::{self, Undo};
use zootr_seed::cleared;
use zootr_services::config::Config;

use super::{DevLogics, checkout};
use crate::{Res, blocking};

/// What puts the last clear's files back, until it's used.
#[derive(Default)]
pub(crate) struct LastClear(Mutex<Option<Undo>>);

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
    /// The small-key doors inside one room, which open with its zones gone.
    locks: u32,
    /// The zones that stay, each a place of its own.
    kept: u32,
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
            locks: c.locks as u32,
            kept: c.kept as u32,
        })
    })
    .await
}

/// Clears map `map` in the checkout, kept to undo. Returns the version of
/// the logic it makes.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_clear_map(app: AppHandle, map: String) -> Res<u32> {
    blocking(move || {
        let undo = cleared::clear(&Config::load()?.romfs()?, &checkout()?, &map)?;
        *lock(&app.state::<LastClear>().0) = Some(undo);
        Ok(app.state::<DevLogics>().refresh()?.version)
    })
    .await
}

/// Puts the files the last clear changed back as they were, refused once
/// any logic file changed since.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_undo_clear(app: AppHandle) -> Res<()> {
    blocking(move || {
        let last = app.state::<LastClear>();
        let mut last = lock(&last.0);
        let undo = last.as_ref().context("There's no clear to undo")?;
        undo.put_back(&checkout()?)?;
        *last = None;
        Ok(())
    })
    .await
}

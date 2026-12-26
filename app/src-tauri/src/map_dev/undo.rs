//! Undoing the last edit of the logic whose message offers it: a clear, or
//! an outline's save.

use std::sync::Mutex;

use anyhow::Context;
use tauri::{AppHandle, Manager};
use zootr_game::lock;
use zootr_logic::rules::rooms::draw::Undo;

use super::checkout;
use crate::{Res, blocking};

/// What puts the last edit's files back, until it's used.
#[derive(Default)]
pub(crate) struct LastEdit(Mutex<Option<Undo>>);

impl LastEdit {
    /// Keeps `undo`, in place of an older edit's.
    pub(crate) fn keep(&self, undo: Undo) {
        *lock(&self.0) = Some(undo);
    }
}

/// Puts the files the last edit changed back as they were, refused once
/// any logic file changed since.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_undo(app: AppHandle) -> Res<()> {
    blocking(move || {
        let last = app.state::<LastEdit>();
        let mut last = lock(&last.0);
        let undo = last.as_ref().context("There's nothing to undo")?;
        undo.put_back(&checkout()?)?;
        *last = None;
        Ok(())
    })
    .await
}

//! The bank list: the sound files each user (an actor, an event) loads.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap};

use crate::known::field;

/// The bank list's rows, by user.
pub fn rows(doc: &BymlDoc) -> Result<&BymlMap> {
    let rows = doc.root.as_map()?.get(field::BARSLIST_TABLE.get());
    Ok(rows.with_context(missing)?.as_map()?)
}

/// [`rows`], to edit.
pub fn rows_mut(doc: &mut BymlDoc) -> Result<&mut BymlMap> {
    let rows = doc.root.as_mut_map()?.get_mut(field::BARSLIST_TABLE.get());
    Ok(rows.with_context(missing)?.as_mut_map()?)
}

fn missing() -> String {
    format!("no {}", field::BARSLIST_TABLE)
}

/// The bank list at `bytes` with a new user `to` that loads what `from` does.
pub fn copy(bytes: &[u8], from: &str, to: &str) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(bytes)?;
    let rows = rows_mut(&mut doc)?;
    let row: Byml = (rows.get(from))
        .with_context(|| format!("{from} has no banks"))?
        .clone();
    anyhow::ensure!(
        rows.insert(to.into(), row).is_none(),
        "{to} has banks already"
    );
    Ok(doc.to_binary())
}

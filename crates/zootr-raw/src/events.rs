//! What each event the game can start by name runs, from its own table (in
//! `RSDB/`, a list of rows).

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, paths};
use ounce_romfs::Romfs;

use crate::key::{Field, Key};

/// The table of events.
const EVENTS: Key = Key(0x8408_9763_dd66_a775);
/// The flow a row names, as a path, and where in it to start.
const FLOW_FILE: Key = Key(0x54a7_a305_e4ad_c876);
const ENTRY: Key = Key(0x6eca_8548_eb0b_1580);

/// Every table row's id field.
pub const ROW_ID: &str = "__RowId";

/// The romfs path of a table.
pub fn path(table: &str) -> String {
    format!("RSDB/{table}.Product.111.rstbl.byml.zs")
}

/// What an event name runs: its flow, and the entry point when the row
/// names one.
pub type Runs = (String, Option<String>);

/// Every event the game can start by name, and what it runs: the game's
/// own lookup. An event with no flow of its own runs a part of another's.
pub fn events(romfs: &Romfs) -> Result<BTreeMap<String, Runs>> {
    let files = romfs.files("RSDB")?;
    let mut tables = files
        .iter()
        .filter_map(|rel| paths::file_name(rel).split('.').next());
    let table = tables.find(|name| EVENTS.is(name));
    let table = path(table.context("no table of events")?);
    Ok(runs(&BymlDoc::parse(&romfs.read(&table)?)?))
}

/// What each event in setting table `doc` runs.
pub fn runs(doc: &BymlDoc) -> BTreeMap<String, Runs> {
    let rows = doc.root.as_array().into_iter().flatten().filter_map(|r| {
        let flow = paths::stem(text(r, FLOW_FILE)?).to_owned();
        Some((
            text(r, ROW_ID)?.to_owned(),
            (flow, text(r, ENTRY).map(str::to_owned)),
        ))
    });
    rows.collect()
}

/// `row`'s text under `key`, unless it's empty.
fn text(row: &Byml, key: impl Field) -> Option<&str> {
    key.text(row.as_map().ok()?).filter(|s| !s.is_empty())
}

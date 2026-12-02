//! `probe looks`, which writes `fish/files.rs`: every file a fish's look
//! reads, so the dump cache extracts them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::fish::look::{self, BASS, LOACH, Shown};
use crate::settings::NewGame;

const HEADER: &str = "//! Written by `zootr probe looks`, from the dump: rerun it when the pool
//! or its models change, never edit it by hand. See [`super::look`].

/// Every file a fish's look reads, by its path's [`crate::known::hash`]:
/// each fish's model and maps, and each pool item's model, the archives
/// its variations play from and the maps its materials sample. Hashes, so
/// no game name is written here (`crate::game::extract` finds each).
#[rustfmt::skip]
pub(crate) const FILES: [u64; ";

/// Prints `fish/files.rs`. An item whose look can't be read goes to
/// stderr.
pub(super) fn looks(romfs: &Romfs, game: &Path) -> Result<()> {
    let new_game = NewGame::default();
    let mut shown: Vec<Shown> = Vec::new();
    for item in look::items(romfs)? {
        match Shown::of_item(romfs, &item, &new_game) {
            Ok(s) if s.made() => {}
            Ok(s) => shown.push(s),
            Err(e) => eprintln!("{item}: {e:#}"),
        }
    }
    let wanted: BTreeSet<String> = shown.iter().map(Shown::model).collect();
    let mut models: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    crate::game::each_where(
        game,
        |p| wanted.contains(p),
        |path, data| {
            models.insert(path.clone(), romfs.dicts().decompress(&path, &data)?);
            Ok(())
        },
    )?;
    let mut files: BTreeSet<String> = [BASS, LOACH].iter().flat_map(|h| h.files()).collect();
    for s in &shown {
        let read = |p: &str| -> Result<Vec<u8>> {
            models
                .get(p)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("{p} isn't in the dump"))
        };
        match s.files(&read) {
            Ok(f) => files.extend(f),
            Err(e) => eprintln!("{}: {e:#}", s.model()),
        }
    }
    // A map a material names may live in a shared archive, not its own
    // file: the look leaves its tile blank.
    let mut found: BTreeSet<String> = BTreeSet::new();
    crate::game::each_where(
        game,
        |p| files.contains(p),
        |path, _| {
            found.insert(path);
            Ok(())
        },
    )?;
    for gone in files.difference(&found) {
        eprintln!("{gone}: not in the dump");
    }
    let hashes: BTreeSet<u64> = found.iter().map(|f| crate::known::hash(f)).collect();
    println!("{HEADER}{}] = [", hashes.len());
    for h in &hashes {
        println!("    {h:#018x},");
    }
    println!("];");
    Ok(())
}

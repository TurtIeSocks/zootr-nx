//! The commands that list what a seed can name: every placement, exit, item
//! and spot to start at.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_game::known::{ItemName, field};
use zootr_game::{checks, items, world};

/// `zootr census`: each placement and the item it holds, for `--place`.
pub(super) fn census(romfs: &Romfs) -> Result<()> {
    let checks = zootr_logic::holders::roster::all(romfs)?;
    let mut kinds = HashSet::<&str>::new();
    for c in &checks {
        kinds.insert(&c.item);
        println!(
            "{:<60} {:<32} {:>20} {:<32} {:<48} {}",
            c.file,
            c.holder,
            c.hash,
            c.item,
            c.get_event.as_deref().unwrap_or("-"),
            zootr_game::world::shown(c.presence.as_ref())
        );
    }
    let unique: HashSet<u64> = checks.iter().map(|c| c.hash).collect();
    eprintln!(
        "{} placements, {} unique actors, {} item kinds",
        checks.len(),
        unique.len(),
        kinds.len()
    );
    Ok(())
}

/// `zootr items`: each item Link can own, for `--place` and `--give`.
pub(super) fn items(romfs: &Romfs) -> Result<()> {
    let mut drops = HashMap::<ItemName, usize>::new();
    for c in checks::scan(romfs)? {
        *drops.entry(c.item).or_default() += 1;
    }
    let mut items = items::scan(romfs)?;
    items.sort_by_cached_key(|i| (i.category(), i.item));
    for i in &items {
        println!(
            "{:<8} {:<11} {:<11} {:<4} {:>3}  {}",
            i.category(),
            i.field(field::GET_TYPE),
            i.field(field::TAB_CATEGORY),
            if i.assignable.is_some() { "btn" } else { "-" },
            drops.get(&i.item).copied().unwrap_or(0),
            i.item,
        );
    }
    // A line isn't an actor: its id stands for the level Link needs next.
    for id in zootr_ids::progressive::ids() {
        println!(
            "{:<8} {:<11} {:<11} {:<4} {:>3}  {id}",
            "line", "-", "-", "-", 0
        );
    }
    Ok(())
}

/// `zootr exits`: each scene exit, for `--door`.
pub(super) fn exits(romfs: &Romfs) -> Result<()> {
    for e in world::exits(romfs)? {
        println!(
            "{:<28} {} {:<28} {:<44} {:<36} {}",
            e.from,
            e.era,
            e.to,
            e.to_start,
            e.name.as_deref().unwrap_or("-"),
            world::shown(e.presence.as_ref())
        );
    }
    Ok(())
}

/// `zootr spawns`: each spot a new game can start at, for `--spawn`.
pub(super) fn spawns(romfs: &Romfs) -> Result<()> {
    for d in world::destinations(romfs)? {
        println!("{d}");
    }
    Ok(())
}

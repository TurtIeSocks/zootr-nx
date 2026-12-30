//! The sweep's plan for one round, without the game: how each spot would
//! be swept, and the ones it skips with why.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_ids::settings::Settings;
use zootr_live::dev;
use zootr_live::sweep::night::{self, holder_kind};
use zootr_live::sweep::plan::{Planned, Trigger};
use zootr_seed::generate;

/// The sweep's plan for one round of `settings`, rolled into a temp mod
/// folder, which is removed after.
fn round(romfs: &Romfs, seed: u64, settings: &Settings) -> Result<Vec<Planned>> {
    let report = generate::throwaway(night::roll(romfs, seed, settings, &Default::default()))?;
    night::planned(romfs, &report.spots, &dev::places(romfs)?)
}

/// Each spot of the widest sweep mix: hash, area, trigger or skip reason,
/// name.
pub(super) fn spots(romfs: &Romfs, seed: u64, untracked: bool) -> Result<()> {
    let (_, settings) = night::mix(night::pinned("everything")?);
    let pool = round(romfs, seed, &settings)?;
    if untracked {
        let spots: Vec<_> = pool.iter().map(|p| p.spot.clone()).collect();
        let gd = zootr_game::gamedata::GameData::load(romfs)?;
        let tracker = zootr_seed::tracker::Tracker::new(&gd, &spots)?;
        let left = spots.iter().filter(|s| tracker.flag(s.hash).is_none());
        for s in left {
            println!("{:<20} {:<24} {}", s.hash, s.area, s.holder);
        }
        return Ok(());
    }
    for p in pool {
        let how = night::how(&p.trigger);
        println!(
            "{:<20} {:<24} {how:<10} {}",
            p.spot.hash,
            p.spot.area,
            night::name(&p)
        );
    }
    Ok(())
}

/// Tally a round's spots by holder kind and how they'd be swept, and list
/// each skipped spot with its reason. With `only`, the whole plan of each
/// spot whose name holds it instead.
pub fn plan(romfs: &Romfs, mix: Option<&str>, seed: u64, only: Option<&str>) -> Result<()> {
    let (name, settings) = night::mix(mix.map(night::pinned).transpose()?.unwrap_or(0));
    let planned = round(romfs, seed, &settings)?;
    if let Some(only) = only {
        for p in planned.iter().filter(|p| night::name(p).contains(only)) {
            println!(
                "{}  {} (child {:?}, side {:?})",
                night::name(p),
                p.spot.holder,
                p.child,
                p.side
            );
            println!("  {:?}", p.trigger);
        }
        return Ok(());
    }
    let mut tally: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut skipped = Vec::new();
    for p in &planned {
        if let Trigger::Skip(why) = &p.trigger {
            skipped.push(format!("{}  {}: {why}", night::name(p), p.spot.holder));
        }
        let how = night::kind(&p.trigger);
        *tally.entry((holder_kind(&p.spot.holder), how)).or_default() += 1;
    }
    println!("mix {name}, seed {seed}: {} spots", planned.len());
    for ((holder, how), n) in tally {
        println!("{n:5}  {how:5}  {holder}");
    }
    println!("\nskipped:");
    skipped.iter().for_each(|s| println!("  {s}"));
    Ok(())
}

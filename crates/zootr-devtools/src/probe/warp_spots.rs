//! `zootr probe warp-spots`: the spot `dev warp`'s `auto` picks by each
//! check's placement, offline: the placed spots, and the waters with no
//! flag set. A placement with none is flagged `none`, with why each spot
//! failed: the checks a warp can't land by, for a person's eye, and the
//! set a change to `stand::choose` is checked against.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use anyhow::Result;
use clap::Subcommand;
use ounce_romfs::Romfs;

use zootr_derive::nav::{bounds::Sight, kept};
use zootr_game::checks::{self, ItemCheck};
use zootr_game::known::AreaName;
use zootr_game::placed;
use zootr_live::dev::{body, stand};

#[derive(Subcommand)]
pub enum Probe {
    /// Each check's placement with the spot `dev warp`'s `auto` would pick
    /// there, offline (placed spots, waters with no flag set), or `none`
    /// with why each spot failed.
    WarpSpots {
        /// Banc folders containing this, like `KokiriForest`.
        area: Option<String>,
    },
}

/// Prints each place `dev warp` goes to by name, those whose line contains
/// `filter` in any case.
pub(super) fn places(romfs: &Romfs, filter: &str) -> Result<()> {
    let filter = filter.to_lowercase();
    for place in zootr_live::dev::places(romfs)? {
        let place = place.to_string();
        if place.to_lowercase().contains(&filter) {
            println!("{place}");
        }
    }
    Ok(())
}

/// Every check, by its Banc folder: the placed holders, pickups among
/// them, then gifts and scrubs.
fn by_area(romfs: &Romfs, area: Option<&str>) -> Result<BTreeMap<AreaName, Vec<ItemCheck>>> {
    let mut seen = HashSet::new();
    let mut out: BTreeMap<AreaName, Vec<ItemCheck>> = BTreeMap::new();
    for check in checks::scan(romfs)?
        .into_iter()
        .chain(zootr_logic::holders::roster::all(romfs)?)
    {
        if area.is_some_and(|a| !check.area.contains(a)) || !seen.insert(check.hash) {
            continue;
        }
        out.entry(check.area).or_default().push(check);
    }
    Ok(out)
}

pub(super) fn run(romfs: &Romfs, game: &Path, probe: Probe) -> Result<()> {
    let Probe::WarpSpots { area } = probe;
    let givers = zootr_seed::map::givers::givers(romfs)?;
    let (mut count, mut none) = (0, 0);
    for (area, checks) in by_area(romfs, area.as_deref())? {
        for (map, poses) in placed::poses_in(romfs, &area)? {
            // A check's own placement, else a gift's first giver there.
            let here: Vec<(u64, u64)> = (checks.iter())
                .filter_map(|c| {
                    let stand_ins = givers.get(&c.hash).into_iter().flatten().copied();
                    let mut hashes = std::iter::once(c.hash).chain(stand_ins);
                    hashes.find(|h| poses.contains_key(h)).map(|h| (c.hash, h))
                })
                .collect();
            if here.is_empty() {
                continue;
            }
            let level = kept::floored_off(romfs, game, &map, map.ends_with(placed::CHILD))?;
            let sight = Sight::physical(romfs, &level)?;
            for (check, hash) in here {
                let placed = level.placement(hash)?;
                let name = &placed.name;
                count += 1;
                let body = match body::body(romfs, name, placed.pose.scale) {
                    Ok(body) => body,
                    Err(e) => {
                        none += 1;
                        println!("{check:<20} {map:<28} {name:<28} {e:#}");
                        continue;
                    }
                };
                let customer = stand::counter::customer_of(romfs, &map, placed)?;
                match stand::choose(&sight, placed, placed.pose.at, body, customer) {
                    Ok(c) => {
                        let at = checks::xyz(c.at);
                        println!("{check:<20} {map:<28} {name:<28} {:<11} {at}", c.tried);
                    }
                    Err(refused) => {
                        none += 1;
                        println!("{check:<20} {map:<28} {name:<28} none");
                        for failed in &refused.failed {
                            println!("  {failed}");
                        }
                    }
                }
            }
        }
    }
    eprintln!("{count} placements, {none} with no spot");
    Ok(())
}

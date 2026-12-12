//! `probe barren`: which pause-map areas a barren hint could name.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use ounce_formats::Romfs;

use crate::hints::barren;
use crate::map::pins;
use crate::map::regions::Regions;
use crate::names::Names;

/// First every check's area, then each seed's tallies.
pub(super) fn barren(
    romfs: &Romfs,
    seeds: u64,
    mut base: crate::settings::Settings,
    settings: &[(String, serde_json::Value)],
) -> Result<()> {
    coverage(romfs)?;
    base.extend(settings.iter().cloned());
    let new_game = crate::settings::NewGame::from_settings(&base, &[])?;
    let checks = crate::checks::dealt(romfs, &new_game)?;
    let book = crate::rules::Book::load()?;
    let ctx = crate::rules::Ctx::new(&new_game);
    let world = crate::logic::World::build(romfs, &book, &ctx, &checks)?;
    let wanted = world.items();
    let names = Names::load(romfs, checks.iter().map(|c| c.item.as_str()))?;
    println!(
        "\nitems a rule names: {} of {} placed kinds",
        wanted.len(),
        checks
            .iter()
            .map(|c| c.item.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    );
    let listed: Vec<String> = wanted.iter().map(|i| names.item(i)).collect();
    println!("  {}", listed.join(", "));
    for seed in 1..=seeds {
        let dir = std::env::temp_dir().join(format!("zootr-probe-barren-{}", std::process::id()));
        let report = crate::generate::shuffle(
            romfs,
            &dir,
            seed,
            &crate::shuffle::Fixed::new(),
            &new_game,
            &crate::progress::Run::silent(),
        );
        let _ = std::fs::remove_dir_all(&dir);
        let report = report?;
        let areas = barren::areas(romfs, &report.spots)?;
        let tallies = barren::tallies(&report.spots, &areas, &wanted);
        let candidates = tallies.values().filter(|t| t.barren()).count();
        println!(
            "\nseed {seed}: {} spots, {} areas, {candidates} barren with a shuffled spot",
            report.spots.len(),
            tallies.len()
        );
        let mut held: BTreeMap<&str, usize> = BTreeMap::new();
        for s in report.spots.iter().filter(|s| !s.impossible && !s.given) {
            if wanted.contains(s.item.as_str()) {
                *held.entry(&s.item).or_default() += 1;
            }
        }
        let held: Vec<String> = held
            .iter()
            .map(|(i, n)| format!("{}x{n}", names.item(i)))
            .collect();
        println!("  needed kinds placed: {}", held.join(", "));
        println!("  {:<22} {:<28} spots shuffled needed", "area", "name");
        for (area, t) in &tallies {
            let flag = match (t.needed, t.shuffled) {
                (0, 0) => "barren, kept",
                (0, _) => "BARREN",
                _ => "",
            };
            println!(
                "  {area:<22} {:<28} {:>5} {:>8} {:>6}  {flag}",
                names.area(area),
                t.spots,
                t.shuffled,
                t.needed
            );
        }
    }
    Ok(())
}

/// Every check the shuffle can deal, where the game's volumes put it.
fn coverage(romfs: &Romfs) -> Result<()> {
    let spots = pins::every_check(romfs)?;
    let regions = Regions::every(romfs)?;
    let names = Names::load(romfs, [])?;
    let pinned = pins::pins_on(romfs, &HashMap::new(), &spots)?;
    let mut by_hash: BTreeMap<u64, Vec<&pins::Pin>> = BTreeMap::new();
    pinned
        .iter()
        .for_each(|p| by_hash.entry(p.hash).or_default().push(p));
    let also: std::collections::HashSet<u64> = pinned.iter().flat_map(|p| p.also.clone()).collect();
    let distinct: BTreeMap<u64, &str> = spots.iter().map(|s| (s.hash, s.area.as_str())).collect();
    let mut unpinned: BTreeMap<&str, usize> = BTreeMap::new();
    for (hash, area) in &distinct {
        if !by_hash.contains_key(hash) && !also.contains(hash) {
            *unpinned.entry(area).or_default() += 1;
        }
    }
    println!(
        "{} checks, {} with a position (own or shared), {} without",
        distinct.len(),
        distinct.len() - unpinned.values().sum::<usize>(),
        unpinned.values().sum::<usize>()
    );
    for (folder, n) in &unpinned {
        println!("  no position, folder {folder}: {n}");
    }
    let mut no_volume: BTreeMap<&str, usize> = BTreeMap::new();
    let mut outside: BTreeMap<&str, usize> = BTreeMap::new();
    let mut outside_by_map: BTreeMap<&str, usize> = BTreeMap::new();
    let mut areas: BTreeMap<String, usize> = BTreeMap::new();
    let mut disagree = 0;
    for ps in by_hash.values() {
        let mut seen = Vec::new();
        for p in ps {
            let Some(r) = regions.get(&p.map) else {
                *no_volume.entry(&p.map).or_default() += 1;
                seen.push(
                    distinct
                        .get(&p.hash)
                        .copied()
                        .unwrap_or_default()
                        .to_owned(),
                );
                continue;
            };
            let area = match r.at(p.at) {
                Some(a) => a,
                None => {
                    let many = r
                        .sizes()
                        .map(|(n, _)| n)
                        .collect::<std::collections::BTreeSet<_>>();
                    let key = if many.len() > 1 {
                        "several areas"
                    } else {
                        "one area"
                    };
                    *outside.entry(key).or_default() += 1;
                    if many.len() > 1 {
                        *outside_by_map.entry(&p.map).or_default() += 1;
                    }
                    match r.main() {
                        Some(a) => a,
                        None => continue,
                    }
                }
            };
            seen.push(area.to_owned());
        }
        seen.dedup();
        disagree += usize::from(seen.iter().any(|a| *a != seen[0]));
        if let Some(a) = seen.first() {
            *areas.entry(a.clone()).or_default() += 1;
        }
    }
    println!("positions on a map with no area volume (pins by map):");
    no_volume.iter().for_each(|(m, n)| println!("  {m}: {n}"));
    println!("positions in no volume, taken as the map's widest (pins):");
    outside
        .iter()
        .for_each(|(m, n)| println!("  on a map with {m}: {n}"));
    println!("  of those on a map with several areas, by map:");
    outside_by_map
        .iter()
        .for_each(|(m, n)| println!("    {m}: {n}"));
    println!("maps with several areas:");
    for (m, r) in &regions {
        let names: std::collections::BTreeSet<&str> = r.sizes().map(|(n, _)| n).collect();
        if names.len() > 1 {
            let at = pinned.iter().filter(|p| p.map == *m).count();
            println!("  {m}: {names:?}, {at} pins");
        }
    }
    println!("checks whose child and adult maps name different areas: {disagree}");
    println!("areas, with the game's text name, and the longest English line:");
    for (area, n) in &areas {
        let name = names.area(area);
        let said = barren::line("Mals/USen.Product.110.sarc.zs", area, &name);
        let widest = said.lines().map(|l| l.chars().count()).max().unwrap_or(0);
        let text = if names.knows_area(area) {
            ""
        } else {
            " NO TEXT"
        };
        println!("  {area:<22} {name:<28} {n:>5} checks, widest line {widest}{text}");
    }
    Ok(())
}

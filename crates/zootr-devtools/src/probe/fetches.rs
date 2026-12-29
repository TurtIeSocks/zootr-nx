//! `zootr probe hooks --checks`: the checks Link brings to him with the
//! Boomerang or a hookshot, by zone, where nothing else he'd need gets him
//! to them.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use zootr_derive::derive::rooms::beans::every_check;
use zootr_derive::map::drawn::areas;
use zootr_derive::map::ground::{Clip, Ground, Place};
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::known::MapName;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::draw::leads;
use zootr_logic::rules::rooms::part_of;
use zootr_seed::map::shown::Shown;

/// Prints each check of `map` fetched from a zone that isn't its own, by the
/// logic data in `data` or what's built in.
pub(super) fn fetches(romfs: &Romfs, map: &MapName, data: Option<&Path>) -> Result<()> {
    let areas = areas(romfs)?;
    let (area, child) = (areas.iter())
        .find_map(|a| {
            let at = (a.maps.iter()).position(|m| m.as_deref() == Some(&**map))?;
            Some((a, at == 0))
        })
        .context("no area has a picture of that map")?;
    let clip = Clip::of(area, &[]).context("its area has no picture")?;
    let ground = Ground::of(romfs, map, Some(&clip))?;
    let book = match data {
        Some(dir) => Book::load_from(dir)?,
        None => Book::load()?,
    };
    let rooms = rooms_on(&book, map);
    let (zones, places): (Vec<_>, Vec<_>) = (rooms.iter())
        .flat_map(|r| r.file.part.iter().map(move |p| (*r, p)))
        .filter_map(|(r, p)| Some(((r, p), Place::of(&r.file, p)?)))
        .unzip();
    let started = std::time::Instant::now();
    let every = every_check(romfs)?;
    let found = ground.fetches(
        romfs,
        map,
        (&book, &places),
        &every,
        &Shown::new_file(child),
    )?;
    println!(
        "{:.1} s, {} zones",
        started.elapsed().as_secs_f32(),
        zones.len()
    );
    let (mut new, mut walked, mut adrift) = (0, 0, BTreeSet::new());
    for f in &found {
        let (room, part) = zones[f.from];
        let from = (room.file.room, part.key);
        let own: Vec<_> = (rooms.iter())
            .flat_map(|r| r.file.check.iter().map(move |c| (r.file.room, c)))
            .filter(|(_, c)| c.hash == f.hash)
            .collect();
        if own.is_empty() {
            adrift.insert(f.name.as_str());
        }
        let stands = |to: (u32, _)| {
            to == from || (f.with.iter()).all(|w| leads(&book, &room.node, from, to, w.word()))
        };
        if own.iter().any(|(r, c)| stands((*r, part_of(c.part)))) {
            walked += 1;
            continue;
        }
        new += 1;
        let with: Vec<&str> = f.with.iter().map(|w| w.word()).collect();
        let at = own.iter().map(|(r, c)| format!("{r}{}", part_of(c.part)));
        let [x, y, z] = f.stand;
        println!(
            "{:44} in {:8} from {}{}: {:4.1} m [{}] at {x:.1},{y:.1},{z:.1}",
            f.name,
            at.collect::<Vec<_>>().join(" "),
            from.0,
            from.1,
            f.far,
            with.join(" or "),
        );
    }
    println!(
        "{new} new, {walked} he walks to, {} in no zone: {adrift:?}",
        adrift.len()
    );
    Ok(())
}

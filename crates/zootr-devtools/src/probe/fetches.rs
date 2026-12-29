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
use zootr_logic::logic::added::kind_need;
use zootr_logic::rules::rooms::draw::{DraftCheck, fetches_covered, may_fetch};
use zootr_logic::rules::{ALWAYS, Book};
use zootr_seed::map::shown::Shown;

/// Prints each check of `map` a zone fetches that nothing else gets Link to, by
/// the logic data in `data` or what's built in.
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
    let kinds: Vec<String> = (found.iter())
        .map(|f| {
            let check = every.iter().find(|c| c.hash == f.hash);
            let need = check.and_then(|c| kind_need(&book, c));
            need.map_or_else(|| ALWAYS.to_owned(), |(word, _)| word)
        })
        .collect();
    let (lie, adrift): (Vec<_>, Vec<_>) =
        (found.iter().zip(&kinds)).partition(|(f, _)| may_fetch(&book, f.hash));
    let drafts: Vec<DraftCheck> = (lie.iter())
        .map(|(f, kind)| {
            let (room, part) = zones[f.from];
            DraftCheck {
                leaf: &room.leaf,
                part: part.key,
                hash: f.hash,
                needs: f.needs(),
                why: "",
                kind,
                far: f.far,
            }
        })
        .collect();
    let covered = fetches_covered(&book, &[], &drafts, &vec![false; drafts.len()])?;
    for (((f, _), d), _) in (lie.iter().zip(&drafts).zip(&covered)).filter(|(_, gone)| !**gone) {
        let (room, part) = zones[f.from];
        let [x, y, z] = f.stand;
        println!(
            "{:44} from {}{}: {:4.1} m [{}] at {x:.1},{y:.1},{z:.1}",
            f.name, room.file.room, part.key, f.far, d.needs,
        );
    }
    let gone = covered.iter().filter(|gone| **gone).count();
    let adrift: BTreeSet<&str> = adrift.iter().map(|(f, _)| f.name.as_str()).collect();
    println!(
        "{} new, {gone} he gets to anyway, {} in no drawn place: {adrift:?}",
        covered.len() - gone,
        adrift.len()
    );
    Ok(())
}

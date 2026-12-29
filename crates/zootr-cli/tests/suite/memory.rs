//! The memory the game sets aside for each table a seed gives more rows. A
//! table short of it crashes the Mac build as it loads, and no other build,
//! so nothing else here would say.

use std::collections::BTreeMap;

use ounce_formats::{Byml, BymlDoc, Restbl, par_map};
use ounce_romfs::{PACKS, actor_memory, pack_file, pack_of};
use roead::sarc::Sarc;
use zootr_content::marks::foes::{PREFIX, plain};

use crate::written::{self, Mod};

/// What the game sets aside for a table of its own with no rows.
const EMPTY: usize = 5400;

/// The most the game sets aside over a file's bytes for one it reads as it
/// lies, a map or the actors' list. A table it reads into parts of its own
/// takes more, and each row costs more than its bytes.
const AS_IT_LIES: usize = 4096;

/// How many rows `byml` holds, in lists at any depth.
fn rows(byml: &Byml) -> usize {
    match byml {
        Byml::Array(list) => list.len() + list.iter().map(rows).sum::<usize>(),
        Byml::Map(map) => map.values().map(rows).sum(),
        _ => 0,
    }
}

/// The rows and the bytes of each table in the file at `rel`, by the path
/// its memory goes by.
fn tables(rel: &str, data: &[u8]) -> Vec<(String, (usize, usize))> {
    let one = |name: &str, data: &[u8]| {
        let table = [".byml", ".bgyml"].iter().any(|end| name.ends_with(end));
        let doc = table.then(|| BymlDoc::parse(data).unwrap())?;
        Some((name.to_owned(), (rows(&doc.root), data.len())))
    };
    if !rel.ends_with(".pack.zs") {
        return one(rel.trim_end_matches(".zs"), data).into_iter().collect();
    }
    let pack = Sarc::new(data).unwrap();
    let members = pack.files().filter_map(|f| one(f.name?, f.data));
    members.collect()
}

/// The kind of table at `path`: what follows its name.
fn kind(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap();
    name.split_once('.').map_or("", |(_, kind)| kind)
}

/// Each table of `seed`'s with less memory than its rows cost: how much it
/// has over the game's own, and how much its new rows need. A new table is
/// held to the cheapest row its kind has in the game.
fn short(seed: &Mod) -> (usize, Vec<String>) {
    let table = seed.romfs.restbl_rel().unwrap();
    let own = Restbl::parse(&seed.romfs.read(&table).unwrap()).unwrap();
    let ours = Restbl::parse(&seed.read(&table)).unwrap();
    let paths: Vec<&str> = seed.paths().collect();
    let read = par_map(&paths, |rel| {
        let game = seed.romfs.has(rel).then(|| seed.romfs.read(rel).unwrap());
        let game = game.map_or(Vec::new(), |data| tables(rel, &data));
        (game, tables(rel, &seed.read(rel)))
    });
    // A marked copy's tables are its enemy's, whose pack the seed may leave.
    let hosts = paths.iter().filter_map(|rel| {
        let name = pack_of(rel).filter(|name| name.starts_with(PREFIX))?;
        let host = pack_file(&plain(name));
        Some(tables(&host, &seed.romfs.read(&host).unwrap()))
    });
    let (game, new): (Vec<_>, Vec<_>) = read.into_iter().unzip();
    let game: BTreeMap<_, _> = hosts.chain(game).flatten().collect();
    let new: BTreeMap<_, _> = new.into_iter().flatten().collect();

    // What a row costs in each table the game reads into parts of its own.
    let cost = |path: &str, (rows, bytes): (usize, usize)| {
        let entry = own.get(path)? as usize;
        let parts = rows > 0 && entry > bytes + AS_IT_LIES;
        parts.then(|| entry.saturating_sub(EMPTY) / rows)
    };
    let mut cheapest: BTreeMap<&str, usize> = BTreeMap::new();
    for (path, size) in &game {
        if let Some(cost) = cost(path, *size) {
            let least = cheapest.entry(kind(path)).or_insert(cost);
            *least = cost.min(*least);
        }
    }
    let mut asked = 0;
    let mut short = Vec::new();
    for (path, (rows, _)) in &new {
        let (had, was, row) = match game.get(path) {
            Some(size) => (size.0, own.get(path), cost(path, *size)),
            // One of the game's own, in a pack the seed adds.
            None if own.get(path).is_some() => continue,
            None => (0, Some(EMPTY as u32), cheapest.get(kind(path)).copied()),
        };
        let (Some(was), Some(row), Some(now)) = (was, row, ours.get(path)) else {
            continue;
        };
        if *rows <= had {
            continue;
        }
        asked += 1;
        let (more, need) = (now.saturating_sub(was) as usize, row * (rows - had));
        if more < need {
            short.push(format!("{path}: {more} of {need} for {had} -> {rows} rows"));
        }
    }
    (asked, short)
}

#[test]
fn every_table_with_more_rows_has_the_memory_for_them() {
    for seed in [written::every, written::comforts, written::ways] {
        let Some(seed) = seed() else { return };
        let (asked, short) = short(seed);
        assert!(asked > 20, "only {asked} tables gained rows");
        assert!(
            short.is_empty(),
            "{} short: {:#?}",
            short.len(),
            &short[..short.len().min(40)]
        );
    }
}

/// Each actor file in the pack `data` whose entry in `table` isn't as `fits`
/// has it, given what it is and what the file needs.
fn actors_off(data: &[u8], table: &Restbl, fits: fn(u32, u32) -> bool) -> Vec<String> {
    let pack = Sarc::new(data).unwrap();
    let actors = pack.files().filter_map(|f| {
        let name = f.name.filter(|name| name.starts_with("Actor/"))?;
        let (is, needs) = (table.get(name)?, actor_memory(f.data).unwrap());
        (!fits(is, needs)).then(|| format!("{name}: {is} of {needs}"))
    });
    actors.collect()
}

/// What an actor file needs is a rule read off the game's own.
#[test]
fn every_actor_file_of_the_games_has_the_memory_the_rule_gives() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let table = Restbl::parse(&romfs.read(&romfs.restbl_rel().unwrap()).unwrap()).unwrap();
    let packs = romfs.files(PACKS.0).unwrap();
    assert!(packs.len() > 1000, "only {} packs", packs.len());
    let off = par_map(&packs, |rel| {
        actors_off(&romfs.read(rel).unwrap(), &table, |is, needs| is == needs)
    });
    let off = off.concat();
    assert!(
        off.is_empty(),
        "{} off: {:#?}",
        off.len(),
        &off[..off.len().min(40)]
    );
}

/// Components are a map, which the count of rows above passes over: Talon's
/// file named two more in a seed that test passed, and the child's Market
/// crashed the game.
#[test]
fn every_actor_file_has_the_memory_for_its_components() {
    for seed in [written::every, written::comforts, written::ways] {
        let Some(seed) = seed() else { return };
        let table = Restbl::parse(&seed.read(&seed.romfs.restbl_rel().unwrap())).unwrap();
        let packs: Vec<&str> = seed.paths().filter(|rel| pack_of(rel).is_some()).collect();
        let short = par_map(&packs, |rel| {
            actors_off(&seed.read(rel), &table, |is, needs| is >= needs)
        });
        let short = short.concat();
        assert!(
            short.is_empty(),
            "{} short: {:#?}",
            short.len(),
            &short[..short.len().min(40)]
        );
    }
}

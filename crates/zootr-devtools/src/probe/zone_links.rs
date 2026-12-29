//! The links drafted between a map's zones, beside the ones drawn by hand.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use zootr_derive::map::drawn::areas;
use zootr_derive::map::ground::{Clip, Ground, Place, Search, Way};
use zootr_derive::nav::bounds::rooms_on;
use zootr_game::known::MapName;
use zootr_game::world::Era;
use zootr_ids::progressive::Lines;
use zootr_ids::settings::{Setting, Words};
use zootr_logic::engine::Need;
use zootr_logic::lang::parse;
use zootr_logic::rules::friendly::words;
use zootr_logic::rules::{Book, Ctx};
use zootr_seed::map::shown::Shown;

/// How many things two rules may ask between them and still be compared.
const MOST: usize = 14;

/// The things `need` asks, its age aside.
fn leaves(need: &Need, found: &mut Vec<String>) {
    match need {
        Need::All(ns) | Need::Any(ns) => ns.iter().for_each(|n| leaves(n, found)),
        Need::Always | Need::Never | Need::Era(_) => {}
        leaf => {
            let leaf = leaf.to_string();
            if !found.contains(&leaf) {
                found.push(leaf);
            }
        }
    }
}

/// What `needs` asks, as a rule file writes it.
fn asked(book: &Book, needs: &str, ctx: &Ctx) -> Result<Need> {
    let mut rule = parse(needs)?;
    words(&mut rule)?;
    book.resolve(rule.to_string(), ctx)
}

/// Whether `need` is met by those of `all` that `held` has a bit for.
fn met(need: &Need, era: Era, all: &[String], held: usize) -> bool {
    match need {
        Need::Always => true,
        Need::Never => false,
        Need::Era(e) => *e == era,
        Need::All(ns) => ns.iter().all(|n| met(n, era, all, held)),
        Need::Any(ns) => ns.iter().any(|n| met(n, era, all, held)),
        leaf => {
            let leaf = leaf.to_string();
            all.iter()
                .position(|l| *l == leaf)
                .is_some_and(|i| held >> i & 1 == 1)
        }
    }
}

/// How a drafted rule compares with the hand's: `=`, or whether it asks
/// more, less or something else.
fn beside(draft: &Need, hand: &Need, era: Era) -> &'static str {
    let mut all = vec![];
    leaves(draft, &mut all);
    leaves(hand, &mut all);
    if all.len() > MOST {
        return "?";
    }
    let (mut more, mut less) = (false, false);
    for held in 0..1usize << all.len() {
        match (met(draft, era, &all, held), met(hand, era, &all, held)) {
            (false, true) => more = true,
            (true, false) => less = true,
            _ => {}
        }
    }
    match (more, less) {
        (false, false) => "=",
        (true, false) => "more",
        (false, true) => "less",
        (true, true) => "other",
    }
}

/// Prints each pair of map `map`'s zones with a drafted link or one drawn by
/// hand between them, by the logic data in `data` or what's built in. Link is
/// counted on to make `jumps` % of his longest jump.
pub fn zone_links(romfs: &Romfs, map: &MapName, jumps: f32, data: Option<&Path>) -> Result<()> {
    let areas = areas(romfs)?;
    let (area, child) = (areas.iter())
        .filter(|a| a.host.is_none())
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
        .flat_map(|r| r.file.part.iter().map(move |p| (&r.file, p)))
        .filter_map(|(file, p)| Some(((file.room, p), Place::of(file, p)?)))
        .unzip();
    let started = std::time::Instant::now();
    let state = Shown::new_file(child);
    let search = Search {
        book: &book,
        places: &places,
        jumps: jumps / 100.0,
        stop: &AtomicBool::new(false),
    };
    let found = ground.ways(romfs, map, &search, &state)?;
    println!("{:.1} s", started.elapsed().as_secs_f32());
    let ways: BTreeMap<(usize, usize), &Way> = found.iter().map(|w| ((w.from, w.to), w)).collect();
    let spot = |room, key| (zones.iter()).position(|(r, p)| *r == room && p.key == key);
    let mut drawn: BTreeMap<(usize, usize), Vec<_>> = BTreeMap::new();
    let mut out = 0;
    for r in &rooms {
        for l in &r.file.link {
            match (spot(r.file.room, l.from), spot(l.to, l.to_part)) {
                (Some(a), Some(b)) => drawn.entry((a, b)).or_default().push(l),
                _ => out += 1,
            }
        }
    }
    println!("{} zones, {out} links with an end in none", zones.len());
    // Nothing's given: a jump and a swim are items.
    let mut ctx = Ctx::for_checks();
    ctx.lines = Lines::widest(ctx.progressive);
    ctx.on = Words::of([
        Setting::ShuffleSwim,
        Setting::ShuffleJump,
        Setting::ShuffleLift,
    ]);
    let era = if child { Era::Child } else { Era::Adult };
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let pairs: BTreeSet<_> = ways.keys().chain(drawn.keys()).copied().collect();
    for pair in pairs {
        let hand = drawn.get(&pair);
        let way = ways.get(&pair);
        let mark = match (hand, way) {
            (Some(ls), Some(w)) => {
                let any = Need::Any(
                    (ls.iter())
                        .map(|l| asked(&book, &l.needs, &ctx))
                        .collect::<Result<_>>()?,
                );
                beside(&asked(&book, &w.needs, &ctx)?, &any, era)
            }
            (Some(_), None) => "MISSED",
            (None, _) => "new",
        };
        *counts.entry(mark).or_default() += 1;
        let hand: Vec<String> = (hand.into_iter().flatten())
            .map(|l| {
                let guess = if l.guess { "?" } else { "" };
                format!("{}{guess} [{}]", l.via.word(), l.needs)
            })
            .collect();
        let way = way.map_or("-".to_owned(), |w| {
            let spot = |[x, y, z]: [f32; 3]| format!("{x:.1},{y:.1},{z:.1}");
            let up = w.land[1] - w.leave[1];
            let past: String = (w.past.iter())
                .map(|p| {
                    let wall = if p.wall { "the wall of " } else { "" };
                    format!(" past {wall}{} #{:016x}", p.name, p.hash)
                })
                .collect();
            format!(
                "{} [{}] {:.1} across {up:+.1} at {} to {}{past}",
                w.via.word(),
                w.needs,
                w.far,
                spot(w.leave),
                spot(w.land)
            )
        });
        let (a, b) = (zones[pair.0].1.key, zones[pair.1].1.key);
        println!("{mark:6} {a} -> {b}: {way} | hand {}", hand.join("; "));
    }
    println!("{counts:?}");
    Ok(())
}

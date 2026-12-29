//! `zootr probe map`, `map-fit`, `map-off`, `map-here` and `regions`: a
//! map's floor plan, which capture camera took its pause-map picture, what
//! no picture shows, what Follow shows, and where its areas meet.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use clap::Subcommand;
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;

use super::or_dash;
use super::values::map_name;
use zootr_game::checks::xyz;
use zootr_game::known::MapName;
use zootr_game::placed;

#[derive(Subcommand)]
pub enum Probe {
    /// A map's floor plan as JSON, for the ledger to draw: its navmesh's
    /// faces by room, every placement, and each locked door's two rooms.
    Map {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
    },
    /// Each map holding dealt checks that no pause map picture shows, and
    /// each dealt check no map places.
    MapOff,
    /// What the map's Follow shows for Link at height `y` on `map`: the map
    /// whose picture draws it, and his floor (`zootr dev here` gives each).
    MapHere {
        #[arg(value_parser = map_name)]
        map: MapName,
        #[arg(allow_negative_numbers = true)]
        y: f32,
        /// The dungeon room he stands in.
        #[arg(long)]
        room: Option<i32>,
    },
    /// A map's areas by the game's `LocationArea` volumes, each footprint's
    /// size, and where one opens into another by its map icons (where Lon
    /// Lon Ranch meets Hyrule Field on one map).
    Regions {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
    },
    /// How well each pause-map area's picture fits its map at the game's
    /// capture camera (1 is perfect), each age.
    MapFit {
        /// One menu area, like the Banc folder's name.
        area: Option<String>,
        /// With an area: draw its placements (chests red, doors blue) on its
        /// pictures, as `OUT.0.png` (child) and `OUT.1.png` (adult).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Checks the map pins within `near` m of each other on one map and
    /// floor, so their pins cover each other: a crate and the Gold
    /// Skulltula inside it, a giver's gifts.
    MapStacks {
        #[arg(long, default_value_t = 0.5)]
        near: f32,
    },
    /// How long each stage of the app's map load takes from this dump, and
    /// how big its JSON is: the pictures' bake, the dump's areas, floors,
    /// regions and links, every plando pin, and the installed seed's pins.
    MapLoad,
    /// Every check the map lists under "Not on the map", with every
    /// shuffle on, as TSV: its name, area, kind, hash, and why no level
    /// shows it. A count per reason goes to stderr. With a map, what of it
    /// no logic covers instead, as the map's warning signs show it: each
    /// puzzle no rule names and each zone no link leads into.
    Unmapped {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: Option<MapName>,
    },
    /// The Dev map's bench seed `seed`, shuffled as the app shuffles it
    /// with the draft's settings: each check whose name holds `name`, with
    /// its item, round, rule as the card words it, and what opened it.
    Bench { seed: u64, name: String },
}

pub(super) fn run(romfs: &Romfs, probe: Probe) -> Result<()> {
    match probe {
        Probe::Map { map } => self::map(romfs, &map),
        Probe::MapOff => off(romfs),
        Probe::MapHere { map, y, room } => here(romfs, &map, room, y),
        Probe::Regions { map } => regions(romfs, &map),
        Probe::MapFit { area, out } => fit(romfs, area.as_deref(), out.as_deref()),
        Probe::MapStacks { near } => stacks(romfs, near),
        Probe::MapLoad => load(romfs),
        Probe::Unmapped { map: None } => super::unmapped::unmapped(romfs),
        Probe::Unmapped { map: Some(map) } => super::warnings::warnings(romfs, &map),
        Probe::Bench { seed, name } => bench(romfs, seed, &name),
    }
}

fn map(romfs: &Romfs, map: &MapName) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string(&zootr_derive::map::plan::plan(romfs, map)?)?
    );
    Ok(())
}

fn fit(romfs: &Romfs, only: Option<&str>, out: Option<&Path>) -> Result<()> {
    use zootr_seed::map::{art, fit};
    for area in art::areas(romfs)? {
        if only.is_some_and(|o| o != area.name) {
            continue;
        }
        let Some(frame) = area.frame else {
            println!("{} no camera", area.name);
            continue;
        };
        for age in 0..2 {
            let Some(map) = &area.maps[age] else { continue };
            let Some(pic) = (fit::check_picture(&area, age).iter())
                .find_map(|n| art::picture(romfs, n).transpose())
                .transpose()?
            else {
                println!("{} {map}: no picture", area.name);
                continue;
            };
            let placed = placed::Map::open(romfs, &MapName::of(map))?.placements();
            let uvs: Vec<[f32; 2]> = (placed.iter())
                .map(|p| fit::uv(frame, p.pose.at[0], p.pose.at[2]))
                .collect();
            println!(
                "{:.3} {} {map} {} frame {frame:?}",
                fit::Mask::of(&pic).score(&uvs),
                area.name,
                pic.name
            );
            if let Some(out) = out.filter(|_| only.is_some()) {
                let mut pic = pic;
                for (p, uv) in placed.iter().zip(&uvs) {
                    let colour = match () {
                        _ if p.name.contains("TBox") => [230, 20, 20, 255],
                        _ if p.name.contains("Door") => [20, 60, 230, 255],
                        _ => [40, 40, 40, 255],
                    };
                    dot(&mut pic, *uv, colour);
                }
                std::fs::write(
                    out.with_extension(format!("{age}.png")),
                    zootr_game::pictures::png(&pic)?,
                )?;
            }
        }
    }
    Ok(())
}

/// A dot on `pic` at `uv`.
fn dot(pic: &mut ounce_formats::Texture, uv: [f32; 2], colour: [u8; 4]) {
    let (cx, cy) = (
        (uv[0] * pic.width as f32) as isize,
        (uv[1] * pic.height as f32) as isize,
    );
    for dy in -9..=9_isize {
        for dx in -9..=9_isize {
            let (x, y) = (cx + dx, cy + dy);
            let inside =
                (0..pic.width as isize).contains(&x) && (0..pic.height as isize).contains(&y);
            if dx * dx + dy * dy <= 81 && inside {
                let i = (y as usize * pic.width + x as usize) * 4;
                pic.rgba[i..i + 4].copy_from_slice(&colour);
            }
        }
    }
}

/// What Follow shows for Link at height `y` on `map`, in `room`.
fn here(romfs: &Romfs, map: &MapName, room: Option<i32>, y: f32) -> Result<()> {
    let floors = zootr_derive::map::with_plans::floors(romfs)?;
    let (map, floor) = zootr_seed::map::pins::followed(&floors, map, room, y);
    println!("{map} {}", floor.as_deref().unwrap_or("-"));
    Ok(())
}

/// Each map holding dealt checks that no pause map picture shows, with how
/// many and which: those off every picture's edge, and those with no picture at all.
fn off(romfs: &Romfs) -> Result<()> {
    use zootr_derive::map::{drawn, with_plans};
    use zootr_seed::map::pins;
    let areas = drawn::areas(romfs)?;
    let pins = with_plans::pins(romfs, &pins::every_check(romfs)?)?;
    let mut off: std::collections::BTreeMap<String, Vec<&str>> = Default::default();
    for pin in &pins {
        let shown = areas.iter().any(|a| {
            a.maps.contains(&Some(pin.map.clone()))
                && (a.pictures[0] == a.pictures[1]
                    || a.frame.is_some_and(|[l, t, w, d]| {
                        (l..=l + w).contains(&pin.at[0]) && (t..=t + d).contains(&pin.at[2])
                    }))
        });
        if !shown {
            let name = zootr_logic::check_names::of(pin.hash).unwrap_or("?");
            off.entry(pin.map.clone()).or_default().push(name);
        }
    }
    for (map, names) in off {
        println!("{:4} {map}: {}", names.len(), names.join(", "));
    }
    // The checks no map places at all: gifts given in a flow, shop sales.
    let new_game = zootr_edits::start_edits::new_game(&zootr_ids::settings::every_shuffle())?;
    let dealt = zootr_logic::holders::roster::dealt(romfs, &new_game)?;
    let pinned: std::collections::HashSet<u64> = (pins.into_iter())
        .flat_map(|p| std::iter::once(p.hash).chain(p.also))
        .collect();
    let unpinned: Vec<_> = dealt.iter().filter(|c| !pinned.contains(&c.hash)).collect();
    println!("no pin: {}", unpinned.len());
    for c in unpinned {
        let name = zootr_logic::check_names::of(c.hash).unwrap_or("?");
        println!("  {:<22} {:<28} {:<40} {}", c.area, c.holder, name, c.file);
    }
    println!("pictures: {}", with_plans::baked(romfs)?.display());
    Ok(())
}

fn regions(romfs: &Romfs, map: &MapName) -> Result<()> {
    let all = zootr_logic::area_volumes::Regions::all(romfs)?;
    let Some(regions) = all.get(map) else {
        println!("{map} holds one area");
        return Ok(());
    };
    for (name, size) in regions.sizes() {
        println!("{name} {size:.0} m2");
    }
    for c in &regions.crossings {
        println!("{} -> {} at {}", c.from, c.to, xyz(c.at));
    }
    Ok(())
}

fn stacks(romfs: &Romfs, near: f32) -> Result<()> {
    use zootr_derive::map::with_plans;
    use zootr_seed::map::pins;
    let pins = with_plans::pins(romfs, &pins::every_check(romfs)?)?;
    let mut seen = vec![false; pins.len()];
    let (mut groups, mut stacked) = (0, 0);
    for (i, pin) in pins.iter().enumerate() {
        if seen[i] {
            continue;
        }
        let close =
            |q: &pins::Pin| q.map == pin.map && q.floor == pin.floor && flat(q.at, pin.at) <= near;
        let group: Vec<usize> = (i..pins.len())
            .filter(|&j| !seen[j] && close(&pins[j]))
            .collect();
        group.iter().for_each(|&j| seen[j] = true);
        if group.len() > 1 {
            groups += 1;
            stacked += group.len();
            let names: Vec<_> = (group.iter())
                .map(|&j| zootr_logic::check_names::of(pins[j].hash).unwrap_or("?"))
                .collect();
            println!("{} {}: {}", group.len(), pin.map, names.join(", "));
        }
    }
    println!("{groups} stacks, {stacked} pins of {}", pins.len());
    Ok(())
}

/// `probe map-load`: the app's map load (`Maps` in the app), stage by stage.
fn load(romfs: &Romfs) -> Result<()> {
    use std::time::Instant;
    use zootr_derive::map::{sketch, with_plans};
    use zootr_logic::area_volumes::Regions;
    use zootr_seed::map::{art, links, pins};
    let started = Instant::now();
    let mut at = Instant::now();
    let mut lap = |stage: &str, size: Option<usize>| {
        let kb = size.map_or(String::new(), |b| format!("\t{} KB", b / 1024));
        println!(
            "{:>7.0} ms\t{stage}{kb}",
            at.elapsed().as_secs_f64() * 1000.0
        );
        at = Instant::now();
    };
    fn json<T: serde::Serialize>(v: &T) -> Option<usize> {
        serde_json::to_vec(v).map(|v| v.len()).ok()
    }
    let folder = with_plans::baked(romfs)?;
    lap("pictures (baked)", None);
    let names = art::names(&folder)?;
    lap("picture names", None);
    let mut areas = art::areas(romfs)?;
    lap("art areas", None);
    areas.extend(sketch::areas(romfs)?);
    lap("sketch areas", Some(json(&areas).unwrap_or(0)));
    let floors: Vec<_> = (areas.iter())
        .filter(|a| a.pictures[0] == a.pictures[1])
        .map(|a| art::floors(&a.pictures[0], names.iter().map(String::as_str)))
        .collect();
    lap("floors", json(&floors));
    let heights = with_plans::floors(romfs)?;
    lap("heights", None);
    let regions = Regions::all(romfs)?;
    lap("regions", None);
    let links = links::links(romfs, &heights, &regions)?;
    lap("links", json(&links));
    let doors = pins::doors(&links);
    lap("doors", json(&doors));
    let plando = zootr_seed::generate::plando::pins(romfs, &heights)?;
    lap("plando pins", json(&plando));
    let history = zootr_services::history::History::load()?;
    if let Ok(report) = history.installed_report() {
        let seed = pins::pins_on(romfs, &heights, &report.spots)?;
        lap("seed pins", json(&seed));
        let hints = pins::hints(romfs, &heights, &report)?;
        lap("hints", json(&hints));
    }
    // The Dev map's bench seed, shuffled as the app shuffles it.
    let config = zootr_services::config::Config::load()?;
    let book = Arc::new(zootr_logic::rules::Book::load()?);
    lap("bench logic", None);
    let bench =
        zootr_seed::generate::bench(romfs, 1, &config.draft.settings, &config.extras(), &book)?;
    lap("bench shuffle", None);
    let seed = pins::pins_on(romfs, &heights, &bench.spots)?;
    lap("bench pins", json(&seed));
    println!(
        "{:>7.0} ms\ttotal",
        started.elapsed().as_secs_f64() * 1000.0
    );
    // What the app reads instead on a start after the first: its kept copies.
    type Copies = (
        Vec<art::Area>,
        Vec<Vec<art::Floor>>,
        Vec<links::Link>,
        HashMap<String, pins::Floors>,
        HashMap<String, Regions>,
        zootr_seed::generate::plando::PlandoPins,
    );
    let regions: HashMap<&str, &Regions> = regions.iter().map(|(m, r)| (m.get(), r)).collect();
    let copies = serde_json::to_vec(&(&areas, &floors, &links, &heights, &regions, &plando))?;
    let at = Instant::now();
    serde_json::from_slice::<Copies>(&copies)?;
    let ms = at.elapsed().as_secs_f64() * 1000.0;
    println!("{ms:>7.0} ms\tkept copies read\t{} KB", copies.len() / 1024);
    Ok(())
}

fn bench(romfs: &Romfs, seed: u64, name: &str) -> Result<()> {
    let config = zootr_services::config::Config::load()?;
    let book = Arc::new(zootr_logic::rules::Book::load()?);
    let bench =
        zootr_seed::generate::bench(romfs, seed, &config.draft.settings, &config.extras(), &book)?;
    let names: HashMap<u64, &str> = (bench.spots.iter())
        .map(|s| (s.hash, s.chest_name.as_str()))
        .collect();
    let name = name.to_lowercase();
    for s in bench
        .spots
        .iter()
        .filter(|s| s.chest_name.to_lowercase().contains(&name))
    {
        println!("{}\t{}\t{}", s.hash, s.chest_name, s.item_name);
        let round = or_dash(s.round);
        println!(
            "  round {round}, reached {}",
            bench.reached.contains(&s.hash)
        );
        println!("  needs: {}", s.need_words);
        println!("  rule: {}", s.need);
        let Some(o) = bench.opened.iter().find(|o| o.check == s.hash) else {
            continue;
        };
        for (by, how) in &o.by {
            let by = match by {
                zootr_logic::logic::opened::Opener::Check(h) => {
                    let item = bench.spots.iter().find(|s| s.hash == *h);
                    let item = item.map_or("?", |s| s.item_name.as_str());
                    format!("{} ({item})", names.get(h).unwrap_or(&"?"))
                }
                other => format!("{other:?}"),
            };
            println!("  opened by {by} {how:?}");
        }
    }
    // Each card's Needs, as the Dev map's card reads it: the way in, then
    // the check's own rule.
    let gd = zootr_game::gamedata::GameData::load(romfs)?;
    let standing =
        zootr_seed::standing::Standing::dealt(romfs, &book, &bench.new_game, &bench.spots, &gd)?;
    for s in bench
        .spots
        .iter()
        .filter(|s| s.chest_name.to_lowercase().contains(&name))
    {
        println!("{}\t{} card:", s.hash, s.chest_name);
        for step in standing.details(s.hash).steps {
            let at = match (&step.from, &step.to) {
                (Some(f), Some(t)) => format!("{f} > {t}: "),
                (None, Some(t)) => format!("{t}: "),
                _ => String::new(),
            };
            println!("  {at}{}", step.words);
        }
    }
    Ok(())
}

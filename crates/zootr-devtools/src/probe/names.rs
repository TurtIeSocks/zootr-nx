//! `probe names`: draft names for one area's checks, as `[[check]]`
//! entries to edit into its place's `checks.toml`, where each check's name
//! is written once.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use zootr_ap::names::{item, locations};
use zootr_game::known::actor;
use zootr_game::placed;
use zootr_ids::areas::area;
use zootr_logic::check_names::prefixes;
use zootr_logic::rules::{Book, rooms::folder};
use zootr_seed::generate::Spot;
use zootr_seed::places;

/// Prints `want`'s checks by room, then west to east, then north to south.
pub(super) fn draft(romfs: &Romfs, want: &str) -> Result<()> {
    let prefix = (prefixes(want)
        .with_context(|| format!("no prefix for {want}"))?
        .iter())
    .map(|p| format!("\"{p} \""))
    .collect::<Vec<_>>()
    .join(" or ");
    let checks = zootr_ap::export::checks(romfs)?;
    let current = locations(romfs, &checks)?;
    let mine: Vec<_> = (checks.iter())
        .filter(|c| area(&c.area).is_ok_and(|a| a == want))
        .collect();
    ensure!(!mine.is_empty(), "no checks in {want}");
    let spots: Vec<Spot> = (mine.iter())
        .map(|c| Spot {
            hash: c.hash,
            area: c.area.clone(),
            ..Default::default()
        })
        .collect();
    let stand = places::stand(romfs, &spots)?;
    let mut rows: Vec<_> = mine.iter().map(|c| (stand.get(&c.hash), *c)).collect();
    let key = |at: Option<&(i32, [f32; 3])>| at.map(|(room, p)| (*room, p[0], p[2]));
    rows.sort_by(|a, b| {
        let (a, b) = (key(a.0), key(b.0));
        // Unplaced checks (gifts) last.
        (a.is_none().cmp(&b.is_none())).then(a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal))
    });
    println!("# {want}: names start with {prefix}. Rename each entry, keep its hash.");
    let book = Book::load()?;
    let room_name = |area: &str, room: u32| {
        let folder = folder(area);
        (book.rooms.iter())
            .find(|r| r.folder == folder && r.file.room == room)
            .map(|r| r.file.name.clone())
    };
    let mut landmarks: HashMap<String, Vec<(String, [f32; 3])>> = HashMap::new();
    for (at, c) in rows {
        println!();
        if let Some(rule) = Book::name(c.hash) {
            println!("# rule: {rule}");
        }
        for line in Book::comment(c.hash) {
            println!("{line}");
        }
        let held = item(&c.item, false).unwrap_or(&c.item);
        match at {
            Some((room, [x, y, z])) => {
                let named = u32::try_from(*room)
                    .ok()
                    .and_then(|r| room_name(&c.area, r));
                let named = named.map(|n| format!(" ({n})")).unwrap_or_default();
                println!("# room {room}{named}, at {x:.0} {y:.0} {z:.0}, held {held}");
                let map = placed::map_of(&c.file).to_owned();
                if !landmarks.contains_key(&map) {
                    landmarks.insert(map.clone(), arrivals(romfs, &map)?);
                }
                let near = nearest(&landmarks[&map], [*x, *y, *z]);
                println!("# {} in {map}, near {near}", c.holder);
            }
            None => println!("# not placed ({}), held {held}", c.holder),
        }
        println!(
            "[[check]]\nhash = {}\nname = {:?}",
            c.hash, current[&c.hash]
        );
    }
    Ok(())
}

/// Each arrival point in `map` (a scene exit's landing), by name.
fn arrivals(romfs: &Romfs, map: &str) -> Result<Vec<(String, [f32; 3])>> {
    Ok(placed::placements_in(romfs, map)?
        .into_iter()
        .filter(|p| p.name == **actor::START_POS)
        .filter_map(|p| Some((p.label?, p.pose.at)))
        .collect())
}

/// The two arrival points nearest `at`, with their distance in m: a
/// landmark for a check with no room name.
fn nearest(spots: &[(String, [f32; 3])], at: [f32; 3]) -> String {
    let mut by: Vec<_> = spots.iter().map(|(n, p)| (dist(*p, at), n)).collect();
    by.sort_by(|a, b| a.0.total_cmp(&b.0));
    let two: Vec<String> = (by.iter().take(2))
        .map(|(d, n)| format!("{n} ({d:.0} m)"))
        .collect();
    if two.is_empty() {
        "no arrival point".into()
    } else {
        two.join(", ")
    }
}

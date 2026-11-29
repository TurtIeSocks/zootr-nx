//! `zootr probe map`, `map-fit`, `map-off` and `map-here`: a map's floor
//! plan, which capture camera took its pause-map picture, what no picture
//! shows, and what Follow shows.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::warp;

pub(super) fn map(romfs: &Romfs, game: &Path, map: &str) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string(&crate::map::plan::plan(romfs, game, map)?)?
    );
    Ok(())
}

pub(super) fn fit(
    romfs: &Romfs,
    game: &Path,
    only: Option<&str>,
    out: Option<&Path>,
) -> Result<()> {
    use crate::map::{art, fit};
    for area in art::areas(romfs, game)? {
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
                .find_map(|n| art::picture(romfs, game, n).transpose())
                .transpose()?
            else {
                println!("{} {map}: no picture", area.name);
                continue;
            };
            let placed = warp::placements_in(romfs, map)?;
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
                    crate::sprites::png(&pic)?,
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
pub(super) fn here(romfs: &Romfs, game: &Path, map: &str, room: Option<i32>, y: f32) -> Result<()> {
    let floors = crate::map::pins::floors(romfs, game)?;
    let (map, floor) = crate::map::pins::followed(&floors, map, room, y);
    println!("{map} {}", floor.as_deref().unwrap_or("-"));
    Ok(())
}

/// Each map holding dealt checks that no pause map picture shows, with how
/// many and which: those off every picture's edge, and those with no picture at all.
pub(super) fn off(romfs: &Romfs, game: &Path) -> Result<()> {
    use crate::map::{art, pins, sketch};
    let mut areas = art::areas(romfs, game)?;
    areas.extend(sketch::areas(romfs, game)?);
    let mut off: std::collections::BTreeMap<String, Vec<&str>> = Default::default();
    for pin in pins::pins(romfs, game, &pins::every_check(romfs)?)? {
        let shown = areas.iter().any(|a| {
            a.maps.contains(&Some(pin.map.clone()))
                && (a.pictures[0] == a.pictures[1]
                    || a.frame.is_some_and(|[l, t, w, d]| {
                        (l..=l + w).contains(&pin.at[0]) && (t..=t + d).contains(&pin.at[2])
                    }))
        });
        if !shown {
            let name = crate::check_names::of(pin.hash).unwrap_or("?");
            off.entry(pin.map).or_default().push(name);
        }
    }
    for (map, names) in off {
        println!("{:4} {map}: {}", names.len(), names.join(", "));
    }
    // The checks no map places at all: gifts given in a flow, shop sales.
    let new_game = crate::settings::NewGame::from_settings(&crate::ledger::every_shuffle(), &[])?;
    let dealt = crate::checks::dealt(romfs, &new_game)?;
    let pinned: std::collections::HashSet<u64> =
        (pins::pins(romfs, game, &pins::every_check(romfs)?)?)
            .into_iter()
            .map(|p| p.hash)
            .collect();
    let unpinned: Vec<_> = dealt.iter().filter(|c| !pinned.contains(&c.hash)).collect();
    println!("no pin: {}", unpinned.len());
    for c in unpinned {
        let name = crate::check_names::of(c.hash).unwrap_or("?");
        println!("  {:<22} {:<28} {:<40} {}", c.area, c.holder, name, c.file);
    }
    println!("pictures: {}", art::baked(romfs, game)?.display());
    Ok(())
}

pub(super) fn regions(romfs: &Romfs, map: &str) -> Result<()> {
    let all = crate::map::regions::Regions::all(romfs)?;
    let Some(regions) = all.get(map) else {
        println!("{map} holds one area");
        return Ok(());
    };
    for (name, size) in regions.sizes() {
        println!("{name} {size:.0} m2");
    }
    for c in &regions.crossings {
        println!(
            "{} -> {} at {:.1},{:.1},{:.1}",
            c.from, c.to, c.at[0], c.at[1], c.at[2]
        );
    }
    Ok(())
}

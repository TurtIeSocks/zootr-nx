//! Skeletal poses and the model shapes they move: what a shelf pose does to
//! an item, and how low the item then reaches.

use std::path::Path;

use anyhow::{Result, bail};
use ounce_formats::Base;
use ounce_formats::vec3;
use ounce_romfs::Romfs;

use super::unpacked;
use zootr_content::heights::{self, Hull, Kind, UPRIGHT};

pub(super) fn poses(
    romfs: &Romfs,
    game: &Path,
    path: &str,
    frames_of: Option<&str>,
    only: Option<&str>,
) -> Result<()> {
    unpacked(romfs, game, path, |path, data, _| {
        println!("{path}");
        let names = ounce_formats::animation_names(data);
        for anim in names.iter().filter(|a| only.is_none_or(|o| a.contains(o))) {
            let bones = ounce_formats::bases(data, anim)?.unwrap_or_default();
            println!("  {anim}");
            if let Some(piece) = frames_of {
                for (bone, _) in bones.iter().filter(|(b, _)| b.contains(piece)) {
                    let frames = ounce_formats::fska::frames(data, anim, bone)?.unwrap_or_default();
                    println!("    {bone}");
                    for (i, f) in frames.iter().enumerate() {
                        println!("      {i} R{:?} T{:?}", f.rotate, f.translate);
                    }
                }
                continue;
            }
            for (bone, b) in bones.iter().filter(|(_, b)| *b != Default::default()) {
                println!(
                    "    {bone} S{:?} R{:?} T{:?}",
                    b.scale, b.rotate, b.translate
                );
                // A bone its curves move: how far each value ranges.
                let frames = match ounce_formats::fska::frames(data, anim, bone) {
                    Ok(f) => f.unwrap_or_default(),
                    Err(e) => {
                        println!("      curves unread: {e}");
                        continue;
                    }
                };
                if frames.len() > 1 {
                    let range = |get: &dyn Fn(&Base) -> [f32; 3]| {
                        let (lo, hi) = vec3::bounds(frames.iter().map(get));
                        format!("{lo:.3?}..{hi:.3?}")
                    };
                    println!(
                        "      {} frames  R {}  T {}",
                        frames.len(),
                        range(&|f| f.rotate.map_or([0.0; 3], |r| [r[0], r[1], r[2]])),
                        range(&|f| f.translate.unwrap_or_default()),
                    );
                }
            }
        }
        Ok(())
    })
}

pub(super) fn bones(romfs: &Romfs, game: &Path, path: &str) -> Result<()> {
    unpacked(romfs, game, path, |path, data, _| {
        let Ok(skel) = ounce_formats::skeleton(data) else {
            return Ok(());
        };
        println!("{path}");
        let shapes = ounce_formats::shapes_of(data)?;
        for (b, name) in skel.names.iter().enumerate() {
            let parent = skel.parents[b].map_or("-", |p| skel.names[p].as_str());
            let part = &skel.parts[b];
            let turn = ounce_formats::angles(&part.turn);
            println!(
                "  {b} {name} under {parent} S{:.3?} R{turn:.3?} T{:.3?}",
                part.scale, part.translate
            );
            let matrices = (skel.matrices.iter().enumerate())
                .filter(|&(_, &m)| m == b)
                .map(|(m, _)| format!("{m} {}", if m < skel.smooth { "smooth" } else { "rigid" }));
            let matrices: Vec<String> = matrices.collect();
            if !matrices.is_empty() {
                println!("    matrices {}", matrices.join(", "));
            }
            let own = shapes.iter().filter(|s| s.skin == 0 && s.bone == b);
            let own: Vec<&str> = own.map(|s| s.name.as_str()).collect();
            if !own.is_empty() {
                println!("    shapes {}", own.join(" "));
            }
        }
        Ok(())
    })
}

pub(super) fn bounds(romfs: &Romfs, game: &Path, path: &str, pose: Option<&[f32]>) -> Result<()> {
    // The five numbers `--pose` takes.
    let pose = match pose {
        Some(&[x, y, z, scale, lift]) => {
            Some(heights::frame([scale; 3], [x, y, z], [0.0, lift, 0.0]))
        }
        Some(more) => bail!("--pose takes five numbers, once: {} given", more.len()),
        None => None,
    };
    unpacked(romfs, game, path, |path, data, _| {
        println!("{path}");
        if path.contains(".bntx") {
            let (top, format) = (
                ounce_formats::top_level(data)?,
                ounce_formats::texture_format(data)?,
            );
            let redraws = ounce_formats::redraws(format);
            println!(
                "  {} {}x{} format {format:#x} redraws {redraws}",
                top.name, top.width, top.height
            );
        }
        for shape in ounce_formats::shape_names(data) {
            let points = ounce_formats::positions(data, &shape)?;
            let (lo, hi) = vec3::bounds(points.iter().copied());
            println!("  {shape} {lo:.3?} {hi:.3?}");
            match ounce_formats::lods(data, &shape) {
                Ok(lods) => {
                    let each = lods
                        .iter()
                        .map(|l| format!("{}v/{}t", l.vertices.len(), l.indices.len() / 3));
                    println!("    lods {}", each.collect::<Vec<_>>().join(" "));
                }
                Err(e) => println!("    lods: {e}"),
            }
            let attributes = ounce_formats::attributes(data, &shape)?;
            let each = attributes.iter().map(|a| {
                let varies = if a.varies { "" } else { " same" };
                format!("{}@{} {:#x}{varies}", a.name, a.offset, a.format)
            });
            println!("    attributes {}", each.collect::<Vec<_>>().join(", "));
            if let Some(pose) = &pose {
                let posed = Hull::posed(Kind::Mesh, &points, &[*pose]);
                println!("    posed lowest {:.3}", posed.lo(&UPRIGHT));
            }
        }
        Ok(())
    })
}

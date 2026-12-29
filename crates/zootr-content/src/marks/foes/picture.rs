//! A flat picture of a marked enemy, to look at before a seed.

use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::{Texture, materials, shapes_of, skinned_lods, top_level, unpack};
use ounce_romfs::Romfs;

use super::look::{BALL, Gold, LOOKS, Look};
use super::piece::{Made, made};
use crate::paint::sample;
use crate::textures;

/// How wide and tall a picture is.
const SIDE: usize = 420;
/// The turns it's seen from: its front, and a little round it.
const TURNS: [f32; 2] = [0.0, 0.9];

/// Each marked enemy, written to `out` as PNG under its model's name.
pub(in crate::marks) fn preview(romfs: &Romfs, out: &Path) -> Result<()> {
    for look in &LOOKS {
        let made = made(romfs, look).with_context(|| format!("marking {}", look.model))?;
        for (k, turn) in TURNS.into_iter().enumerate() {
            let path = out.join(format!("{}-{k}.png", look.model));
            std::fs::write(
                &path,
                crate::pictures::png(&render(romfs, look, &made, turn)?)?,
            )?;
            println!("{}", path.display());
        }
    }
    Ok(())
}

/// `made` seen along `turn`, its nearest triangle at each texel, over grey.
fn render(romfs: &Romfs, look: &Look, made: &Made, turn: f32) -> Result<Texture> {
    let mut rgba = [60u8, 64, 70, 255].repeat(SIDE * SIDE);
    let mut depth = vec![f32::MIN; SIDE * SIDE];
    let (sin, cos) = turn.sin_cos();
    let (low, high) = (look.foot.min(0.0), (look.foot + look.height).max(0.0));
    let scale = SIDE as f32 * 0.85 / (high - low);
    let see = |p: [f32; 3]| {
        [
            SIDE as f32 / 2.0 + (p[0] * cos - p[2] * sin) * scale,
            SIDE as f32 * 0.93 - (p[1] - low) * scale,
            p[0] * sin + p[2] * cos,
        ]
    };
    let mats = materials(&made.model)?;
    for shape in shapes_of(&made.model)? {
        let mat = &mats[shape.material];
        let of = match look.gold {
            Gold::Shine => mat.samplers.iter().position(|s| s == BALL),
            _ => Some(0),
        };
        let Some(name) = of.and_then(|of| mat.textures.get(of)) else {
            continue;
        };
        let painted = made.textures.iter().find(|t| t.0 == *name);
        let data = match painted {
            Some((_, data)) => data.clone(),
            None => match romfs.read(&textures::path(name.as_str())) {
                Ok(data) => data,
                Err(_) => continue,
            },
        };
        let texture = top_level(&data)?;
        let Ok(lods) = skinned_lods(&made.model, &shape.name) else {
            continue;
        };
        for tri in lods[0].indices.chunks(3) {
            let v = [0, 1, 2].map(|k| &lods[0].vertices[tri[k] as usize]);
            let p = v.map(|v| see(v.position));
            let area = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
            };
            let whole = area(p[0], p[1], p[2]);
            if whole.abs() < 1e-6 {
                continue;
            }
            let span = |k: usize| {
                let lo = p.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
                let hi = p.iter().map(|p| p[k]).fold(f32::MIN, f32::max);
                lo.max(0.0) as usize..=hi.clamp(0.0, SIDE as f32 - 1.0) as usize
            };
            let n = unpack(v[0].normal);
            let lit = 0.45 + 0.4 * (n[0] * sin + n[2] * cos).abs() + 0.15 * n[1].max(0.0);
            for y in span(1) {
                for x in span(0) {
                    let q = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
                    let shares = [
                        area(q, p[1], p[2]) / whole,
                        area(p[0], q, p[2]) / whole,
                        area(p[0], p[1], q) / whole,
                    ];
                    let mix = |f: &dyn Fn(usize) -> f32| -> f32 {
                        (0..3).map(|i| shares[i] * f(i)).sum()
                    };
                    let near = mix(&|i| p[i][2]);
                    let at = y * SIDE + x;
                    if shares.iter().any(|b| *b < 0.0) || near <= depth[at] {
                        continue;
                    }
                    depth[at] = near;
                    let [u, w] = [0, 1].map(|k| mix(&|i| v[i].uv[k]).rem_euclid(1.0));
                    let color = sample(&texture, u, w);
                    for k in 0..3 {
                        rgba[4 * at + k] = (color[k] * lit) as u8;
                    }
                }
            }
        }
    }
    Ok(Texture {
        name: String::new(),
        width: SIDE,
        height: SIDE,
        rgba,
    })
}

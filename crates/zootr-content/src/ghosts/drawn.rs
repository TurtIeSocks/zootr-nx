//! A soul's ghost drawn from the front, to look at one without playing: its
//! owner's face in its own colors, and beside it as the ghost glows. The
//! shape is the seed's own. The glow is near the spirit's shader, not it.

use anyhow::Result;
use ounce_formats::Texture;
use ounce_formats::vec3::{bounds, normalized};
use ounce_romfs::Romfs;

use super::ghost::{Corner, Part, standing, texel};
use super::{color, face};
use crate::living::Soul;

/// Behind both pictures.
const BACK: [f32; 3] = [28.0, 30.0, 38.0];

/// What one pixel shows: its own color, and which way it faces.
#[derive(Clone, Copy)]
struct Seen {
    depth: f32,
    own: [f32; 3],
    normal: [f32; 3],
}

/// `soul`'s ghost, each of its two pictures `side` pixels a side.
pub fn drawn(romfs: &Romfs, soul: &Soul, side: usize) -> Result<Texture> {
    let parts = standing(romfs, &face::face(romfs, soul)?)?;
    let seen = front(&parts, side);
    let glow = color(soul.setting).map(f32::from);
    let mut rgba = Vec::with_capacity(side * side * 8);
    for row in seen.chunks(side) {
        let own = row.iter().map(|s| s.map_or(BACK, |s| lit(&s)));
        let ghost = row.iter().map(|s| s.map_or(BACK, |s| glowing(&s, glow)));
        for c in own.chain(ghost) {
            rgba.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
            rgba.push(255);
        }
    }
    Ok(Texture {
        name: soul.item.word().to_owned(),
        width: side * 2,
        height: side,
        rgba,
    })
}

/// Its own color under a plain light from the front.
fn lit(seen: &Seen) -> [f32; 3] {
    let light = 0.55 + 0.45 * seen.normal[2].max(0.0);
    seen.own.map(|v| v * light)
}

/// How it glows: lighter where the face is light, and at its rim.
fn glowing(seen: &Seen, glow: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = seen.own;
    let luma = (r * 0.3 + g * 0.59 + b * 0.11) / 255.0;
    let rim = (1.0 - seen.normal[2].abs()).powi(3) * 0.35;
    glow.map(|v| v * (0.12 + luma * 1.05 + rim))
}

/// What a camera before `parts` sees in each pixel, `side` a side, a row at
/// a time from the top.
fn front(parts: &[Part], side: usize) -> Vec<Option<Seen>> {
    let corners = parts.iter().flat_map(|p| p.tris.iter().flatten());
    let (lo, hi) = bounds(corners.map(|c| c.at));
    let size = side as f32;
    let by = size * 0.92 / (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let at = |c: &Corner| {
        [
            size / 2.0 + (c.at[0] - (lo[0] + hi[0]) / 2.0) * by,
            size / 2.0 - (c.at[1] - (lo[1] + hi[1]) / 2.0) * by,
        ]
    };
    let mut out: Vec<Option<Seen>> = vec![None; side * side];
    for part in parts {
        for tri in &part.tris {
            let on = tri.each_ref().map(at);
            for (pixel, share) in covered(on, side) {
                let mix = |of: fn(&Corner) -> [f32; 3]| {
                    [0, 1, 2].map(|k| (0..3).map(|i| of(&tri[i])[k] * share[i]).sum::<f32>())
                };
                let depth = mix(|c| c.at)[2];
                if out[pixel].is_some_and(|s| s.depth >= depth) {
                    continue;
                }
                let uv = [0, 1].map(|k| (0..3).map(|i| tri[i].uv[k] * share[i]).sum::<f32>());
                let [r, g, b, _] = texel(&part.picture, uv);
                let normal = normalized(mix(|c| c.normal));
                let own = [r, g, b];
                out[pixel] = Some(Seen { depth, own, normal });
            }
        }
    }
    out
}

/// The pixels the triangle `on` covers, each with how much of each corner
/// it is.
fn covered(on: [[f32; 2]; 3], side: usize) -> impl Iterator<Item = (usize, [f32; 3])> {
    let edge = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    let area = edge(on[0], on[1], on[2]);
    let span = move |k: usize| {
        let all = on.map(|c| c[k]);
        let lo = all.iter().copied().fold(f32::MAX, f32::min).max(0.0) as usize;
        let hi = all.iter().copied().fold(0.0, f32::max).ceil() as usize;
        lo..hi.min(side)
    };
    let pixels = span(1).flat_map(move |y| span(0).map(move |x| (x, y)));
    pixels.filter_map(move |(x, y)| {
        let p = [x as f32 + 0.5, y as f32 + 0.5];
        let share = [
            edge(on[1], on[2], p) / area,
            edge(on[2], on[0], p) / area,
            edge(on[0], on[1], p) / area,
        ];
        // A flat triangle's shares are no numbers.
        share
            .iter()
            .all(|s| *s >= 0.0)
            .then_some((y * side + x, share))
    })
}

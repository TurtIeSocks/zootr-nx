//! The Triforce piece's model: the top triangle of the Temple of Time's
//! relief, made a gold prism and stood in the Light Medallion's place.

use anyhow::{Context, Result};
use ounce_formats::{
    SkinnedLod, SkinnedVertex, Texture, hide_shape, pack, replace_mesh_skinned, skinned_lods,
    unpack,
};

use super::look::{BASE, GLASS};
use crate::paint::sample;

/// The piece's height, thickness and rounded edge, as shares of the
/// medallion's height.
const HEIGHT: f32 = 0.8;
const DEPTH: f32 = 0.24;
const BEVEL: f32 = 0.05;
/// How many steps round the edge from a face to a side.
const STEPS: usize = 4;
/// How far a face's normals lean out at its corners, so it shades as a
/// shallow dome. A truly flat one mirrors a single spot of the room, black
/// in a dark one, where this sweeps a highlight across as it spins.
const DOME: f32 = 0.35;
/// The relief's top triangle in its albedo, top corner first, then left
/// and right as it faces the viewer.
pub(crate) const RELIEF_UVS: [[f32; 2]; 3] = [[0.3358, 0.0052], [0.0412, 0.4962], [0.6304, 0.4962]];
/// How far each corner's UV is drawn toward the middle, off the gray
/// around the gold.
const INSET: f32 = 0.9;

/// The medallion's model `host` with the piece in its base's place and its
/// glass hidden.
pub(super) fn mesh(host: &[u8]) -> Result<Vec<u8>> {
    let own = skinned_lods(host, BASE)?;
    let first = own.first().and_then(|l| l.vertices.first());
    let first = first.context("no medallion")?;
    let (lo, hi) = (own[0].vertices.iter())
        .map(|v| v.position[1])
        .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    let height = (hi - lo) * HEIGHT;
    let mid = (lo + hi) / 2.0;
    let lod = prism(height, mid, unpack(first.normal)[3], &first.skin);
    let mut data = replace_mesh_skinned(host, BASE, &vec![lod; own.len()])?;
    for glass in GLASS {
        hide_shape(&mut data, glass)?;
    }
    Ok(data)
}

/// An upright equilateral triangle `height` tall, centred at `mid`, made a
/// prism with rounded edges. Each face and each side has corners of its
/// own, so the sides meet in a crisp line.
pub(crate) fn prism(height: f32, mid: f32, normal_w: f32, skin: &[(String, f32)]) -> SkinnedLod {
    let share = height / HEIGHT;
    let (z, bevel) = (share * DEPTH / 2.0, share * BEVEL);
    // About the triangle's own middle, a third of the way up.
    let (inner, half) = (height / 3.0, height / 3f32.sqrt());
    let corners = [[0.0, 2.0 * inner], [-half, -inner], [half, -inner]];
    let centre = [0, 1].map(|k| RELIEF_UVS.iter().map(|uv| uv[k]).sum::<f32>() / 3.0);
    let mut lod = SkinnedLod::default();
    // Corner `i`, drawn `inset` in from the sides, at depth `z`.
    let mut vertex = |i: usize, inset: f32, z: f32, normal: [f32; 3], tangent: [f32; 3]| {
        let scale = 1.0 - inset / inner;
        let [x, y] = corners[i].map(|c| c * scale);
        let length = normal.iter().map(|n| n * n).sum::<f32>().sqrt();
        let [nx, ny, nz] = normal.map(|n| n / length);
        lod.vertices.push(SkinnedVertex {
            position: [x, mid - height / 2.0 + inner + y, z],
            uv: [0, 1].map(|k| centre[k] + (RELIEF_UVS[i][k] - centre[k]) * INSET * scale),
            normal: pack([nx, ny, nz, normal_w]),
            tangent: pack([tangent[0], tangent[1], tangent[2], 1.0]),
            skin: skin.to_vec(),
        });
        (lod.vertices.len() - 1) as u16
    };
    let mut tris = Vec::new();
    // The front faces +z, wound top, left, right; the back the other way.
    for side in [1.0f32, -1.0] {
        let [a, b, c] = [0, 1, 2].map(|i| {
            let out = corners[i].map(|c| c / (2.0 * inner) * DOME);
            let normal = [out[0], out[1], side];
            vertex(i, bevel, side * z, normal, [side, 0.0, 0.0])
        });
        tris.push(match side > 0.0 {
            true => [a, b, c],
            false => [a, c, b],
        });
    }
    // The edge from the back face round to the front, by angle: a quarter
    // turn, the flat side, a quarter turn.
    let quarter = |i: usize| i as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
    let back = (0..=STEPS).rev().map(|i| (-1.0, quarter(i)));
    let round: Vec<(f32, f32)> = back.chain((0..=STEPS).map(|i| (1.0, quarter(i)))).collect();
    // Each side from corner a to b, going round as the front winds.
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        let (dx, dy) = (corners[b][0] - corners[a][0], corners[b][1] - corners[a][1]);
        let length = dx.hypot(dy);
        let along = [dx / length, dy / length, 0.0];
        let rows: Vec<[u16; 2]> = (round.iter())
            .map(|&(side, angle)| {
                let (sin, cos) = angle.sin_cos();
                let normal = [along[1] * cos, -along[0] * cos, side * sin];
                let depth = side * (z - bevel * (1.0 - sin));
                [a, b].map(|i| vertex(i, bevel * (1.0 - cos), depth, normal, along))
            })
            .collect();
        for row in rows.windows(2) {
            let ([a_back, b_back], [a_front, b_front]) = (row[0], row[1]);
            tris.extend([[a_front, b_back, b_front], [a_front, a_back, b_back]]);
        }
    }
    lod.indices = tris.into_iter().flatten().collect();
    lod
}

/// The relief's albedo `relief` drawn at `width` by `height`, the same UVs.
pub(super) fn albedo(relief: &Texture, width: usize, height: usize) -> Vec<u8> {
    let mut rgba = vec![0; width * height * 4];
    for (i, px) in rgba.chunks_mut(4).enumerate() {
        let u = ((i % width) as f32 + 0.5) / width as f32;
        let v = ((i / width) as f32 + 0.5) / height as f32;
        let texel = sample(relief, u, v).map(|c| c.round().clamp(0.0, 255.0) as u8);
        px.copy_from_slice(&[texel[0], texel[1], texel[2], 255]);
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normal(lod: &SkinnedLod, tri: &[u16]) -> [f32; 3] {
        let p = |i: u16| lod.vertices[i as usize].position;
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        let (u, v) = (
            [0, 1, 2].map(|k| b[k] - a[k]),
            [0, 1, 2].map(|k| c[k] - a[k]),
        );
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    }

    /// Every triangle winds to face the way its corners' normals say, so
    /// none is culled from the front.
    #[test]
    fn the_prism_faces_out_on_every_side() {
        let lod = prism(HEIGHT, 0.0, 1.0, &[]);
        for tri in lod.indices.chunks(3) {
            let wound = normal(&lod, tri);
            for &corner in tri {
                let said = unpack(lod.vertices[corner as usize].normal);
                let dot: f32 = (0..3).map(|k| said[k] * wound[k]).sum();
                assert!(dot > 0.0, "{tri:?} winds against {said:?}");
            }
        }
    }

    #[test]
    fn the_prism_is_as_tall_and_as_thick_as_asked() {
        let lod = prism(HEIGHT, 0.0, 1.0, &[]);
        let spans = |k: usize| {
            let along = lod.vertices.iter().map(|v| v.position[k]);
            along.fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p), h.max(p)))
        };
        for (k, size) in [(1, HEIGHT), (2, DEPTH)] {
            let (lo, hi) = spans(k);
            assert!((lo + size / 2.0).abs() < 1e-6 && (hi - size / 2.0).abs() < 1e-6);
        }
    }

    #[test]
    fn the_piece_takes_the_medallions_place() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let host = romfs
            .read(&crate::paths::model_path(super::super::piece::SHOWS))
            .unwrap();
        let built = mesh(&host).unwrap();
        let lods = skinned_lods(&built, BASE).unwrap();
        let ours = prism(1.0, 0.0, 1.0, &[]).vertices.len();
        assert!(lods.iter().all(|l| l.vertices.len() == ours));
    }
}

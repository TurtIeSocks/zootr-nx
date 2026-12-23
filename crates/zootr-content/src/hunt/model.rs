//! The Triforce piece's model: the top triangle of the Temple of Time's
//! relief, made a gold prism and stood in the Light Medallion's place.

use anyhow::{Context, Result};
use ounce_formats::{
    SkinnedLod, SkinnedVertex, Texture, hide_shape, pack, replace_mesh_skinned, skinned_lods,
    unpack,
};

use super::look::{BASE, GLASS};
use crate::marks::paint::sample;

/// The piece's height and thickness, as shares of the medallion's height.
const HEIGHT: f32 = 0.8;
const DEPTH: f32 = 0.12;
/// The relief's top triangle in its albedo, top corner first, then left
/// and right as it faces the viewer.
const RELIEF_UVS: [[f32; 2]; 3] = [[0.3358, 0.0052], [0.0412, 0.4962], [0.6304, 0.4962]];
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
        data = hide_shape(&data, glass)?;
    }
    Ok(data)
}

/// An upright equilateral triangle `height` tall, centred at `mid`, made a
/// prism: its two faces and three sides, each with its own corners so it
/// shades flat.
fn prism(height: f32, mid: f32, normal_w: f32, skin: &[(String, f32)]) -> SkinnedLod {
    let half = height / 3f32.sqrt();
    let corners = [
        [0.0, mid + height / 2.0],
        [-half, mid - height / 2.0],
        [half, mid - height / 2.0],
    ];
    let z = height / HEIGHT * DEPTH / 2.0;
    let centre = RELIEF_UVS
        .iter()
        .fold([0.0; 2], |c, uv| [c[0] + uv[0] / 3.0, c[1] + uv[1] / 3.0]);
    let uvs = RELIEF_UVS.map(|uv| [0, 1].map(|k| centre[k] + (uv[k] - centre[k]) * INSET));
    let mut lod = SkinnedLod::default();
    let mut vertex = |p: [f32; 2], z: f32, uv: [f32; 2], normal: [f32; 3], tangent: [f32; 3]| {
        lod.vertices.push(SkinnedVertex {
            position: [p[0], p[1], z],
            uv,
            normal: pack([normal[0], normal[1], normal[2], normal_w]),
            tangent: pack([tangent[0], tangent[1], tangent[2], 1.0]),
            skin: skin.to_vec(),
        });
        (lod.vertices.len() - 1) as u16
    };
    let mut tris = Vec::new();
    // The front faces +z, wound top, left, right; the back the other way.
    for side in [1.0f32, -1.0] {
        let at: Vec<u16> = (0..3)
            .map(|i| {
                vertex(
                    corners[i],
                    side * z,
                    uvs[i],
                    [0.0, 0.0, side],
                    [side, 0.0, 0.0],
                )
            })
            .collect();
        tris.push(match side > 0.0 {
            true => [at[0], at[1], at[2]],
            false => [at[0], at[2], at[1]],
        });
    }
    // Each side from corner a to b, going round as the front winds.
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        let (dx, dy) = (corners[b][0] - corners[a][0], corners[b][1] - corners[a][1]);
        let length = dx.hypot(dy);
        let out = [dy / length, -dx / length, 0.0];
        let along = [dx / length, dy / length, 0.0];
        let af = vertex(corners[a], z, uvs[a], out, along);
        let bf = vertex(corners[b], z, uvs[b], out, along);
        let bb = vertex(corners[b], -z, uvs[b], out, along);
        let ab = vertex(corners[a], -z, uvs[a], out, along);
        tris.extend([[af, bb, bf], [af, ab, bb]]);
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
        let lod = prism(0.3, 0.0, 1.0, &[]);
        assert_eq!((lod.vertices.len(), lod.indices.len()), (18, 24));
        for tri in lod.indices.chunks(3) {
            let said = unpack(lod.vertices[tri[0] as usize].normal);
            let wound = normal(&lod, tri);
            let dot: f32 = (0..3).map(|k| said[k] * wound[k]).sum();
            assert!(dot > 0.0, "{tri:?} winds against {said:?}");
        }
        let ys = lod.vertices.iter().map(|v| v.position[1]);
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
        assert!((lo + 0.15).abs() < 1e-6 && (hi - 0.15).abs() < 1e-6);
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
        assert!(lods.iter().all(|l| l.vertices.len() == 18));
    }
}

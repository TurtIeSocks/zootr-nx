//! Winter's plants: frosted as the game frosts its own at Zora's Fountain.
//! A leaf is white at its rim and speckled inside, with some green left, and
//! a blade of grass is dark at its root and pale at its tip.

use std::sync::OnceLock;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlMap, Texture, paths, repaint};
use ounce_romfs::ModBuilder;

use super::leaves::{Kind, LEAF, edit_plants, foliage_layers, is_green, kind, scale, stays};
use super::{Mods, leaves};
use crate::known::{FOLIAGE_PACK, Name, field, texture};
use crate::{made_once, textures};

/// The end of the name of the grass texture that gets the frost. No grass
/// uses it alone, and what does take it is pointed at [`PLAIN_GRASS`].
pub(super) const GRASS: &str = "WitherTurf";
const PLAIN_GRASS: &str = "DefaultTurf";

/// A blade's texture, in its row.
pub(super) const TEX: &str = "Tex";

/// The scale on each kind of blade in a patch of grass, in turn, so they
/// don't all read as one sheet.
const BLADES: [f32; 4] = [0.85, 1.15, 1.0, 1.3];

/// How frost lies on a texture's plants.
struct Rime {
    /// How far in from a leaf's edge the white rim reaches, in texels.
    rim: usize,
    /// How much of a leaf's middle it covers, 0 to 1.
    cover: f32,
    /// How much of its red a texel's green needs, to be leaf and not bark.
    leaf: f32,
}

/// A single leaf fills its picture.
const CLOSE: Rime = Rime {
    rim: 8,
    cover: 0.45,
    leaf: LEAF,
};
/// A twig or a whole plant fills it.
const SMALL: Rime = Rime {
    rim: 3,
    cover: 0.5,
    leaf: LEAF,
};
/// Needles are too thin for a rim.
const NEEDLES: Rime = Rime {
    rim: 0,
    cover: 0.5,
    leaf: leaves::NEEDLE,
};

/// The mean light past which a plant is one the game frosted itself: its own
/// start at 148, and its green ones end at 134.
const PALE: f32 = 140.0;
const WHITE: [f32; 3] = [226.0, 228.0, 226.0];

pub(super) fn write(builder: &mut ModBuilder, mods: &mut Mods) -> Result<()> {
    let layers = leaves::layers(&builder.read(FOLIAGE_PACK)?)?;
    // Frosted grass is a texture and the rows that name it: both or neither.
    let turf = textures::path(texture::FOLIAGE_TURF_ALB);
    let modded = [&turf, FOLIAGE_PACK].map(|file| mods.have(file, file));
    let grass = modded == [false; 2];

    for (name, list) in foliage_layers() {
        let rime = match name {
            _ if name == texture::FOLIAGE_TURF_ALB => continue,
            _ if name == texture::FOLIAGE_SHOOT_LEAF_ALB => &CLOSE,
            _ => &SMALL,
        };
        let names = list.map(|l| layers.get(l).with_context(|| format!("no layers of {l}")));
        let names = names.transpose()?;
        let stay = |layer: usize| names.and_then(|n| n.get(layer)).is_some_and(|n| stays(n));
        draw(builder, mods, name, names, |layer, picture, grain| {
            if !stay(layer) {
                frost(picture, rime, grain);
            }
        })?;
    }
    for name in leaves::PINES {
        draw(builder, mods, name, None, |_, picture, grain| {
            frost(picture, &NEEDLES, grain);
        })?;
    }
    if grass {
        let names = layers.get(leaves::TURF).context("no layers of grass")?;
        let ours = names.iter().position(|n| n.ends_with(GRASS));
        let ours = ours.context("no grass to frost")?;
        draw(
            builder,
            mods,
            texture::FOLIAGE_TURF_ALB,
            Some(names),
            |layer, picture, grain| {
                if layer == ours {
                    blades(picture, grain);
                }
            },
        )?;
    }
    if modded[1] {
        return Ok(());
    }
    edit_plants(builder, |file, root| match kind(file) {
        Some(Kind::Turf) if !grass => Ok(()),
        Some(Kind::Turf) if stays(file) || file.contains("Burnt") => plain_grass(root),
        Some(Kind::Turf) => frosted_grass(root),
        _ if stays(file) => Ok(()),
        Some(Kind::Forest) => leaves::scale_all(root, [1.0, 1.0, 1.05]),
        _ => bare_leaf(root),
    })
}

/// Repaints the texture `name`, each layer by its number and with a speckle
/// of its size, unless a mod has it. `layers` names them, for a `paint` that
/// goes by their names.
fn draw(
    builder: &mut ModBuilder,
    mods: &mut Mods,
    name: &Name,
    layers: Option<&Vec<String>>,
    paint: impl Fn(usize, &mut Texture, &[f32]) + Sync,
) -> Result<()> {
    let path = textures::path(name);
    if mods.have(&path, &path) {
        return Ok(());
    }
    let data = builder.read(&path)?;
    let what = format!("frosted {name} {layers:?}");
    let done = made_once::bytes(builder.romfs(), &what, &[&data], || {
        let speckle = OnceLock::new();
        repaint(&data, |layer, picture| {
            let speckle = speckle.get_or_init(|| grain(picture.width, picture.height));
            paint(layer, picture, speckle);
        })
    });
    builder.write(&path, &done.with_context(|| path.clone())?)
}

/// Frosts a picture's leaves: pale at the edge, speckled inside, some green
/// left. A plant that's pale already stays.
fn frost(picture: &mut Texture, rime: &Rime, grain: &[f32]) {
    let texels = picture.rgba.as_chunks::<4>().0;
    let shown: Vec<bool> = texels.iter().map(|t| t[3] > 100).collect();
    let lit = texels.iter().zip(&shown).filter(|(_, shown)| **shown);
    let mut lights: Vec<f32> = lit.map(|(t, _)| light(t)).collect();
    let count = lights.len() as f32;
    let mean = lights.iter().sum::<f32>() / count;
    if lights.is_empty() || mean > PALE {
        return;
    }
    lights.sort_by(f32::total_cmp);
    let middle = lights[lights.len() / 2];
    let spread = (lights.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / count).sqrt();
    // A picture with nothing cut out has no edge.
    let cut = count < 0.97 * shown.len() as f32;
    let rim = if cut { rime.rim } else { 0 };
    let edge = edges(&shown, picture.width, rim);

    for (i, texel) in picture.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let [r, g, b, _] = *texel;
        if !is_green([r, g, b], rime.leaf) {
            continue;
        }
        let light = light(texel);
        let vein = ((light - middle) / (spread * 2.0).max(12.0)).clamp(-1.0, 1.0);
        let cover = rime.cover + 0.75 * edge[i] + 0.9 * (grain[i] - 0.5) + 0.18 * vein;
        let cover = cover.clamp(0.12, 1.0);
        for (channel, white) in texel.iter_mut().zip(WHITE) {
            let under = (f32::from(*channel) + light) * 0.56 + 38.0;
            *channel = (under * (1.0 - cover) + white * cover) as u8;
        }
    }
}

/// How near each texel is to what's cut out of a picture this wide: 1 at the
/// edge and past it, 0 from `rim` texels in.
fn edges(shown: &[bool], width: usize, rim: usize) -> Vec<f32> {
    let mut edge = vec![if rim == 0 { 0.0 } else { 1.0 }; shown.len()];
    let mut inside = shown.to_vec();
    for _ in 0..rim {
        for (edge, _) in edge.iter_mut().zip(&inside).filter(|(_, inside)| **inside) {
            *edge -= 1.0 / rim as f32;
        }
        let was = inside.clone();
        for (i, inside) in inside.iter_mut().enumerate() {
            let beside = |there: bool, at: usize| there && was.get(at) == Some(&true);
            *inside &= beside(i % width > 0, i.wrapping_sub(1))
                && beside(i % width + 1 < width, i + 1)
                && beside(i >= width, i.wrapping_sub(width))
                && beside(true, i + width);
        }
    }
    edge
}

/// Paints a picture of grass, whose first row is the blades' tips.
fn blades(picture: &mut Texture, grain: &[f32]) {
    let (width, height) = (picture.width, picture.height as f32);
    let texels = picture.rgba.as_chunks_mut::<4>().0;
    let mean = texels.iter().map(|t| f32::from(t[1])).sum::<f32>() / texels.len() as f32;
    for (i, texel) in texels.iter_mut().enumerate() {
        let up = 1.0 - (i / width) as f32 / height + 0.35 * (grain[i] - 0.5);
        let up = up.clamp(0.0, 1.0).powf(1.3);
        let light = 92.0 + 120.0 * up + (f32::from(texel[1]) - mean) * 0.8;
        let tint = [0.90 + 0.09 * up, 1.0, 0.93 + 0.07 * up];
        for (channel, tint) in texel.iter_mut().zip(tint) {
            *channel = (light * tint) as u8;
        }
    }
}

/// A speckle for a picture of this size, 0 to 1 for each texel: noise in
/// spots of 8 texels, 3 and 1.
fn grain(width: usize, height: usize) -> Vec<f32> {
    let spot = |x: usize, y: usize, size: usize| {
        let mixed = (x as u32).wrapping_mul(374_761_393);
        let mixed = mixed.wrapping_add((y as u32).wrapping_mul(668_265_263));
        let mixed = mixed.wrapping_add((size as u32).wrapping_mul(2_246_822_519));
        let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
        ((mixed ^ (mixed >> 16)) & 0xffff) as f32 / 65535.0
    };
    let blend = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let smooth = |x: usize, y: usize, size: usize| {
        let (col, row) = (x / size, y / size);
        let [across, down] = [x, y].map(|v| (v % size) as f32 / size as f32);
        let line = |row| blend(spot(col, row, size), spot(col + 1, row, size), across);
        blend(line(row), line(row + 1), down)
    };
    (0..width * height)
        .map(|i| (i % width, i / width))
        .map(|(x, y)| 0.5 * smooth(x, y, 8) + 0.3 * smooth(x, y, 3) + 0.2 * smooth(x, y, 1))
        .collect()
}

/// Every blade of a kind of grass takes the frosted texture.
fn frosted_grass(root: &mut BymlMap) -> Result<()> {
    for (i, blade) in leaves::rows(root)?.iter_mut().enumerate() {
        let blade = blade.as_mut_map()?;
        name_grass(blade, GRASS)?;
        let k = BLADES[i % BLADES.len()];
        scale(blade, [k, k, k * 1.03])?;
    }
    Ok(())
}

/// A kind of grass that isn't frosted takes the plain texture where it named
/// the frosted one.
fn plain_grass(root: &mut BymlMap) -> Result<()> {
    for blade in leaves::rows(root)? {
        let blade = blade.as_mut_map()?;
        let named = blade.get(TEX).context("grass with no texture")?;
        if paths::stem(named.as_string()?).ends_with(GRASS) {
            name_grass(blade, PLAIN_GRASS)?;
        }
    }
    Ok(())
}

/// Points a blade at the grass texture whose name ends in `end`.
fn name_grass(blade: &mut BymlMap, end: &str) -> Result<()> {
    let named = blade.get_mut(TEX).context("grass with no texture")?;
    let path = named.as_string()?.to_string();
    let stem = paths::stem(&path);
    let first = stem.split('_').next().unwrap_or_default();
    *named = Byml::String(path.replace(stem, &format!("{first}_{end}")).into());
    Ok(())
}

/// Turns off the colors the game lays over a plant's leaves, as they are on
/// the plants it frosted.
fn bare_leaf(root: &mut BymlMap) -> Result<()> {
    for name in [
        field::LEAF_MOD_COLOR_ENABLE,
        field::LEAF_WITHER_COLOR_ENABLE,
    ] {
        if let Some(on) = root.get_mut(name.get()) {
            *on = Byml::Bool(false);
        }
    }
    Ok(())
}

/// How light a color is, 0 to 255.
pub(super) fn light(color: &[u8]) -> f32 {
    f32::from(color[0]) * 0.3 + f32::from(color[1]) * 0.6 + f32::from(color[2]) * 0.1
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 64;
    const RIME: Rime = Rime {
        rim: 8,
        cover: 0.45,
        leaf: 0.92,
    };

    /// A round leaf of `color` on nothing, 28 texels in radius.
    fn leaf(color: [u8; 3]) -> Texture {
        let rgba = (0..SIZE * SIZE).flat_map(|i| {
            let shown = from_middle(i) < 28.0;
            [color[0], color[1], color[2], if shown { 255 } else { 0 }]
        });
        Texture {
            name: String::new(),
            width: SIZE,
            height: SIZE,
            rgba: rgba.collect(),
        }
    }

    fn from_middle(i: usize) -> f32 {
        let [x, y] = [i % SIZE, i / SIZE].map(|v| v as f32 - SIZE as f32 / 2.0);
        x.hypot(y)
    }

    fn frosted(color: [u8; 3]) -> Texture {
        let mut picture = leaf(color);
        frost(&mut picture, &RIME, &grain(SIZE, SIZE));
        picture
    }

    /// The mean of what `of` says of the texels `within` this far from the
    /// middle.
    fn mean(picture: &Texture, within: std::ops::Range<f32>, of: impl Fn(&[u8]) -> f32) -> f32 {
        let texels = picture.rgba.chunks(4).enumerate();
        let picked: Vec<f32> = texels
            .filter(|(i, _)| within.contains(&from_middle(*i)))
            .map(|(_, t)| of(t))
            .collect();
        picked.iter().sum::<f32>() / picked.len() as f32
    }

    #[test]
    fn a_frosted_leaf_is_white_at_its_rim_and_greener_inside() {
        let leaf = frosted([70, 100, 30]);
        let (rim, middle) = (
            mean(&leaf, 25.0..28.0, light),
            mean(&leaf, 0.0..18.0, light),
        );
        assert!(rim > middle + 20.0, "rim {rim}, middle {middle}");
        let green = |t: &[u8]| f32::from(t[1]) - f32::from(t[2]);
        let (rim, middle) = (
            mean(&leaf, 25.0..28.0, green),
            mean(&leaf, 0.0..18.0, green),
        );
        assert!(middle > rim + 8.0, "rim {rim}, middle {middle}");
    }

    #[test]
    fn frost_speckles_a_leaf_of_one_color() {
        let leaf = frosted([70, 100, 30]);
        let texels = leaf.rgba.chunks(4).enumerate();
        let middle = texels.filter(|(i, _)| from_middle(*i) < 18.0);
        let lights: Vec<f32> = middle.map(|(_, t)| light(t)).collect();
        let (low, high) = (lights.iter().copied())
            .fold((255f32, 0f32), |(low, high), l| (low.min(l), high.max(l)));
        assert!(high - low > 30.0, "{low} to {high}");
    }

    #[test]
    fn a_leafs_cutout_stays() {
        let alpha = |t: &Texture| t.rgba.chunks(4).map(|t| t[3]).collect::<Vec<_>>();
        assert_eq!(alpha(&frosted([70, 100, 30])), alpha(&leaf([70, 100, 30])));
    }

    #[test]
    fn bark_and_leaves_already_pale_take_no_frost() {
        for color in [[110, 80, 50], [186, 185, 182]] {
            assert_eq!(frosted(color).rgba, leaf(color).rgba, "{color:?}");
        }
    }

    #[test]
    fn a_blade_is_dark_at_its_root_and_pale_at_its_tip() {
        let mut picture = leaf([91, 74, 30]);
        blades(&mut picture, &grain(SIZE, SIZE));
        let rows: Vec<f32> = (picture.rgba.chunks(SIZE * 4))
            .map(|row| row.chunks(4).map(light).sum::<f32>() / SIZE as f32)
            .collect();
        let quarter = |from: usize| rows[from..from + SIZE / 4].iter().sum::<f32>() / 16.0;
        // The picture's first row is the tip.
        let (tip, middle, root) = (quarter(0), quarter(SIZE * 3 / 8), quarter(SIZE * 3 / 4));
        assert!(
            root + 25.0 < middle && middle + 25.0 < tip,
            "{root} {middle} {tip}"
        );
    }
}

//! Leaves, grass and trees: their textures' greens, and the colors the
//! foliage system lays over them.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap, paths, recolor, repaint};
use ounce_romfs::ModBuilder;
use roead::sarc::Sarc;

use super::{Look, Mods, edit_pack};
use crate::known::{FOLIAGE_PACK, Name, field, texture};
use crate::textures;

/// The foliage's textures, each with the list in its pack that names its
/// layers. The far view's have none.
const FOLIAGE: [(&Name, Option<&str>); 7] = [
    (texture::FOLIAGE_TURF_ALB, Some(TURF)),
    (texture::FOLIAGE_FOREST_ALB, Some("Forest")),
    (texture::FOLIAGE_MOSS_ALB, Some("Moss")),
    (texture::FOLIAGE_SHOOT_LEAF_ALB, Some("ShootLeaf")),
    (texture::FOLIAGE_LOW_TREE_IMPOSTOR_ALB, None),
    (texture::FOLIAGE_SHOOT_LEAF_IMPOSTOR_ALB, None),
    (texture::FOLIAGE_LOW_TREE_SHOOT_LEAF_IMPOSTOR_ALB, None),
];
const TURF: &str = "Turf";

/// The pines, which are models: their needles, and the pictures that stand
/// for them from afar.
pub(super) const PINES: [&Name; 7] = [
    texture::TREE_SPRUCE_LEAF_A_01_ALB,
    texture::TREE_HRL_FIELD_SPRUCE_LEAF_A_01_ALB,
    texture::TREE_LAKE_HRL_SPRUCE_LEAF_A_01_ALB,
    texture::TREE_HRL_CITY_SPRUCE_LEAF_A_01_ALB,
    texture::OBJ_TREE_A_BILLBOARD_01_ALB,
    texture::LAND_HRL_FIELD_TREE_A_03_ALB,
    texture::LAND_LAKE_HRL_TREE_B_01_ALB,
];

/// What the names of plants that stay hold: Death Mountain's, the desert's
/// and the dungeons'. Ice is as it is already.
const STAY: [&str; 6] = [
    "DeathMt",
    "Gerudo",
    "Icy",
    "Inside",
    "ShadowTempl",
    "_Well_",
];

/// How much of a leaf's color a green needs over its red. A leaf can lean to
/// yellow, but a pine's trunk is in one picture with its needles.
const LEAF: f32 = 0.92;
const NEEDLE: f32 = 1.0;

fn stays(name: &str) -> bool {
    STAY.iter().any(|s| name.contains(s))
}

fn is_green([r, g, b]: [u8; 3], over_red: f32) -> bool {
    f32::from(g) >= f32::from(r) * over_red && g >= b
}

/// `color` under snow: pale and a little blue, its light and dark kept.
pub(super) fn snowy([r, g, b]: [u8; 3]) -> [u8; 3] {
    let light = f32::from(r) * 0.3 + f32::from(g) * 0.6 + f32::from(b) * 0.1;
    [0.96, 0.98, 1.02].map(|tint| ((light * 0.55 + 132.6) * tint) as u8)
}

/// `color` in autumn: orange to brown, by how light it was.
pub(super) fn turned([r, g, _]: [u8; 3]) -> [u8; 3] {
    let light = f32::from(r) * 0.4 + f32::from(g) * 0.6;
    [1.35, 0.88, 0.28].map(|tint| (light * tint) as u8)
}

pub(super) fn write(builder: &mut ModBuilder, mods: &mut Mods, look: &Look) -> Result<()> {
    let layers = layers(&builder.read(FOLIAGE_PACK)?)?;
    for (name, list) in FOLIAGE {
        let path = textures::path(name);
        if mods.have(&path, &path) {
            continue;
        }
        let names = list.map(|l| layers.get(l).with_context(|| format!("no layers of {l}")));
        let names = names.transpose()?;
        let grass = list == Some(TURF);
        let turn = |layer: usize, color| {
            let stays = names.is_some_and(|n| n.get(layer).is_some_and(|n| stays(n)));
            // Grass is all blade, some of it dry. The rest has bark too.
            match !stays && (grass || is_green(color, LEAF)) {
                true => (look.leaf)(color),
                false => color,
            }
        };
        let done = recolor(&builder.read(&path)?, turn).with_context(|| path.clone())?;
        builder.write(&path, &done)?;
    }
    for name in PINES.iter().filter(|_| look.pines) {
        let path = textures::path(name);
        if !mods.have(&path, &path) {
            let done = pine(&builder.read(&path)?, look).with_context(|| path.clone())?;
            builder.write(&path, &done)?;
        }
    }
    if mods.have(FOLIAGE_PACK, FOLIAGE_PACK) {
        return Ok(());
    }
    // A marked shrub's leaf type is a copy the seed added: it stays gold.
    let game = builder.romfs().read(FOLIAGE_PACK)?;
    let game = Sarc::new(&game[..])?;
    let ours = |file: &str| kind(file).is_some() && !stays(file) && game.get_data(file).is_some();
    edit_pack(builder, FOLIAGE_PACK, ours, |file, root| match kind(file) {
        Some(Kind::Grass) => scale_grass(root, look.grass_scale),
        _ => color_leaf(root, look.leaf_mod),
    })
}

/// A pine's texture with its needles turned.
fn pine(data: &[u8], look: &Look) -> Result<Vec<u8>> {
    repaint(data, |_, picture| {
        for [r, g, b, _] in picture.rgba.as_chunks_mut::<4>().0 {
            if is_green([*r, *g, *b], NEEDLE) {
                [*r, *g, *b] = (look.leaf)([*r, *g, *b]);
            }
        }
    })
}

/// The names of each foliage texture's layers, by its list's name.
fn layers(pack: &[u8]) -> Result<HashMap<String, Vec<String>>> {
    let mut out = HashMap::new();
    for file in Sarc::new(pack)?.files() {
        let Some(list) = file
            .name()
            .and_then(|n| n.strip_prefix("Foliage/ResTexArray/"))
        else {
            continue;
        };
        let doc = BymlDoc::parse(file.data())?;
        let names = doc.root.as_map()?.get(field::TEX_LIST.get());
        let names = names.context("a texture array with no list")?.as_array()?;
        let names = names
            .iter()
            .map(|n| Ok(paths::stem(n.as_string()?).to_owned()));
        out.insert(paths::stem(list).to_owned(), names.collect::<Result<_>>()?);
    }
    Ok(out)
}

/// What a file of the pack colors.
enum Kind {
    /// Grass and the far trees, by a scale on each texture.
    Grass,
    /// A plant's leaves, by a color laid over them and one for withered ones.
    Leaf,
}

fn kind(file: &str) -> Option<Kind> {
    let folder = file.strip_prefix("Foliage/")?.split('/').next()?;
    match folder {
        "ResTurf" | "ResForest" => Some(Kind::Grass),
        "ResShootLeaf" | "ResShootLeafUndergrowth" => Some(Kind::Leaf),
        _ => None,
    }
}

fn scale_grass(root: &mut BymlMap, rgb: [f32; 3]) -> Result<()> {
    let Some(Byml::Array(list)) = root.get_mut(field::TEX_LIST.get()) else {
        return Ok(());
    };
    for texture in list {
        if let Some(scale) = texture.as_mut_map()?.get_mut(field::COLOR_SCALE.get()) {
            set(scale, rgb)?;
        }
    }
    Ok(())
}

fn color_leaf(root: &mut BymlMap, rgb: [f32; 3]) -> Result<()> {
    for name in [field::LEAF_MOD_COLOR, field::LEAF_WITHER_COLOR] {
        let Some(laid) = root.get_mut(name.get()) else {
            continue;
        };
        if let Some(color) = laid.as_mut_map()?.get_mut(field::COLOR.get()) {
            set(color, rgb)?;
        }
    }
    Ok(())
}

/// `color`'s red, green and blue as `rgb`, its alpha kept.
fn set(color: &mut Byml, rgb: [f32; 3]) -> Result<()> {
    let color = color.as_mut_map()?;
    for (channel, value) in ["R", "G", "B"].into_iter().zip(rgb) {
        color.insert(channel.into(), Byml::Float(value));
    }
    Ok(())
}

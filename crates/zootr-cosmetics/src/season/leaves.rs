//! Leaves, grass and trees: which plants a season changes, and autumn's
//! orange over their textures' greens and the colors the foliage system lays
//! over them. Winter's are in [`super::frost`].

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap, paths, recolor};
use ounce_romfs::ModBuilder;
use roead::sarc::Sarc;

use super::{Mods, edit_pack};
use crate::known::{FOLIAGE_PACK, Name, field, texture};
use crate::{made_once, textures};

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
pub(super) const TURF: &str = "Turf";

/// Autumn's scale on each grass's and far tree's color, and the color it lays
/// over a plant's leaves.
const GRASS_SCALE: [f32; 3] = [1.1, 1.0, 0.8];
const LEAF_COLOR: [f32; 3] = [0.9, 0.46, 0.08];

/// The pines, which are models: their needles, and the pictures that stand
/// for them from afar.
pub const PINES: [&Name; 7] = [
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
pub(super) const LEAF: f32 = 0.92;
pub(super) const NEEDLE: f32 = 1.0;

pub(super) fn stays(name: &str) -> bool {
    STAY.iter().any(|s| name.contains(s))
}

pub(super) fn is_green([r, g, b]: [u8; 3], over_red: f32) -> bool {
    f32::from(g) >= f32::from(r) * over_red && g >= b
}

/// `color` in autumn: orange to brown, by how light it was.
fn turned([r, g, _]: [u8; 3]) -> [u8; 3] {
    let light = f32::from(r) * 0.4 + f32::from(g) * 0.6;
    [1.35, 0.88, 0.28].map(|tint| (light * tint) as u8)
}

/// The foliage's textures, each with the list that names its layers.
pub(super) fn foliage_layers() -> [(&'static Name, Option<&'static str>); 7] {
    FOLIAGE
}

/// Autumn's. The pines stay green.
pub(super) fn write(builder: &mut ModBuilder, mods: &mut Mods) -> Result<()> {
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
                true => turned(color),
                false => color,
            }
        };
        let data = builder.read(&path)?;
        let what = format!("turned {name} {names:?}");
        let done = made_once::bytes(builder.romfs(), &what, &[&data], || recolor(&data, turn));
        let done = done.with_context(|| path.clone())?;
        builder.write(&path, &done)?;
    }
    if mods.have(FOLIAGE_PACK, FOLIAGE_PACK) {
        return Ok(());
    }
    edit_plants(builder, |file, root| match kind(file) {
        _ if stays(file) => Ok(()),
        Some(Kind::Turf | Kind::Forest) => scale_all(root, GRASS_SCALE),
        _ => color_leaf(root, LEAF_COLOR),
    })
}

/// Edits each of the game's own plants in the foliage pack. A marked shrub's
/// leaf type is a copy the seed added: it stays gold.
pub(super) fn edit_plants(
    builder: &mut ModBuilder,
    edit: impl Fn(&str, &mut BymlMap) -> Result<()>,
) -> Result<()> {
    let game = builder.romfs().read(FOLIAGE_PACK)?;
    let game = Sarc::new(&game[..])?;
    let ours = |file: &str| kind(file).is_some() && game.get_data(file).is_some();
    edit_pack(builder, FOLIAGE_PACK, ours, edit)
}

/// The names of each foliage texture's layers, by its list's name.
pub(super) fn layers(pack: &[u8]) -> Result<HashMap<String, Vec<String>>> {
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
pub(super) enum Kind {
    /// Grass, by a texture and a scale for each kind of blade.
    Turf,
    /// The far trees, the same way.
    Forest,
    /// A plant's leaves, by a color laid over them and one for withered ones.
    Leaf,
}

pub(super) fn kind(file: &str) -> Option<Kind> {
    let folder = file.strip_prefix("Foliage/")?.split('/').next()?;
    match folder {
        "ResTurf" => Some(Kind::Turf),
        "ResForest" => Some(Kind::Forest),
        "ResShootLeaf" | "ResShootLeafUndergrowth" => Some(Kind::Leaf),
        _ => None,
    }
}

/// The rows of a grass or a far tree, one for each kind of blade or leaf.
pub(super) fn rows(root: &mut BymlMap) -> Result<&mut Vec<Byml>> {
    let rows = root.get_mut(field::TEX_LIST.get());
    Ok(rows.context("a plant with no textures")?.as_mut_array()?)
}

pub(super) fn scale_all(root: &mut BymlMap, rgb: [f32; 3]) -> Result<()> {
    for row in rows(root)? {
        scale(row.as_mut_map()?, rgb)?;
    }
    Ok(())
}

/// Sets the scale on a row's color, where it has one.
pub(super) fn scale(row: &mut BymlMap, rgb: [f32; 3]) -> Result<()> {
    match row.get_mut(field::COLOR_SCALE.get()) {
        Some(scale) => set(scale, rgb),
        None => Ok(()),
    }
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

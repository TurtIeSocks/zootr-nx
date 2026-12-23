//! The dump's layout textures that are items' icons, and pictures as PNGs.

use anyhow::Result;
use ounce_formats::Texture;

use crate::known::{ItemName, Name, field, item};

/// Layout textures and the grid icon each one is, matched by eye.
pub const LAYOUT_ICONS: [(&Name, &ItemName); 25] = [
    (field::OCARINA_MELODY_ICON_00, item::MELODY_ZELDA_LULLABY),
    (field::OCARINA_MELODY_ICON_01, item::MELODY_EPONA_SONG),
    (field::OCARINA_MELODY_ICON_02, item::MELODY_SARIA_SONG),
    (field::OCARINA_MELODY_ICON_03, item::MELODY_SUN_SONG),
    (field::OCARINA_MELODY_ICON_04, item::MELODY_TIME_SONG),
    (field::OCARINA_MELODY_ICON_05, item::MELODY_STORM_SONG),
    (field::OCARINA_MELODY_ICON_06, item::MELODY_SCARECROW_SONG),
    (field::OCARINA_MELODY_ICON_07, item::MELODY_FOREST_MINUET),
    (field::OCARINA_MELODY_ICON_08, item::MELODY_FIRE_BOLERO),
    (field::OCARINA_MELODY_ICON_09, item::MELODY_WATER_SERENADE),
    (field::OCARINA_MELODY_ICON_10, item::MELODY_SPIRIT_REQUIEM),
    (field::OCARINA_MELODY_ICON_11, item::MELODY_SHADOW_NOCTURNE),
    (field::OCARINA_MELODY_ICON_12, item::MELODY_LIGHT_PRELUDE),
    (field::DATA_FILE_IMPORTANT_ICON_00, item::STONE_FOREST),
    (field::DATA_FILE_IMPORTANT_ICON_01, item::STONE_FIRE),
    (field::DATA_FILE_IMPORTANT_ICON_02, item::STONE_WATER),
    (field::DATA_FILE_IMPORTANT_ICON_03, item::MEDAL_LIGHT),
    (field::DATA_FILE_IMPORTANT_ICON_04, item::MEDAL_FOREST),
    (field::DATA_FILE_IMPORTANT_ICON_05, item::MEDAL_FIRE),
    (field::DATA_FILE_IMPORTANT_ICON_06, item::MEDAL_WATER),
    (field::DATA_FILE_IMPORTANT_ICON_07, item::MEDAL_SPIRIT),
    (field::DATA_FILE_IMPORTANT_ICON_08, item::MEDAL_SHADOW),
    (field::COLLECT_HEART_PIECE_00, item::OBJ_HEART_PIECE),
    (field::HEART_W_00_ASTC4X4, item::OBJ_HEART_CONTAINER),
    // Navi, in the HUD: the dump's only fairy drawn alone.
    (field::HUD_NAVI_ICON_BODY_00, item::OBJ_FAIRY),
];

/// An 8-bit PNG, `width` by `height`, of `samples` laid out as `color`.
pub fn encode(width: u32, height: u32, color: png::ColorType, samples: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(samples)?;
    Ok(out)
}

/// `texture` as a PNG.
pub fn png(texture: &Texture) -> Result<Vec<u8>> {
    let (width, height) = (texture.width as u32, texture.height as u32);
    encode(width, height, png::ColorType::Rgba, &texture.rgba)
}

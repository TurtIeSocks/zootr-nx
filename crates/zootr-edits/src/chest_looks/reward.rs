//! The reward chest, for a Spiritual Stone or a medallion: the boss key
//! chest with its marble pearl, its velvet purple and its jewel violet. The
//! gold stays the game's.

use anyhow::Result;
use ounce_formats::{MATERIAL_COLORS, Texture, repaint, set_material_param, top_level};
use ounce_romfs::Romfs;

use super::{Look, copy, copy_model};
use crate::actors::Added;
use crate::checks::LOOKED;
use crate::known::{ActorName, Name, actor, field, texture};
use crate::paint::Color;
use crate::paths::model_file;
use zootr_game::textures;

/// The chests a reward's copy is made of.
pub(super) const HOSTS: [&ActorName; 2] = [LOOKED[6], LOOKED[7]];
/// Their model: its project's name and its own.
pub(super) const MODEL: &Name = actor::OBJ_T_BOX_A_03.name();

/// The marble's darkest and lightest veins, and the brightness of the
/// game's own.
const PEARL: [Color; 2] = [[164, 148, 138], [255, 252, 246]];
const VEINS: [f32; 2] = [30.0, 120.0];
/// The velvet, at the brightness the game's red has on average.
const VELVET: Color = [92, 38, 150];
const RED: f32 = 61.0;
/// What the light on the chest is colored, at its brightest.
const SHEEN: Color = [140, 132, 124];

/// The jewel's and the velvet's three colors, in linear light, by material.
const TINTS: [(&Name, [[f32; 3]; 3]); 2] = [
    (
        field::MT_JEWELRY,
        [[0.32, 0.03, 1.0], [0.035, 0.0, 0.11], [0.6, 0.49, 0.74]],
    ),
    (
        field::MT_VELVET_A,
        [[0.2, 0.025, 0.6], [0.08, 0.007, 0.26], [1.0; 3]],
    ),
];

type Paint = fn(Color) -> Color;

/// Each texture painted, and how each of its texels is.
const PAINTED: [(&Name, Paint); 2] = [
    (texture::OBJ_T_BOX_A_03_BODY_ALB, body),
    (texture::OBJ_T_BOX_A_03_BODY_EMC, sheen),
];

fn luma([r, g, b]: Color) -> f32 {
    0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)
}

fn scaled(color: Color, by: f32) -> Color {
    color.map(|c| (f32::from(c) * by).min(255.0).round() as u8)
}

/// A texel of the body: the marble is the only blue in it, the velvet the
/// only deep red. The gold is neither.
fn body(texel: Color) -> Color {
    let [r, g, b] = texel;
    if b > r {
        let at = ((luma(texel) - VEINS[0]) / (VEINS[1] - VEINS[0])).clamp(0.0, 1.0);
        let [dark, light] = PEARL.map(|c| c.map(f32::from));
        std::array::from_fn(|i| (dark[i] + (light[i] - dark[i]) * at).round() as u8)
    } else if r / 2 > g.max(b) {
        scaled(VELVET, luma(texel) / RED)
    } else {
        texel
    }
}

/// A texel of the light on it, green and blue in the game.
fn sheen(texel: Color) -> Color {
    let brightest = texel.into_iter().max().unwrap_or(0);
    scaled(SHEEN, f32::from(brightest) / 255.0)
}

/// `texture` with each texel as `paint` makes it.
fn painted(texture: &mut Texture, paint: Paint) {
    for texel in texture.rgba.as_chunks_mut::<4>().0 {
        let [r, g, b, _] = *texel;
        texel[..3].copy_from_slice(&paint([r, g, b]));
    }
}

/// The painted textures and the model that shows them.
pub(super) fn files(romfs: &Romfs) -> Result<Vec<Added>> {
    let mut files = Vec::new();
    for (of, paint) in PAINTED {
        let (name, like) = (copy(of, Look::Reward)?, textures::path(of));
        let data = ounce_formats::rename(&romfs.read(&like)?, of, &name)?;
        let data = repaint(&data, |_, texture| painted(texture, paint))?;
        files.push(Added::file(textures::path(&name), &like, data));
    }
    let like = model_file(MODEL, MODEL);
    let shown = PAINTED.map(|(of, _)| of);
    let mut model = copy_model(&romfs.read(&like)?, MODEL, MODEL, &shown, Look::Reward)?;
    for (material, tints) in TINTS {
        for (hash, [r, g, b]) in MATERIAL_COLORS.into_iter().zip(tints) {
            model = set_material_param(&model, material, hash, [r, g, b, 1.0])?;
        }
    }
    let name = copy(MODEL, Look::Reward)?;
    files.push(Added::file(model_file(&name, &name), &like, model));
    Ok(files)
}

/// Each painted texture, for `probe chests`.
pub(super) fn pictures(romfs: &Romfs) -> Result<Vec<(String, Texture)>> {
    let picture = |(of, paint): (&Name, Paint)| {
        let mut texture = top_level(&romfs.read(&textures::path(of))?)?;
        painted(&mut texture, paint);
        Ok((copy(of, Look::Reward)?, texture))
    };
    PAINTED.into_iter().map(picture).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marble_and_velvet_change_and_the_gold_and_jewel_stay() {
        let (gold, jewel) = ([218, 170, 75], [212, 37, 112]);
        assert_eq!([gold, jewel].map(body), [gold, jewel]);
        let [r, g, b] = body([28, 60, 82]);
        assert!(r > g && g > b && b > 130, "a dark vein is warm and pale");
        assert_eq!(body([90, 175, 205]), PEARL[1]);
        let [r, g, b] = body([118, 36, 42]);
        assert!(b > r && r > g, "the velvet is purple");
    }

    #[test]
    fn the_chests_model_has_each_material_tinted_and_texture_painted() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let model = romfs.read(&model_file(MODEL, MODEL)).unwrap();
        let materials = ounce_formats::materials(&model).unwrap();
        for (tinted, _) in TINTS {
            let found = materials.iter().find(|m| m.name == tinted.get());
            let params = &found.unwrap_or_else(|| panic!("no {tinted}")).params;
            for color in MATERIAL_COLORS {
                assert!(params.iter().any(|(h, _)| *h == color), "{tinted}");
            }
        }
        for (painted, _) in PAINTED {
            let shown = |t: &String| t == painted.get();
            assert!(materials.iter().any(|m| m.textures.iter().any(shown)));
        }
    }

    #[test]
    fn the_sheen_keeps_its_shape_and_loses_its_color() {
        assert_eq!(sheen([0, 0, 0]), [0, 0, 0]);
        assert_eq!(sheen([0, 255, 200]), SHEEN);
        assert!(sheen([0, 90, 20])[0] < sheen([0, 200, 20])[0]);
    }
}

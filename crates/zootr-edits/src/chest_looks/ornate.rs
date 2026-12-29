//! The boss key chest in other colors: the reward chest, for a Spiritual
//! Stone or a medallion, in pearl with purple velvet and a violet jewel, and
//! the boss souls' in midnight blue and silver, its velvet and jewel in the
//! color of a spirit.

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

/// The chests an ornate copy is made of.
pub(super) const HOSTS: [&ActorName; 2] = [LOOKED[6], LOOKED[7]];
/// Their model: its project's name and its own.
pub(super) const MODEL: &Name = actor::OBJ_T_BOX_A_03.name();

/// The brightness of the game's marble at its darkest and lightest veins,
/// and what its red velvet and its gold have on average.
const VEINS: [f32; 2] = [30.0, 120.0];
const RED: f32 = 61.0;
const GOLDEN: f32 = 173.0;

/// A material's three colors, in linear light.
type Tints = [[f32; 3]; 3];

/// One recolor of the chest.
pub(super) struct Ornate {
    pub(super) look: Look,
    /// The marble's darkest and lightest veins.
    marble: [Color; 2],
    /// The bands and the filigree, at their average brightness. The game's
    /// gold where it's `None`.
    metal: Option<Color>,
    /// The velvet, at the brightness the game's red has on average.
    velvet: Color,
    /// What the light on the chest is colored, at its brightest.
    sheen: Color,
    jewel_tints: Tints,
    velvet_tints: Tints,
}

pub(super) const ALL: [Ornate; 2] = [
    Ornate {
        look: Look::Reward,
        marble: [[164, 148, 138], [255, 252, 246]],
        metal: None,
        velvet: [92, 38, 150],
        sheen: [140, 132, 124],
        jewel_tints: [[0.32, 0.03, 1.0], [0.035, 0.0, 0.11], [0.6, 0.49, 0.74]],
        velvet_tints: [[0.2, 0.025, 0.6], [0.08, 0.007, 0.26], [1.0; 3]],
    },
    Ornate {
        look: Look::Soul,
        marble: [[13, 14, 38], [78, 92, 178]],
        metal: Some([182, 191, 204]),
        velvet: [18, 88, 100],
        sheen: [66, 176, 190],
        jewel_tints: [[0.03, 0.75, 0.9], [0.0, 0.07, 0.11], [0.49, 0.7, 0.74]],
        velvet_tints: [[0.01, 0.3, 0.35], [0.004, 0.12, 0.15], [1.0; 3]],
    },
];

type Paint = fn(&Ornate, Color) -> Color;

/// The texture of the filigree, which is metal alone.
const FILIGREE: (&Name, Paint) = (texture::OBJ_T_BOX_A_03_PANEL_ALB, Ornate::body);

fn luma([r, g, b]: Color) -> f32 {
    0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)
}

fn scaled(color: Color, by: f32) -> Color {
    color.map(|c| (f32::from(c) * by).min(255.0).round() as u8)
}

impl Ornate {
    /// Each texture it paints, and how each of its texels is.
    fn painted(&self) -> Vec<(&'static Name, Paint)> {
        let mut painted: Vec<(&Name, Paint)> = vec![
            (texture::OBJ_T_BOX_A_03_BODY_ALB, Ornate::body),
            (texture::OBJ_T_BOX_A_03_BODY_EMC, Ornate::light),
        ];
        painted.extend(self.metal.map(|_| FILIGREE));
        painted
    }

    /// The jewel's and the velvet's materials, and their colors.
    fn tints(&self) -> [(&'static Name, Tints); 2] {
        [
            (field::MT_JEWELRY, self.jewel_tints),
            (field::MT_VELVET_A, self.velvet_tints),
        ]
    }

    /// A texel of the body: the marble is the only blue in it, the velvet
    /// the only deep red, and the gold the only one greener than blue.
    fn body(&self, texel: Color) -> Color {
        let [r, g, b] = texel;
        if b > r {
            let at = ((luma(texel) - VEINS[0]) / (VEINS[1] - VEINS[0])).clamp(0.0, 1.0);
            let [dark, light] = self.marble.map(|c| c.map(f32::from));
            std::array::from_fn(|i| (dark[i] + (light[i] - dark[i]) * at).round() as u8)
        } else if r / 2 > g.max(b) {
            scaled(self.velvet, luma(texel) / RED)
        } else if let Some(metal) = self.metal.filter(|_| g > b) {
            scaled(metal, luma(texel) / GOLDEN)
        } else {
            texel
        }
    }

    /// A texel of the light on it, green and blue in the game.
    fn light(&self, texel: Color) -> Color {
        let brightest = texel.into_iter().max().unwrap_or(0);
        scaled(self.sheen, f32::from(brightest) / 255.0)
    }

    /// `texture` with each texel as `paint` makes it.
    fn paint(&self, texture: &mut Texture, paint: Paint) {
        for texel in texture.rgba.as_chunks_mut::<4>().0 {
            let [r, g, b, _] = *texel;
            texel[..3].copy_from_slice(&paint(self, [r, g, b]));
        }
    }

    /// Its painted textures and the model that shows them.
    fn files(&self, romfs: &Romfs) -> Result<Vec<Added>> {
        let mut files = Vec::new();
        for (of, paint) in self.painted() {
            let (name, like) = (copy(of, self.look)?, textures::path(of));
            let data = ounce_formats::rename(&romfs.read(&like)?, of, &name)?;
            let data = repaint(&data, |_, texture| self.paint(texture, paint))?;
            files.push(Added::file(textures::path(&name), &like, data));
        }
        let like = model_file(MODEL, MODEL);
        let shown: Vec<_> = self.painted().into_iter().map(|(of, _)| of).collect();
        let mut model = copy_model(&romfs.read(&like)?, MODEL, MODEL, &shown, self.look)?;
        for (material, tints) in self.tints() {
            for (hash, [r, g, b]) in MATERIAL_COLORS.into_iter().zip(tints) {
                model = set_material_param(&model, material, hash, [r, g, b, 1.0])?;
            }
        }
        let name = copy(MODEL, self.look)?;
        files.push(Added::file(model_file(&name, &name), &like, model));
        Ok(files)
    }
}

/// Every ornate chest's painted textures and model.
pub(super) fn files(romfs: &Romfs) -> Result<Vec<Added>> {
    let files: Result<Vec<_>> = ALL.iter().map(|o| o.files(romfs)).collect();
    Ok(files?.concat())
}

/// Each painted texture under its copy's name, for `probe chests`.
pub(super) fn pictures(romfs: &Romfs) -> Result<Vec<(String, Texture)>> {
    let painted = ALL
        .iter()
        .flat_map(|o| o.painted().into_iter().map(move |p| (o, p)));
    let picture = |(ornate, (of, paint)): (&Ornate, (&Name, Paint))| {
        let mut texture = top_level(&romfs.read(&textures::path(of))?)?;
        ornate.paint(&mut texture, paint);
        Ok((copy(of, ornate.look)?, texture))
    };
    painted.map(picture).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOLD: Color = [218, 170, 75];
    const JEWEL: Color = [212, 37, 112];
    const DARK_VEIN: Color = [28, 60, 82];
    const LIGHT_VEIN: Color = [90, 175, 205];
    const RED_VELVET: Color = [118, 36, 42];

    #[test]
    fn the_reward_s_marble_and_velvet_change_and_its_gold_and_jewel_stay() {
        let [reward, _] = &ALL;
        assert_eq!([GOLD, JEWEL].map(|t| reward.body(t)), [GOLD, JEWEL]);
        let [r, g, b] = reward.body(DARK_VEIN);
        assert!(r > g && g > b && b > 130, "a dark vein is warm and pale");
        assert_eq!(reward.body(LIGHT_VEIN), reward.marble[1]);
        let [r, g, b] = reward.body(RED_VELVET);
        assert!(b > r && r > g, "the velvet is purple");
    }

    #[test]
    fn a_soul_s_marble_is_blue_its_metal_silver_and_its_velvet_teal() {
        let [_, soul] = &ALL;
        for vein in [DARK_VEIN, LIGHT_VEIN] {
            let [r, g, b] = soul.body(vein);
            assert!(b > g && b > r, "{vein:?}");
        }
        let [r, g, b] = soul.body(GOLD);
        assert!(r > 150 && b > g && g > r && b - r < 40, "silver");
        let [bright, ..] = soul.body([255, 205, 105]);
        assert!(bright > r, "the gold's grain stays");
        let [r, g, b] = soul.body(RED_VELVET);
        assert!(b > r && g > r, "teal");
        assert_eq!(soul.body(JEWEL), JEWEL, "its material colors it");
    }

    #[test]
    fn the_chests_model_has_each_material_tinted_and_texture_painted() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let model = romfs.read(&model_file(MODEL, MODEL)).unwrap();
        let materials = ounce_formats::materials(&model).unwrap();
        for ornate in &ALL {
            for (tinted, _) in ornate.tints() {
                let found = materials.iter().find(|m| m.name == tinted.get());
                let params = &found.unwrap_or_else(|| panic!("no {tinted}")).params;
                for color in MATERIAL_COLORS {
                    assert!(params.iter().any(|(h, _)| *h == color), "{tinted}");
                }
            }
            for (painted, _) in ornate.painted() {
                let shown = |t: &String| t == painted.get();
                assert!(materials.iter().any(|m| m.textures.iter().any(shown)));
            }
        }
    }

    #[test]
    fn the_sheen_keeps_its_shape_and_loses_its_color() {
        for ornate in &ALL {
            let light = |t| ornate.light(t);
            assert_eq!(light([0, 0, 0]), [0, 0, 0]);
            assert_eq!(light([0, 255, 200]), ornate.sheen);
            assert!(light([0, 90, 20])[0] < light([0, 200, 20])[0]);
        }
    }
}

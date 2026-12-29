//! The small and the big chest painted for each look: the metal (where the
//! model's metal map says) or the wood in the look's color, and an emblem on
//! the lid.

use std::ops::Range;

use anyhow::{Context, Result};
use ounce_formats::{Texture, redraw, rename, textures_named, top_level};
use ounce_romfs::Romfs;

use super::{Look, copy, copy_model};
use crate::actors::Added;
use crate::key_tints;
use crate::known::{Name, actor, field, item, texture};
use crate::paint::{Canvas, Color, GOLD, sample};
use crate::paths::model_file;
use zootr_game::textures;

/// The skull look's stain and the heart look's tint, lifted by each
/// texel's brightness so the grain stays.
const SKULL_STAIN: Color = [48, 40, 36];
const HEART_TINT: Color = [235, 120, 150];
/// The reward look's wood.
const PEARL: Color = [255, 250, 242];
/// The soul look's wood, metal and spirit.
const MIDNIGHT: Color = [62, 68, 158];
const SILVER: Color = [236, 245, 255];
const SPIRIT: Color = [110, 235, 240];
/// Its eyes and mouth.
const EYES: Color = [14, 18, 58];

/// The part of a chest a look paints.
#[derive(Clone, Copy)]
enum Part {
    Metal,
    Wood,
}

impl Look {
    /// Each part it paints, and in what color.
    fn parts(self) -> Result<Vec<(Part, Color)>> {
        Ok(vec![match self {
            Look::Reward => return Ok(vec![(Part::Metal, GOLD), (Part::Wood, PEARL)]),
            Look::Soul => return Ok(vec![(Part::Metal, SILVER), (Part::Wood, MIDNIGHT)]),
            Look::Gold => (Part::Metal, GOLD),
            Look::Key(place) => {
                let color = key_tints::key_color(place);
                (
                    Part::Metal,
                    color.with_context(|| format!("no color for {place:?}'s keys"))?,
                )
            }
            Look::Skull => (Part::Wood, SKULL_STAIN),
            Look::Heart => (Part::Wood, HEART_TINT),
        }])
    }
}

/// A chest model a look copies: its mesh, its albedo, the metal map that
/// says which of the albedo is metal, and where an emblem goes on its lid.
pub(super) struct Model {
    pub(super) fmdb: &'static Name,
    albedo: &'static Name,
    metal: &'static Name,
    lid: Lid,
}

/// Where a look's emblem goes on a chest's albedo, found by rendering the
/// lid from `probe uvs`'s corners. Each emblem sits on the lid's front,
/// across `planks` (each one's rows, v from to, top down as the lid shows
/// them, each its own strip of the albedo), centred down them and at each
/// u of `across`, `height` tall (fractions of the albedo, the planks'
/// rows end to end). `stretch` is the lid's metres per v over metres per u.
struct Lid {
    planks: &'static [(f32, f32)],
    across: &'static [f32],
    height: f32,
    stretch: f32,
}

impl Lid {
    /// Each emblem's pieces: where to centre it on each plank, and that
    /// plank's rows, the only ones its piece paints.
    fn pieces(&self) -> impl Iterator<Item = ((f32, f32), Range<f32>)> + '_ {
        let tall: f32 = self.planks.iter().map(|(top, bottom)| bottom - top).sum();
        let mut above = 0.0;
        let rows = self.planks.iter().map(move |&(top, bottom)| {
            let centre = top + tall / 2.0 - above;
            above += bottom - top;
            (centre, top..bottom)
        });
        let rows: Vec<_> = rows.collect();
        (self.across.iter()).flat_map(move |&u| {
            rows.clone()
                .into_iter()
                .map(move |(v, rows)| ((u, v), rows))
        })
    }
}

/// The emblems the skull, heart and soul looks lay on a lid: the Gold
/// Skulltula token's pouch icon, the crystal heart the heart piece screen
/// shows, and a soul's own icon.
struct Emblems {
    token: Texture,
    heart: Texture,
    spirit: Texture,
}

impl Emblems {
    fn load(romfs: &Romfs) -> Result<Self> {
        let token = crate::paths::icon_path(item::TOKEN_GOLD);
        let heart = texture::COLLECT_HEART_BASE_00;
        let layout = romfs.read(crate::paths::UI_TEXTURES)?;
        Ok(Self {
            token: top_level(&romfs.read(&token)?)?,
            heart: (textures_named(&layout, |n| n == heart.get())?.pop())
                .with_context(|| format!("no {heart} in the layout"))?,
            spirit: faced(crate::souls::spirit_icon(romfs, SPIRIT)?),
        })
    }

    /// `look`'s emblem, and its size beside the token's and the heart's.
    fn of(&self, look: Look) -> Option<(&Texture, f32)> {
        match look {
            Look::Skull => Some((&self.token, 1.0)),
            Look::Heart => Some((&self.heart, 1.0)),
            Look::Soul => Some((&self.spirit, 1.25)),
            _ => None,
        }
    }
}

/// `spirit`, a soul's icon, with its eyes and mouth drawn over dark and the
/// face round them solid, so a face still shows at a lid's few texels.
fn faced(mut spirit: Texture) -> Texture {
    let (width, height) = (spirit.width, spirit.height);
    for (i, px) in spirit.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        // From the middle of the face, in parts of the icon. Its two halves
        // mirror each other.
        let x = ((i % width) as f32 + 0.5) / width as f32 - 0.5;
        let y = ((i / width) as f32 + 0.5) / height as f32 - 0.6;
        let (side, slope) = (x.abs() - 0.095, 0.35);
        let eye = (side / 0.085).hypot((y + 0.03 - side * slope) / 0.05) < 1.0;
        let mouth = x.abs() < 0.16 && (y - 0.11 - 1.6 * x * x).abs() < 0.022;
        if eye || mouth {
            px[..3].copy_from_slice(&EYES);
        }
        if eye || mouth || (x / 0.2).hypot(y / 0.16) < 1.0 {
            px[3] = 255;
        }
    }
    spirit
}

/// Both chest models' project.
pub(super) const PROJECT: &Name = field::OBJ_T_BOX_A;

/// The small chest's model and the big chest's. The big chest's color
/// animation swaps in a second albedo (`.01`) at frame 1, which only the
/// Treasure Chest Game's chests play, so a look paints the first.
pub(super) const MODELS: [Model; 2] = [
    Model {
        fmdb: actor::OBJ_T_BOX_A_01.name(),
        albedo: texture::MT_OBJ_T_BOX_A_01_ALB,
        metal: texture::MT_OBJ_T_BOX_A_01_MTL,
        // The lid's front plank, each side of the lock.
        lid: Lid {
            planks: &[(0.9425, 0.9907)],
            across: &[0.8448, 0.9354],
            height: 0.036,
            stretch: 3.401 / 3.427,
        },
    },
    Model {
        fmdb: actor::OBJ_T_BOX_A_02.name(),
        albedo: texture::MT_OBJ_T_BOX_A_02_ALB_00,
        metal: texture::MT_OBJ_T_BOX_A_02_MTL,
        // The crest fills the lid's front plank, so the three above it,
        // each side of the lock. One plank is too few texels for an emblem.
        lid: Lid {
            planks: &[(0.6328, 0.6651), (0.6832, 0.7041), (0.7213, 0.7424)],
            across: &[0.8524, 0.9389],
            height: 0.045,
            stretch: 6.389 / 6.531,
        },
    },
];

/// Each look's painted albedo and model, for both chests.
pub(super) fn files(romfs: &Romfs) -> Result<Vec<Added>> {
    let emblems = Emblems::load(romfs)?;
    let mut files = Vec::new();
    for model in &MODELS {
        let like = model_file(PROJECT, model.fmdb);
        let data = romfs.read(&like)?;
        let albedo = romfs.read(&textures::path(model.albedo))?;
        let metal = top_level(&romfs.read(&textures::path(model.metal))?)?;
        for look in Look::all() {
            files.push(painted_albedo(&albedo, model, &metal, &emblems, look)?);
            let file = model_file(&copy(PROJECT, look)?, &copy(model.fmdb, look)?);
            let copied = copy_model(&data, PROJECT, model.fmdb, &[model.albedo], look)?;
            files.push(Added::file(file, &like, copied));
        }
    }
    Ok(files)
}

/// Each painted texture under its copy's name, for `probe chests`.
pub(super) fn pictures(romfs: &Romfs) -> Result<Vec<(String, Texture)>> {
    let emblems = Emblems::load(romfs)?;
    let mut pictures = Vec::new();
    for model in &MODELS {
        let metal = top_level(&romfs.read(&textures::path(model.metal))?)?;
        let host = top_level(&romfs.read(&textures::path(model.albedo))?)?;
        for look in Look::all() {
            let mut canvas = Canvas::new(host.clone());
            paint(&mut canvas, model, &metal, &emblems, look)?;
            pictures.push((copy(model.albedo, look)?, canvas.texture));
        }
    }
    Ok(pictures)
}

/// `data`, albedo `albedo`'s file, painted for `look` where `metal` says,
/// under its copy's name.
fn painted_albedo(
    data: &[u8],
    model: &Model,
    metal: &Texture,
    emblems: &Emblems,
    look: Look,
) -> Result<Added> {
    let albedo = model.albedo;
    let name = copy(albedo, look)?;
    let mut canvas = Canvas::new(top_level(data)?);
    paint(&mut canvas, model, metal, emblems, look)?;
    let painted = redraw(
        &rename(data, albedo, &name)?,
        &canvas.texture.rgba,
        |x, y| !canvas.is_painted(x, y),
    )?;
    Ok(Added::file(
        textures::path(&name),
        &textures::path(albedo),
        painted,
    ))
}

/// `canvas`, `model`'s albedo, painted for `look`: its metal or its wood,
/// as `metal`, the chest's metal map, divides them, then its emblem on the
/// lid.
fn paint(
    canvas: &mut Canvas,
    model: &Model,
    metal: &Texture,
    emblems: &Emblems,
    look: Look,
) -> Result<()> {
    let full = metal_peak(metal);
    for (part, color) in look.parts()? {
        canvas.wash(color, |u, v| {
            let share = sample(metal, u, v)[0] / full;
            match part {
                Part::Metal => share,
                Part::Wood => 1.0 - share,
            }
        });
    }
    if let Some((icon, size)) = emblems.of(look) {
        let lid = &model.lid;
        for (at, rows) in lid.pieces() {
            canvas.decal(icon, at, lid.height * size, lid.stretch, rows);
        }
    }
    Ok(())
}

/// The metal map's reddest texel: what counts as all metal.
fn metal_peak(metal: &Texture) -> f32 {
    let peak = metal.rgba.chunks(4).map(|px| px[0]).max().unwrap_or(0);
    f32::from(peak.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_paints_its_part_and_leaves_the_other() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let emblems = Emblems::load(&romfs).unwrap();
        for (model, look) in MODELS.iter().zip([Look::Gold, Look::Heart]) {
            let metal = top_level(&romfs.read(&textures::path(model.metal)).unwrap()).unwrap();
            let host = top_level(&romfs.read(&textures::path(model.albedo)).unwrap()).unwrap();
            let (w, h) = (host.width, host.height);
            // The metal's at the top of both sheets, the wood at the bottom.
            let (top, bottom) = ((w / 2, h / 20), (w / 2, h - h / 20));
            let (painted, left) = match look {
                Look::Gold => (top, bottom),
                _ => (bottom, top),
            };
            let mut canvas = Canvas::new(host);
            paint(&mut canvas, model, &metal, &emblems, look).unwrap();
            assert!(canvas.is_painted(painted.0, painted.1), "{look:?}");
            assert!(!canvas.is_painted(left.0, left.1), "{look:?}");
        }
    }

    #[test]
    fn the_spirit_on_a_lid_has_dark_eyes_and_mouth_in_a_solid_face() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let spirit = Emblems::load(&romfs).unwrap().spirit;
        let at = |[x, y]: [f32; 2]| {
            let (x, y) = (x * spirit.width as f32, y * spirit.height as f32);
            &spirit.rgba[(y as usize * spirit.width + x as usize) * 4..][..4]
        };
        for (part, spot) in [
            ("left eye", [0.41, 0.57]),
            ("right eye", [0.59, 0.57]),
            ("mouth", [0.5, 0.71]),
        ] {
            assert_eq!(at(spot)[..3], EYES, "{part}");
        }
        for (part, spot) in [("nose", [0.5, 0.58]), ("brow", [0.5, 0.48])] {
            assert!(at(spot)[1] > 200 && at(spot)[3] == 255, "{part}");
        }
    }

    #[test]
    fn an_emblem_lands_inside_its_planks_and_on_each_one() {
        let texture = |side: usize, alpha: u8| Texture {
            name: "FakeIcon".into(),
            width: side,
            height: side,
            rgba: [255, 0, 0, alpha].repeat(side * side),
        };
        let icon = texture(8, 255);
        for model in &MODELS {
            let (lid, side) = (&model.lid, 768);
            let mut canvas = Canvas::new(texture(side, 255));
            for (at, rows) in lid.pieces() {
                canvas.decal(&icon, at, lid.height, lid.stretch, rows);
            }
            let row_of = |y: usize| (y as f32 + 0.5) / side as f32;
            let on_plank = |v: f32| {
                lid.planks
                    .iter()
                    .position(|(top, bottom)| (*top..*bottom).contains(&v))
            };
            let mut planks_hit = vec![0; lid.planks.len()];
            for y in 0..side {
                for x in 0..side {
                    if canvas.is_painted(x, y) {
                        let plank = on_plank(row_of(y));
                        let plank =
                            plank.unwrap_or_else(|| panic!("painted off the planks at row {y}"));
                        planks_hit[plank] += 1;
                    }
                }
            }
            assert!(planks_hit.iter().all(|&n| n > 0), "{planks_hit:?}");
        }
    }
}

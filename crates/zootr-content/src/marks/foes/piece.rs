//! The gold piece put onto a model of [`super::look`], and the enemy's own
//! textures painted for it.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use ounce_formats::{
    BASE_COLOR, Texture, materials, repaint, retexture, set_material_param, shapes_of, top_level,
};
use ounce_romfs::Romfs;

use super::look::{BALL, Gold, Look, MAPS};
use super::mesh::{Patch, relief_at};
use super::{copy_name, mesh};
use crate::known::Name;
use crate::paint::{GOLD, sample, to_linear};
use crate::paths::model_file;
use crate::textures;

/// A marked model: its data under its host's names, and each texture the
/// piece draws from, painted, by its host's name.
pub(super) struct Made {
    pub(super) model: Vec<u8>,
    pub(super) textures: Vec<(String, Vec<u8>)>,
    /// The lit ball of a [`Gold::Ball`] model, by the black one's name.
    /// The model names its copy already.
    pub(super) ball: Option<(String, Vec<u8>)>,
}

/// `look`'s model with the piece over it, and its textures.
pub(super) fn made(romfs: &Romfs, look: &Look) -> Result<Made> {
    let mut made = Made {
        model: romfs.read(&model_file(look.model, look.model))?,
        textures: Vec::new(),
        ball: None,
    };
    let relief = top_level(&romfs.read(crate::hunt::look::RELIEF)?)?;
    for material in look.materials {
        add_piece(romfs, look, material, &relief, &mut made)
            .with_context(|| format!("over {material}"))?;
    }
    Ok(made)
}

/// The piece on `material`'s first shape of the model `made` has, and the
/// textures it draws there.
fn add_piece(
    romfs: &Romfs,
    look: &Look,
    material: &Name,
    relief: &Texture,
    made: &mut Made,
) -> Result<()> {
    let mats = materials(&made.model)?;
    let host =
        (shapes_of(&made.model)?.into_iter()).find(|s| mats[s.material].name == material.get());
    let host = host.with_context(|| format!("{} draws no {material}", look.model))?;
    let drawn = &mats[host.material].textures;
    let ball = || {
        let of = mats[host.material].samplers.iter().position(|s| s == BALL);
        Ok::<_, anyhow::Error>(&drawn[of.with_context(|| format!("{material} has no ball"))?])
    };
    if look.gold == Gold::Shine {
        let was = ball()?;
        let data = repaint(&romfs.read(&textures::path(was))?, |_, t| gild(t))?;
        made.model = mesh::with_piece(&made.model, &host.name, look, mesh::WHOLE)?;
        made.textures.push((was.clone(), data));
        return Ok(());
    }
    let albedo = drawn.first().context("a material with no texture")?;
    let patch = mesh::spare(&made.model, albedo)?;
    // A texture another albedo's material draws too is read by other UVs, so
    // the piece can't have a patch of it.
    let shared = |t: &&String| {
        let others = mats.iter().filter(|m| m.textures.first() != Some(albedo));
        others.flat_map(|m| &m.textures).any(|o| o == *t)
    };
    // Freezard's mouth asks for one the game doesn't have.
    let there = |t: &&String| romfs.has(&textures::path(t.as_str()));
    let own: BTreeSet<&str> = (drawn.iter())
        .filter(|t| there(t) && !shared(t))
        .map(String::as_str)
        .chain(look.recolors.iter().map(|t| t.get()))
        .collect();
    for name in own {
        let data = romfs.read(&textures::path(name))?;
        // An animation swaps `NAME.0` for its other frames.
        let kind = name.trim_end_matches(".0");
        let fill = MAPS
            .iter()
            .find(|(end, _)| kind.ends_with(end))
            .map(|m| m.1);
        ensure!(
            fill.is_some() || name == albedo || look.recolors.iter().any(|t| *t == name),
            "{name}: a map of no known kind"
        );
        let whole = look.gold == Gold::Whole && name == albedo;
        let data = repaint(&data, |_, t| match whole {
            true => t.rgba.copy_from_slice(&[GOLD[0], GOLD[1], GOLD[2], 255]),
            false => paint(t, patch, fill, relief),
        })?;
        made.textures.push((name.to_owned(), data));
    }
    if look.gold == Gold::Ball {
        let was = ball()?;
        let data = repaint(&romfs.read(&textures::path(was))?, |_, t| light(t))?;
        made.model = mesh::with_piece(&made.model, &host.name, look, patch)?;
        made.model = retexture(&made.model, material, BALL, &copy_name(was)?)?;
        let [r, g, b] = to_linear(GOLD);
        made.model = set_material_param(&made.model, material.get(), BASE_COLOR, [r, g, b, 1.0])?;
        made.ball = Some((was.clone(), data));
    } else {
        made.model = mesh::with_piece(&made.model, &host.name, look, patch)?;
    }
    Ok(())
}

/// `texture` as a ball lit from above. The game reads how bright it is and
/// no color: the material's own says that.
fn light(texture: &mut Texture) {
    let (w, h) = (texture.width, texture.height);
    for (i, px) in texture.rgba.chunks_mut(4).enumerate() {
        let down = ((i / w) as f32 + 0.5) / h as f32;
        let v = (255.0 * (0.95 - 0.45 * down)) as u8;
        px.copy_from_slice(&[v, v, v, 255]);
    }
}

/// `texture` in the marks' gold, as light and dark as it was.
fn gild(texture: &mut Texture) {
    for px in texture.rgba.chunks_mut(4) {
        let light = px[..3].iter().map(|c| *c as f32).sum::<f32>() / 480.0;
        for (c, gold) in px.iter_mut().zip(GOLD) {
            *c = (gold as f32 * light.clamp(0.5, 1.0)) as u8;
        }
    }
}

/// `patch` of `texture` painted for the piece: all `fill`, or the relief in
/// the marks' gold, its grain kept.
fn paint(texture: &mut Texture, patch: Patch, fill: Option<[u8; 4]>, relief: &Texture) {
    let (w, h) = (texture.width, texture.height);
    for (i, px) in texture.rgba.chunks_mut(4).enumerate() {
        let at = [(i % w, w), (i / w, h)].map(|(a, of)| (a as f32 + 0.5) / of as f32);
        let Some([u, v]) = relief_at(patch, at) else {
            continue;
        };
        px.copy_from_slice(&fill.unwrap_or_else(|| {
            let light = sample(relief, u, v)[..3].iter().sum::<f32>() / 480.0;
            let [r, g, b] = GOLD.map(|c| (c as f32 * light.clamp(0.75, 1.0)) as u8);
            [r, g, b, 255]
        }));
    }
}

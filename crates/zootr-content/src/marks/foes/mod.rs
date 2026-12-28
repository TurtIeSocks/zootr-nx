//! An enemy that holds a check: a marked copy of its actor, with the
//! Triforce Hunt's gold piece floating upright over it. The piece is part
//! of the copy's model, so it shows whenever the enemy does and nothing in
//! the game's code draws it. It draws from a square of the enemy's own
//! textures that no triangle used ([`mesh`]), and [`look`] says where it
//! goes on each model. Spec: enemy drops (2026-12-28).

use std::borrow::Cow;
use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use ounce_formats::{
    BymlDoc, Fields, Texture, materials, rename, rename_whole, repaint, shapes_of, top_level,
};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{MODEL, Tables, path_of, raw, write_clone};
use crate::copies::pointed_at;
use crate::holders::pickups::foes;
use crate::known::{ActorName, field};
use crate::paint::{GOLD, sample};
use crate::paths::model_file;
use crate::rsdb::Tags;
use crate::textures;
use look::{LOOKS, Look, MAPS, WORDS};
use mesh::{Patch, relief_at};

mod look;
mod mesh;
mod picture;

pub(super) use picture::preview;

/// The marked copy of an enemy's actor, model or texture named `name`.
fn copy_name(name: &str) -> Result<String> {
    let copy = WORDS
        .iter()
        .fold(name.to_owned(), |n, (from, to)| n.replace(from, to));
    ensure!(copy != name, "{name} has no word to mark");
    Ok(copy)
}

/// The marked copy the enemy `actor` stands as while it holds a check, if
/// it's of a kind that can.
pub fn marked(actor: &str) -> Option<String> {
    foes::is_foe(actor).then(|| copy_name(actor).ok()).flatten()
}

/// How the marked copy of every actor's name in [`marked`] begins, and no
/// other actor's.
pub const PREFIX: &str = WORDS[0].1;

/// The enemy `actor` is, when it's a marked copy, and `actor` when it isn't.
pub fn plain(actor: &str) -> Cow<'_, str> {
    match actor.strip_prefix(PREFIX) {
        Some(kind) => format!("{}{kind}", WORDS[0].0).into(),
        None => actor.into(),
    }
}

/// The model `template` shows, and where its piece goes.
fn look_of(template: &ActorPack) -> Result<&'static Look> {
    let info = BymlDoc::parse(&raw(template, &path_of(template, MODEL)?)?)?;
    let [project, fmdb] = [field::MODEL_PROJECT_NAME, field::FMDB_NAME]
        .map(|key| info.root.text(key).map(str::to_owned));
    let model = fmdb.with_context(|| format!("{} shows no model", template.name))?;
    ensure!(
        project.as_deref() == Some(&*model),
        "{model} is in another's project"
    );
    (LOOKS.iter().find(|l| l.model.get() == model)).with_context(|| format!("no piece for {model}"))
}

/// Where the piece floats over the enemy `actor`: how high its foot is, and
/// how tall it is, in metres.
pub fn floats(romfs: &Romfs, actor: &str) -> Result<(f32, f32)> {
    let look = look_of(&ActorPack::load(romfs, actor)?)?;
    Ok((look.foot, look.height))
}

/// A marked model: its data under its host's names, and each texture the
/// piece draws from, painted, by its host's name.
struct Made {
    model: Vec<u8>,
    textures: Vec<(String, Vec<u8>)>,
}

/// `look`'s model with the piece over it, and its textures.
fn made(romfs: &Romfs, look: &Look) -> Result<Made> {
    let model = romfs.read(&model_file(look.model, look.model))?;
    let mats = materials(&model)?;
    let host =
        (shapes_of(&model)?.into_iter()).find(|s| mats[s.material].name == look.material.get());
    let host = host.with_context(|| format!("{} draws no {}", look.model, look.material))?;
    let drawn = &mats[host.material].textures;
    let albedo = drawn.first().context("a material with no texture")?;
    let patch = mesh::spare(&model, albedo)?;
    let relief = top_level(&romfs.read(crate::hunt::look::RELIEF)?)?;
    // A texture another albedo's material draws too is read by other UVs, so
    // the piece can't have a patch of it.
    let shared = |t: &&String| {
        let others = mats.iter().filter(|m| m.textures.first() != Some(albedo));
        others.flat_map(|m| &m.textures).any(|o| o == *t)
    };
    let own: BTreeSet<&String> = drawn.iter().filter(|t| !shared(t)).collect();
    let textures = (own.into_iter())
        .map(|name| {
            let data = romfs.read(&textures::path(name.as_str()))?;
            // An animation swaps `NAME.0` for its other frames.
            let kind = name.trim_end_matches(".0");
            let fill = MAPS
                .iter()
                .find(|(end, _)| kind.ends_with(end))
                .map(|m| m.1);
            ensure!(
                fill.is_some() || name == albedo,
                "{name}: a map of no known kind"
            );
            let data = repaint(&data, |_, t| paint(t, patch, fill, &relief))?;
            Ok((name.clone(), data))
        })
        .collect::<Result<_>>()?;
    let model = mesh::with_piece(&model, &host.name, look, patch)?;
    Ok(Made { model, textures })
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

/// Writes the marked copy of each of `kinds`, with its host's rows and tags,
/// and of each model they show.
pub fn write<'a>(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    tags: &mut Tags,
    kinds: impl IntoIterator<Item = &'a &'a ActorName>,
) -> Result<()> {
    let mut models = BTreeSet::new();
    for host in kinds {
        let template = ActorPack::load(romfs, host)?;
        let look = look_of(&template)?;
        let model = copy_name(look.model)?;
        if models.insert(look.model.get()) {
            write_model(romfs, builder, look, &model)?;
        }
        let name = copy_name(host)?;
        write_clone(
            builder,
            &template,
            &name,
            pointed_at(&template, &name, &model, &model)?,
        )?;
        tables.copy(&name, host)?;
        tables.point_at(&name, &model, &model)?;
        tags.copy(&name, host)?;
    }
    Ok(())
}

/// Writes `look`'s marked model as `name`, and its textures.
fn write_model(romfs: &Romfs, builder: &mut ModBuilder, look: &Look, name: &str) -> Result<()> {
    let made = made(romfs, look).with_context(|| format!("marking {}", look.model))?;
    let whole = |n: &str| format!("{n}.{n}");
    let mut model = rename_whole(&made.model, &whole(look.model), &whole(name))?;
    model = rename_whole(&model, look.model, name)?;
    for (host, data) in made.textures {
        let to = copy_name(&host)?;
        model = rename_whole(&model, &host, &to)?;
        let data = rename(&data, &host, &to)?;
        builder.add(&textures::path(&to), &data, &textures::path(&host))?;
    }
    builder.add(
        &model_file(name, name),
        &model,
        &model_file(look.model, look.model),
    )
}

#[cfg(test)]
mod tests {
    use ounce_formats::skinned_lods;

    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn every_enemy_has_a_marked_copy_of_its_own() {
        let Some(romfs) = dev_dump() else { return };
        let mut seen = BTreeSet::new();
        for actor in foes::FOES.iter().flat_map(|k| k.actors) {
            let copy = marked(actor).unwrap();
            assert!(copy.starts_with(PREFIX), "{copy}");
            assert_eq!(plain(&copy), actor.get());
            assert_eq!(plain(actor), actor.get());
            assert_eq!(copy.len(), actor.get().len());
            look_of(&ActorPack::load(&romfs, actor).unwrap()).unwrap();
            assert!(seen.insert(copy));
        }
        assert_eq!(marked(crate::known::actor::OBJ_POT_A_01), None);
    }

    /// The piece clears whatever of its enemy is under it, as it stands.
    #[test]
    fn a_piece_floats_over_its_enemy() {
        let Some(romfs) = dev_dump() else { return };
        for look in &LOOKS {
            let model = romfs.read(&model_file(look.model, look.model)).unwrap();
            let mut top = 0f32;
            for shape in shapes_of(&model).unwrap() {
                let lod = skinned_lods(&model, &shape.name).unwrap().remove(0);
                let under = lod.vertices.iter().map(|v| v.position);
                let under = under.filter(|p| p[0].abs().max(p[2].abs()) < look.height / 2.0);
                top = under.map(|p| p[1]).fold(top, f32::max);
            }
            let gap = look.foot - top;
            assert!((0.05..=0.6).contains(&gap), "{} by {gap}", look.model);
        }
    }
}

//! An enemy that holds a check: a marked copy of its actor, with the
//! Triforce Hunt's gold piece floating upright over it. The piece is part
//! of the copy's model, so it shows whenever the enemy does and nothing in
//! the game's code draws it. It draws from a square of the enemy's own
//! textures that no triangle used ([`mesh`]), and [`look`] says where it
//! goes on each model. Spec: enemy drops (2026-12-28).

use std::borrow::Cow;
use std::collections::BTreeSet;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{
    BASE_COLOR, Byml, BymlDoc, Fields, Texture, materials, rename, rename_whole, repaint,
    retexture, set_material_param, shapes_of, top_level,
};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};

use crate::actors::{CopyFile, MODEL, Tables, path_of, raw, renamed, with_ref, write_clone};
use crate::copies::pointed_at;
use crate::holders::pickups::foes;
use crate::known::{ActorName, Name, field};
use crate::paint::{GOLD, sample, to_linear};
use crate::paths::{anim_file, model_file};
use crate::rsdb::Tags;
use crate::textures;
use look::{BALL, LOOKS, Look, MAPS, WORDS, WORN};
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
    let marks = foes::is_foe(actor) || WORN.iter().any(|(_, body)| actor == body.get());
    marks.then(|| copy_name(actor).ok()).flatten()
}

/// The actor that hides the enemy `foe`, if one does. Its marked copy goes
/// with the enemy's.
pub fn worn(foe: &str) -> Option<&'static ActorName> {
    WORN.iter().find(|(core, _)| core.get() == foe).map(|w| w.1)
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
    let info = template.resolve(&path_of(template, MODEL)?)?;
    let info = info.with_context(|| format!("{} has no model", template.name))?;
    let [project, fmdb] =
        [field::MODEL_PROJECT_NAME, field::FMDB_NAME].map(|key| info.text(key).map(str::to_owned));
    let model = fmdb.with_context(|| format!("{} shows no model", template.name))?;
    ensure!(
        project.as_deref() == Some(&*model),
        "{model} is in another's project"
    );
    (LOOKS.iter().find(|l| l.model.get() == model)).with_context(|| format!("no piece for {model}"))
}

/// Where the piece floats over the enemy `actor`: how high its foot is, and
/// how tall it is, in metres. One hidden in another's body has it over that.
pub fn floats(romfs: &Romfs, actor: &str) -> Result<(f32, f32)> {
    let seen = worn(actor).map_or(actor, |body| body.get());
    let look = look_of(&ActorPack::load(romfs, seen)?)?;
    Ok((look.foot, look.height))
}

/// A marked model: its data under its host's names, and each texture the
/// piece draws from, painted, by its host's name.
struct Made {
    model: Vec<u8>,
    textures: Vec<(String, Vec<u8>)>,
    /// The lit ball of a [`Look::balled`] model, by the black one's name.
    /// The model names its copy already.
    ball: Option<(String, Vec<u8>)>,
}

/// `look`'s model with the piece over it, and its textures.
fn made(romfs: &Romfs, look: &Look) -> Result<Made> {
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
        let data = repaint(&data, |_, t| paint(t, patch, fill, relief))?;
        made.textures.push((name.to_owned(), data));
    }
    if look.balled {
        let of = mats[host.material].samplers.iter().position(|s| s == BALL);
        let was = &drawn[of.with_context(|| format!("{material} has no ball"))?];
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
    let bodied = kinds.into_iter().flat_map(|k| [Some(*k), worn(k)]);
    for host in bodied.flatten() {
        let template = ActorPack::load(romfs, host)?;
        let look = look_of(&template)?;
        let project = copy_name(look.model)?;
        if models.insert(look.model.get()) {
            write_model(romfs, builder, look, &project)?;
        }
        let name = copy_name(host)?;
        let [mut actor, info] = pointed_at(&template, &name, &project, look.model)?;
        let holder = worn(host).map(|body| wearing(&template, &name, &copy_name(body)?));
        let holder = holder.transpose()?;
        if let Some(holder) = &holder {
            let own = actor.doc.root.as_map()?;
            actor.doc.root = Byml::Map(with_ref(own, field::ACTOR_HOLDER_REF, &holder.path)?);
        }
        let files = [Some(actor), Some(info), holder];
        write_clone(builder, &template, &name, files.into_iter().flatten())?;
        tables.copy(&name, host)?;
        tables.point_at(&name, &project, look.model)?;
        tags.copy(&name, host)?;
    }
    Ok(())
}

/// Bring the marked copies of `kinds` up to their enemies as the seed has
/// them by now. The two share files, which the game loads once for both, so
/// an edit made to the enemy's since [`write`] goes in the copy's.
pub fn keep_up<'a>(
    builder: &mut ModBuilder,
    kinds: impl IntoIterator<Item = &'a ActorName>,
) -> Result<()> {
    let bodied = kinds.into_iter().flat_map(|k| [Some(k), worn(k)]);
    for host in bodied.flatten() {
        let (own, copy) = (builder.pack(host)?, builder.pack(&copy_name(host)?)?);
        let mut writer = copy.writer();
        let mut stale = false;
        for path in copy.files() {
            if let Some(now) = own.raw(&path).filter(|now| copy.raw(&path) != Some(*now)) {
                writer.add_file(path, now.to_vec());
                stale = true;
            }
        }
        if stale {
            builder.write(&pack_file(&copy.name), &writer.to_binary())?;
        }
    }
    Ok(())
}

/// `name`'s own holder param: `template`'s, spawning `body`.
fn wearing(template: &ActorPack, name: &str, body: &str) -> Result<CopyFile> {
    let like = path_of(template, field::ACTOR_HOLDER_REF)?;
    let mut doc = BymlDoc::parse(&raw(template, &like)?)?;
    let held = (doc.root.as_mut_map()?).get_mut(field::ACTOR_HOLD_SETTINGS.get());
    let Some(Byml::Map(held)) = held else {
        bail!("{name} holds nothing");
    };
    for one in held.values_mut() {
        let Byml::Map(one) = one else {
            bail!("{name} holds no actor");
        };
        let was = one.text(field::ACTOR).context("it holds no actor")?;
        let now = renamed(was, body);
        one.insert(field::ACTOR.get().into(), Byml::String(now.into()));
    }
    Ok(CopyFile {
        path: renamed(&like, name),
        doc,
        like,
    })
}

/// Writes `look`'s marked model in `project`, with its textures and the
/// animations its project keeps beside it: the colors of its other kinds. The
/// model keeps its name: Big Octo's own code asks for his by it, and crashes
/// when it's gone.
fn write_model(romfs: &Romfs, builder: &mut ModBuilder, look: &Look, project: &str) -> Result<()> {
    let made = made(romfs, look).with_context(|| format!("marking {}", look.model))?;
    let copied = |mut data: Vec<u8>| -> Result<Vec<u8>> {
        for (host, _) in &made.textures {
            data = rename_whole(&data, host, &copy_name(host)?)?;
        }
        Ok(data)
    };
    let whole = |project: &str| format!("{project}.{}", look.model);
    let model = copied(rename_whole(
        &made.model,
        &whole(look.model),
        &whole(project),
    )?)?;
    let beside = anim_file(look.model);
    if romfs.has(&beside) {
        let own = |project: &str| format!("{project}.anim");
        let anims = rename_whole(&romfs.read(&beside)?, &own(look.model), &own(project))?;
        builder.add(&anim_file(project), &copied(anims)?, &beside)?;
    }
    for (host, data) in made.textures.iter().chain(&made.ball) {
        let to = copy_name(host)?;
        let data = rename(data, host, &to)?;
        builder.add(&textures::path(&to), &data, &textures::path(host))?;
    }
    builder.add(
        &model_file(project, look.model),
        &model,
        &model_file(look.model, look.model),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::{Base, fska, posed_vertices, skeleton};

    use super::*;
    use crate::actors::{ACTOR_INFO, ANIMATIONS};
    use crate::game::dev_dump;
    use crate::known::actor;

    #[test]
    fn every_enemy_has_a_marked_copy_of_its_own() {
        let Some(romfs) = dev_dump() else { return };
        let mut seen = BTreeSet::new();
        let bodies = WORN.iter().map(|(_, body)| body);
        for actor in foes::all().flat_map(|k| k.actors).chain(bodies) {
            let copy = marked(actor).unwrap();
            assert!(copy.starts_with(PREFIX), "{copy}");
            assert_eq!(plain(&copy), actor.get());
            assert_eq!(plain(actor), actor.get());
            assert_eq!(copy.len(), actor.get().len());
            look_of(&ActorPack::load(&romfs, actor).unwrap()).unwrap();
            assert!(seen.insert(copy));
        }
        assert_eq!(marked(actor::OBJ_POT_A_01), None);
    }

    /// A marked model keeps its name in a file of its own, for the game's
    /// code that asks for one by it.
    #[test]
    fn a_marked_model_keeps_its_name() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-marked-models");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        for look in &LOOKS {
            let project = copy_name(look.model).unwrap();
            write_model(&romfs, &mut builder, look, &project).unwrap();
            let model = builder.read(&model_file(&project, look.model)).unwrap();
            let named = |name: &str| holds(&model, name);
            assert!(named(look.model), "{}", look.model);
            assert!(named(&format!("{project}.{}", look.model)), "{project}");
        }
    }

    /// A room that watches for an enemy goes by the name its row answers to,
    /// so a marked one's stays its kind's.
    #[test]
    fn a_marked_enemy_answers_to_its_kinds_name() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-marked-names");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let (mut tables, mut tags) = (Tables::load(&romfs).unwrap(), Tags::load(&romfs).unwrap());
        let kinds = [actor::ENEMY_WALLMASTER, actor::ENEMY_AMOS_ALWAYS_RESPAWN];
        write(&romfs, &mut builder, &mut tables, &mut tags, &kinds).unwrap();
        tables.write(&mut builder).unwrap();
        let rows = BymlDoc::parse(&builder.read(ACTOR_INFO).unwrap()).unwrap();
        let name = |actor: &str| {
            let row = crate::rsdb::row(&rows, actor).unwrap();
            row.text(field::ACTOR_NAME).unwrap().to_owned()
        };
        for kind in kinds {
            assert_eq!(name(&marked(kind).unwrap()), name(kind));
        }
        assert_eq!(
            name(actor::ENEMY_AMOS_ALWAYS_RESPAWN),
            actor::ENEMY_AMOS.get()
        );
    }

    /// The White Wolfos is the grey one in other colors, which its marked
    /// copy's project has too, the piece's own among them.
    #[test]
    fn a_marked_model_keeps_its_other_colors() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-marked-colors");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        for look in LOOKS.iter().filter(|l| !l.recolors.is_empty()) {
            let project = copy_name(look.model).unwrap();
            write_model(&romfs, &mut builder, look, &project).unwrap();
            let colors = builder.read(&anim_file(&project)).unwrap();
            let named = |name: &str| holds(&colors, name);
            for color in look.recolors {
                let copy = copy_name(color).unwrap();
                assert!(named(&copy) && !named(color), "{copy}");
                assert!(builder.has(&textures::path(&copy)), "{copy}");
            }
        }
    }

    /// Whether `data` holds `name` between two zeros.
    fn holds(data: &[u8], name: &str) -> bool {
        let text = [b"\0", name.as_bytes(), b"\0"].concat();
        data.windows(text.len()).any(|w| w == text)
    }

    /// The Flare Dancer's marked core spawns the marked fire body.
    #[test]
    fn a_marked_core_wears_the_marked_body() {
        let Some(romfs) = dev_dump() else { return };
        for (core, body) in &WORN {
            let template = ActorPack::load(&romfs, core).unwrap();
            let to = copy_name(body).unwrap();
            let file = wearing(&template, &copy_name(core).unwrap(), &to).unwrap();
            let text = format!("{:?}", file.doc.root);
            assert!(text.contains(&to), "{text}");
            assert!(!text.contains(body.get()), "{text}");
        }
    }

    /// Only the piece on Dark Link reads the gold ball.
    #[test]
    fn a_gold_ball_is_the_piece_alone() {
        let Some(romfs) = dev_dump() else { return };
        for look in LOOKS.iter().filter(|l| l.balled) {
            let was = romfs.read(&model_file(look.model, look.model)).unwrap();
            let made = made(&romfs, look).unwrap();
            let (ball, _) = made.ball.unwrap();
            let gold = copy_name(&ball).unwrap();
            let reads = |m: &&ounce_formats::ModelMaterial| m.textures.contains(&gold);
            let now = materials(&made.model).unwrap();
            let names: Vec<&str> = (now.iter().filter(reads)).map(|m| &*m.name).collect();
            assert_eq!(
                names,
                look.materials.iter().map(|m| m.get()).collect::<Vec<_>>()
            );
            for (was, now) in materials(&was).unwrap().iter().zip(&now) {
                let changed = names.contains(&&*was.name);
                assert_eq!(was.textures != now.textures, changed, "{}", was.name);
            }
        }
    }

    /// The piece clears whatever of its enemy is under it, at rest and as
    /// each clip it stands, walks or turns by begins.
    #[test]
    fn a_piece_floats_over_its_enemy() {
        const UPRIGHT: [&str; 4] = ["Wait", "Walk", "Run", "Turn"];
        let Some(romfs) = dev_dump() else { return };
        let rows = BymlDoc::parse(&romfs.read(ACTOR_INFO).unwrap()).unwrap();
        for look in &LOOKS {
            let model = romfs.read(&model_file(look.model, look.model)).unwrap();
            let bones = skeleton(&model).unwrap();
            let shapes = shapes_of(&model).unwrap();
            let gap = |moved: &HashMap<String, Base>| {
                let pose = bones.posed(|bone| moved.get(bone).copied());
                let points = (shapes.iter())
                    .flat_map(|s| posed_vertices(&model, &bones, &s.name, &pose).unwrap());
                let under = points.filter(|p| p[0].abs().max(p[2].abs()) < look.height / 2.0);
                look.foot - under.map(|p| p[1]).fold(0.0, f32::max)
            };
            let mut gaps = vec![gap(&HashMap::new())];
            // As the first actor that shows it has them. Dark Link plays
            // Link's.
            let own = look.model != field::PLAYER_ADULT_DARK;
            let clips = own.then(|| {
                let mut rows = rows.root.as_array().unwrap().iter();
                let shows = |r: &&Byml| r.text(field::FMDB_NAME) == Some(look.model.get());
                let row = rows.find(shows).unwrap().as_map().unwrap();
                let Some(Byml::Array(archives)) = row.get(ANIMATIONS.get()) else {
                    panic!("{} has no clips", look.model)
                };
                let first = archives[0].as_map().unwrap();
                let archive = first.text(field::MODEL_PROJECT_NAME).unwrap();
                romfs.read(&anim_file(archive)).unwrap()
            });
            for clip in clips.iter().flat_map(|c| fska::names(c)) {
                if UPRIGHT.iter().any(|kind| clip.starts_with(kind)) {
                    let moved = fska::bases(clips.as_ref().unwrap(), &clip).unwrap();
                    gaps.push(gap(&moved.unwrap().into_iter().collect()));
                }
            }
            let least = gaps.iter().copied().fold(f32::MAX, f32::min);
            assert!((0.05..=0.9).contains(&least), "{} by {least}", look.model);
            for (host, _) in made(&romfs, look).unwrap().textures {
                copy_name(&host).unwrap();
            }
        }
    }

    /// Dead Hand's piece is under the floor once he has burrowed.
    #[test]
    fn a_burrowed_enemy_takes_its_piece_down() {
        let Some(romfs) = dev_dump() else { return };
        let host = actor::ENEMY_DEAD_HAND;
        let look = LOOKS.iter().find(|l| l.model == host.name()).unwrap();
        let model = romfs.read(&model_file(look.model, look.model)).unwrap();
        let bones = skeleton(&model).unwrap();
        let hanger = bones.bone(look.bone.get()).unwrap();
        let clips = romfs.read(&anim_file(format!("{host}_Animation"))).unwrap();
        let frames = fska::frames(&clips, "Disappear", look.bone.get()).unwrap();
        let end = frames.unwrap().pop().unwrap();
        let (sunk, pitch) = (end.translate.unwrap()[1], end.rotate.unwrap()[0]);
        let top = look.foot + look.height - bones.bones[hanger][1][3];
        assert!(sunk + top * pitch.cos() < -0.2);
    }

    /// The statue of one hidden in another's body has the piece over that.
    #[test]
    fn a_hidden_enemy_is_marked_over_its_body() {
        let Some(romfs) = dev_dump() else { return };
        for (core, body) in &WORN {
            let over = floats(&romfs, core).unwrap();
            assert_eq!(over, floats(&romfs, body).unwrap());
        }
    }
}

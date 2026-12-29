//! Colors: a seed's palettes recolored, Link's tunics and gear first.
//! Romfs files only: the hook patch never differs by color. See
//! `superpowers/specs/2026-11-24-colors-design.md`.

pub mod bodies;
mod catalog;
mod dogs;
mod effects;
pub mod files;
mod icons;
mod layouts;
pub use files::LAYOUT_ARCHIVES;
pub mod model;
mod oklch;
mod pick;
pub mod preview;
#[cfg(any(test, feature = "fixture"))]
pub mod shown;
mod sky;
mod slashes;

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{material_param, redraw, rename, set_material_param, top_level};
use ounce_romfs::{ModBuilder, Romfs};

use crate::known::{EFFECTS, SKY_PACK};
use crate::made_once;
use crate::paint::{self, Band, Color, Part};
pub(crate) use crate::textures::{marked, marked_kind, name, unvaried};
use bodies::{Bodies, Reach};
pub use catalog::{GREEN, Group, Kind, PALETTES, Palette, Write};
pub use dogs::{dog_palette, dogs};
pub use effects::in_esets;
use effects::{check_vfx, paint_bundle};
use files::Tex;
use layouts::{check_layout, paint_archive};
pub use pick::{
    Colors, Draft, Mode, Pick, Picked, draft, drawn, hex, parse_arg, parse_hex, resolve,
};

pub fn palette(id: &str) -> Result<&'static Palette> {
    PALETTES
        .iter()
        .find(|p| p.id == id)
        .with_context(|| format!("no palette {id}: `zootr colors list` names them"))
}

/// The color of `id`'s first slot in `colors`, when it isn't vanilla.
pub fn first(colors: &Colors, id: &str) -> Result<Option<Color>> {
    let Some(picked) = colors.get(id) else {
        return Ok(None);
    };
    Ok(Some(picked.slots(palette(id)?)?[0]))
}

/// The spoiler's section: each palette a seed changed and its colors.
/// Nothing for a seed in vanilla colors.
pub fn spoiler(colors: &Colors) -> String {
    let rows = colors.iter().map(|(id, p)| {
        let split = p.split.iter().map(|h| format!(" {h}")).collect::<String>();
        (id.as_str(), format!("{}{split}", p.hex))
    });
    crate::section("Colors", rows)
}

/// One write's goal: the color its part ends up, as the palette's slot
/// moved from vanilla.
#[derive(Clone)]
struct Job<'a> {
    palette: &'a Palette,
    write: &'a Write,
    /// Its slot's color.
    to: Color,
    /// Its part's color: for an effect, whose constants each follow the
    /// slot by their own, the slot's.
    goal: Color,
    /// Set for a write that lands by material on a model a mod draws: its
    /// texture isn't the write's own, so it isn't checked against it.
    by_material: bool,
}

impl Job<'_> {
    /// `vanilla` moved as this job's slot moved.
    fn follow(&self, vanilla: Color) -> Color {
        let from = self.palette.vanilla[self.write.slot];
        self.palette.follow(self.to, from, vanilla)
    }

    /// All that [`paint_jobs`] goes by in it.
    fn asks(&self) -> String {
        let kind = match self.write.kind {
            Kind::Band { part, vanilla, .. } => format!("band {part:?} {vanilla:?}"),
            Kind::Tint {
                part,
                vanilla,
                lifts,
                ..
            } => format!("tint {part:?} {vanilla:?} {lifts}"),
            _ => unreachable!("a texture's jobs are bands and tints"),
        };
        let like = self.write.like;
        format!("{kind} {like:?} {:?} {}", self.goal, self.by_material)
    }
}

/// The writes `picked` makes in `palette`, each with its goal.
fn jobs<'a>(palette: &'a Palette, picked: &Picked) -> Result<Vec<Job<'a>>> {
    let slots = picked.slots(palette)?;
    let job = |write: &'a Write| {
        let mut job = Job {
            palette,
            write,
            to: slots[write.slot],
            goal: slots[write.slot],
            by_material: false,
        };
        if let Some(own) = write.follows() {
            job.goal = job.follow(own);
        }
        job
    };
    Ok(palette.writes.iter().map(job).collect())
}

/// Paint every palette `colors` changes. Last of a seed's writes, so a
/// texture another feature copies (the child's tunics) is copied green,
/// and the mods' files (`modded`) are painted too. A mod's file skips the
/// check against the game's colors, and a paint it can't take (a model
/// without the game's material) is skipped and comes back as a note. A
/// model a mod draws in place of Link's, one of its own or another of the
/// game's, is painted as his and by material ([`bodies`]): where it has
/// no material of that name, the rest is painted and that's a note too.
pub fn write(builder: &mut ModBuilder, colors: &Colors, modded: &[String]) -> Result<Vec<String>> {
    let colors = with_followers(colors)?;
    // Before the models a mod may draw in Link's place are read: with no
    // color picked, nothing lands on them.
    if colors.is_empty() {
        return Ok(Vec::new());
    }
    let modded = |path: &str| modded.iter().any(|m| m == path);
    let mut notes = Vec::new();
    let mut skip = |path: &str, e: anyhow::Error| {
        log::warn!("Colors skipped {path}, a mod's file: {e:#}");
        notes.push(format!(
            "Colors: {path} skipped, its mod's version can't take the color"
        ));
    };
    let read = |p: &str| builder.read(p);
    let bodies = Bodies::read(&read);
    let mut by_file: BTreeMap<&str, Vec<(&Tex, Vec<Job>)>> = BTreeMap::new();
    let mut by_model: BTreeMap<&str, Vec<Job>> = BTreeMap::new();
    let mut on_drawn: BTreeMap<&str, Vec<Job>> = BTreeMap::new();
    let mut by_bundle: BTreeMap<&str, Vec<Job>> = BTreeMap::new();
    let mut by_archive: BTreeMap<&str, Vec<Job>> = BTreeMap::new();
    let (mut calls, mut skies) = (Vec::new(), Vec::new());
    for (id, picked) in &colors {
        for job in jobs(palette(id)?, picked)? {
            match (job.write.texture(), &job.write.kind) {
                (Some(texture), _) => {
                    let textures = by_file.entry(texture.path()).or_default();
                    let same = |t: &Tex| t.key() == texture.key() && t.mark() == texture.mark();
                    match textures.iter_mut().find(|(t, _)| same(t)) {
                        Some((_, jobs)) => jobs.push(job),
                        None => textures.push((texture, vec![job])),
                    }
                }
                (None, Kind::Param { models, .. }) => {
                    for model in models.paths() {
                        by_model.entry(model).or_default().push(job.clone());
                        if let Some(drawn) = bodies.instead_of(model) {
                            on_drawn.entry(drawn).or_default().push(job.clone());
                        }
                    }
                }
                (None, Kind::Vfx { bundle, .. }) => by_bundle.entry(bundle).or_default().push(job),
                (None, Kind::Layout { archive, .. }) => {
                    by_archive.entry(archive).or_default().push(job)
                }
                (None, Kind::Call { .. }) => calls.push(job),
                (None, Kind::Sky) => skies.push(job),
                (None, _) => unreachable!("a band or tint has a texture"),
            }
        }
    }
    icons::copy(&mut by_file, |path| builder.read(path).is_ok());
    let mut reach = Reach::new(&bodies);
    let own = bodies::land(&read, &colors, &mut by_file, &mut reach)?;
    for (path, textures) in &by_file {
        let touched = |(t, _): &&(&Tex, Vec<Job>)| {
            t.metal.is_some_and(modded)
                || t.copy.as_ref().is_some_and(|c| {
                    c.models.paths().into_iter().any(modded)
                        || c.aliases.iter().any(|(_, ms)| ms.iter().any(|m| modded(m)))
                })
        };
        let on_mod = modded(path) || textures.iter().any(|t| touched(&t));
        match paint_file(builder, path, textures, !modded(path), &reach) {
            Err(e) if on_mod => skip(path, e),
            done => done.with_context(|| path.to_string())?,
        }
    }
    dogs::souls(builder, &colors)?;
    bodies::write(builder, &own, &mut skip)?;
    // After the textures: a copy renames its texture in these models too.
    for (model, jobs) in &by_model {
        match paint_model(&builder.read(model)?, jobs, !modded(model)) {
            Ok(data) => builder.write(model, &data)?,
            Err(e) if modded(model) => skip(model, e),
            Err(e) => return Err(e.context(model.to_string())),
        }
    }
    for (model, jobs) in &on_drawn {
        let mut data = builder.read(model)?;
        let mut missed = None;
        for job in jobs {
            match paint_model(&data, std::slice::from_ref(job), false) {
                Ok(painted) => data = painted,
                Err(e) => missed = Some(e),
            }
        }
        builder.write(model, &data)?;
        if let Some(e) = missed {
            skip(model, e);
        }
    }
    for (bundle, jobs) in &by_bundle {
        match paint_bundle(&builder.read(bundle)?, jobs, !modded(bundle)) {
            Ok(data) => builder.write(bundle, &data)?,
            Err(e) if modded(bundle) => skip(bundle, e),
            Err(e) => return Err(e.context(bundle.to_string())),
        }
    }
    if !calls.is_empty() {
        match slashes::paint_calls(&builder.read(EFFECTS)?, &calls) {
            Ok(data) => builder.write(EFFECTS, &data)?,
            Err(e) if modded(EFFECTS) => skip(EFFECTS, e),
            Err(e) => return Err(e.context(EFFECTS)),
        }
    }
    if !skies.is_empty() {
        match sky::paint(&builder.read(SKY_PACK)?, &skies) {
            Ok((data, sizes)) => {
                builder.write(SKY_PACK, &data)?;
                for (file, old, new) in sizes {
                    builder.scale(&file, old, new)?;
                }
            }
            Err(e) if modded(SKY_PACK) => skip(SKY_PACK, e),
            Err(e) => return Err(e.context(SKY_PACK)),
        }
    }
    let romfs = builder.romfs();
    for (archive, jobs) in by_archive.iter().filter(|(a, _)| romfs.has(a)) {
        let game = romfs.read(archive)?;
        match paint_archive(&builder.read(archive)?, &game, jobs, !modded(archive)) {
            Ok(data) => builder.write(archive, &data)?,
            Err(e) if modded(archive) => skip(archive, e),
            Err(e) => return Err(e.context(archive.to_string())),
        }
    }
    Ok(notes)
}

/// The palette `id` always moves with, if any. A follower isn't offered
/// to pick: the brows go with the hair.
pub fn leader(id: &str) -> Option<&'static Palette> {
    let (_, leader) = catalog::FOLLOWS.iter().find(|(f, _)| *f == id)?;
    palette(leader).ok()
}

/// `colors` with each palette that follows another moved as its leader
/// moved, whatever it held: the brows with the hair, or vanilla with it.
fn with_followers(colors: &Colors) -> Result<Colors> {
    let mut out = colors.clone();
    for &(follower, leader) in catalog::FOLLOWS {
        out.remove(follower);
        let Some(picked) = colors.get(leader) else {
            continue;
        };
        let (leader, follower_palette) = (palette(leader)?, palette(follower)?);
        let to = picked.slots(leader)?[0];
        let first = oklch::follow(to, leader.vanilla[0], follower_palette.vanilla[0]);
        out.insert(follower.to_owned(), Picked::of(first));
    }
    Ok(out)
}

/// How far a param may sit from the color recorded, per channel.
const PARAM_SLACK: f32 = 0.002;

/// `model` with each of its param jobs written, each `checked` first
/// against the game's color (not on a mod's model).
fn paint_model(model: &[u8], jobs: &[Job], checked: bool) -> Result<Vec<u8>> {
    let mut data = model.to_vec();
    for job in jobs {
        let Kind::Param { material, hash, .. } = job.write.kind else {
            unreachable!("a model's jobs are params");
        };
        let material = material.name();
        let old = match checked {
            true => check_param(&data, job.write).with_context(|| job.palette.id)?,
            false => material_param(&data, material, hash)
                .with_context(|| format!("{material} {hash:016x}"))?,
        };
        data = set_material_param(&data, material, hash, param_value(job.goal, old))?;
    }
    Ok(data)
}

/// Fails unless `write`'s param in `model` holds the color recorded, and
/// returns what it holds.
fn check_param(model: &[u8], write: &Write) -> Result<[f32; 4]> {
    let Kind::Param {
        material,
        hash,
        vanilla,
        ..
    } = write.kind
    else {
        anyhow::bail!("not a param");
    };
    let material = material.name();
    let old =
        material_param(model, material, hash).with_context(|| format!("{material} {hash:016x}"))?;
    ensure!(
        old.iter()
            .zip(vanilla)
            .all(|(o, v)| (o - v).abs() <= PARAM_SLACK),
        "{material} {hash:016x} holds {:?} where {vanilla:?} was recorded",
        &old[..3]
    );
    Ok(old)
}

/// Fails unless `file`, one of those `write` changes, holds the color
/// recorded.
fn check_file(file: &[u8], write: &Write) -> Result<()> {
    match write.kind {
        Kind::Param { .. } => check_param(file, write).map(drop),
        Kind::Vfx { .. } => check_vfx(file, write, true).map(drop),
        Kind::Layout { .. } => check_layout(file, file, write, true).map(drop),
        Kind::Call { .. } => slashes::check_call(file, write),
        Kind::Sky => sky::check(file, write),
        Kind::Band { texture, .. } | Kind::Tint { texture, .. } => {
            check(&texture.texels(file)?.rgba, write)
        }
    }
}

/// The param that shows `goal` at the brightness `old` had: its color
/// from `goal`, its brightest channel from `old`. Black stays black.
fn param_value(goal: Color, old: [f32; 4]) -> [f32; 4] {
    let lin = paint::to_linear(goal);
    let top = lin.iter().copied().fold(0.0, f32::max);
    let keep = old[..3].iter().copied().fold(0.0, f32::max);
    let scale = if top > 0.0 { keep / top } else { 0.0 };
    [lin[0] * scale, lin[1] * scale, lin[2] * scale, old[3]]
}

/// How far a part's average may sit from the dump's before it's taken for
/// a different texture: a hue a few degrees, a channel a few steps.
const HUE_SLACK: f32 = 0.02;
const SV_SLACK: f32 = 0.04;
const RGB_SLACK: u8 = 6;

/// The textures in the file at `path`, each with its jobs: a file of one,
/// painted in place or as a copy for each of those it's shared by, or the
/// UI's atlas, whose textures are redrawn in turn and the file
/// written once (it's 64 MB).
fn paint_file(
    builder: &mut ModBuilder,
    path: &str,
    textures: &[(&Tex, Vec<Job>)],
    checked: bool,
    reach: &Reach,
) -> Result<()> {
    if textures.iter().all(|(t, _)| t.name.is_none()) {
        return textures
            .iter()
            .try_for_each(|(texture, jobs)| paint_texture(builder, texture, jobs, checked, reach));
    }
    let mut data = builder.read(path)?;
    for (texture, jobs) in textures {
        let mut rgba = texture.texels(&data)?.rgba;
        paint_jobs(&mut rgba, jobs, checked)?;
        data = texture.redrawn(&data, &rgba)?;
    }
    builder.write(path, &data)
}

fn paint_texture(
    builder: &mut ModBuilder,
    texture: &Tex,
    jobs: &[Job],
    checked: bool,
    reach: &Reach,
) -> Result<()> {
    let data = builder.read(texture.path())?;
    let drawn = painted(builder.romfs(), &data, jobs, checked)?;
    let copy = texture.copy.as_ref();
    let named: Vec<_> = (copy.iter())
        .flat_map(|c| c.names(texture.path()))
        .collect();
    let names = copy.map(|c| {
        let names = named.iter().map(|(a, ms)| (*a, reach.models(a, ms)));
        (c.mark, names.collect())
    });
    write_painted(builder, texture.path(), &drawn, names)?;
    if let Some(metal) = texture.metal {
        let data = builder.read(metal)?;
        let drawn = made_once::bytes(builder.romfs(), "matte", &[&data], || {
            let mut rgba = top_level(&data)?.rgba;
            paint::matte(&mut rgba);
            redraw(&data, &rgba, |_, _| false)
        })?;
        // A copied albedo's metal map is shared too, so it's copied with it.
        let models = copy.map_or(Vec::new(), |c| c.models.paths());
        let names = copy.map(|c| {
            (
                c.mark,
                vec![(name(metal), reach.models(name(metal), &models))],
            )
        });
        write_painted(builder, metal, &drawn, names)?;
    }
    Ok(())
}

/// A name a texture goes by, with the models that name it.
type Named<'a> = (&'a str, Vec<&'a str>);

/// A painted texture, written in place, or as a copy: each name its
/// models know it by (with its mark and the models) gets the copy under
/// its own marked name, renamed in those models. The file inside keeps
/// the copy's name: the texture table already serves one file under
/// another name.
fn write_painted(
    builder: &mut ModBuilder,
    path: &str,
    drawn: &[u8],
    copy: Option<(u8, Vec<Named>)>,
) -> Result<()> {
    let Some((mark, names)) = copy else {
        return builder.write(path, drawn);
    };
    let (name, to) = (name(path), marked(name(path), mark)?);
    let drawn = rename(drawn, name, &to)?;
    for (alias, models) in names {
        let alias_to = marked(alias, mark)?;
        let like = builder.read(path)?.len();
        builder.add_sized(&path.replace(name, &alias_to), &drawn, path, like)?;
        for model in models {
            let data = builder.read(model)?;
            builder.write(model, &rename(&data, alias, &alias_to)?)?;
        }
    }
    Ok(())
}

/// The texture file `data` with its `jobs` painted ([`paint_jobs`]).
fn painted(romfs: &Romfs, data: &[u8], jobs: &[Job], checked: bool) -> Result<Vec<u8>> {
    let asked: Vec<String> = jobs.iter().map(Job::asks).collect();
    let what = format!("painted, checked {checked}: {}", asked.join(", "));
    made_once::bytes(romfs, &what, &[data], || {
        let mut rgba = top_level(data)?.rgba;
        paint_jobs(&mut rgba, jobs, checked)?;
        redraw(data, &rgba, |_, _| false)
    })
}

/// Each of one texture's jobs `checked` against what `rgba` holds (not on
/// a mod's texture, which may be any color), then painted into it. The
/// seed and the app's preview both paint here.
fn paint_jobs(rgba: &mut [u8], jobs: &[Job], checked: bool) -> Result<()> {
    for job in jobs.iter().filter(|j| checked && !j.by_material) {
        check(rgba, job.write).with_context(|| job.palette.id)?;
    }
    let bands: Vec<Band> = jobs
        .iter()
        .filter_map(|j| match j.write.kind {
            Kind::Band { part, .. } => Some(Band {
                part,
                to: paint::hsv(j.goal),
            }),
            _ => None,
        })
        .collect();
    let tints: Vec<_> = jobs
        .iter()
        .filter_map(|j| match j.write.kind {
            Kind::Tint { part, lifts, .. } => Some((part, lifts, j)),
            _ => None,
        })
        .collect();
    if tints.is_empty() {
        paint::shift(rgba, &bands);
        return Ok(());
    }
    for (i, (part, ..)) in tints.iter().enumerate() {
        let others = tints[..i].iter().map(|(other, ..)| other);
        ensure!(
            (others.chain(bands.iter().map(|b| &b.part))).all(|other| other.apart(part)),
            "a tint shares its texels"
        );
    }
    let was = rgba.to_vec();
    paint::shift(rgba, &bands);
    for (part, lifts, job) in tints {
        let luma = match job.write.like {
            Some(like) => paint::luma(&like),
            None => mean_luma(&was, part),
        };
        match lifts {
            true => paint::dye_part(rgba, &was, part, job.goal, luma),
            false => paint::tint_part(rgba, &was, part, brightened(job.goal, luma)),
        }
    }
    Ok(())
}

/// Fails unless `write`'s part in `rgba` is the color the catalog
/// recorded: a newer dump is refused, not painted wrong.
fn check(rgba: &[u8], write: &Write) -> Result<()> {
    let want = write.vanilla().context("an effect has no one color")?;
    let got = measure(rgba, write)?;
    ensure!(
        matches(write, got, want),
        "the dump's color here is {} where {} was recorded",
        hex(got),
        hex(want)
    );
    Ok(())
}

/// What a write's part averages in `rgba`.
fn measure(rgba: &[u8], write: &Write) -> Result<Color> {
    match write.kind {
        Kind::Band { part, .. } => {
            let (h, s, v) = paint::mean(rgba, part).context("no texel in the band")?;
            Ok(paint::rgb(h, s, v))
        }
        Kind::Tint { part, .. } => Ok(mean(rgba, part)),
        Kind::Param { .. }
        | Kind::Vfx { .. }
        | Kind::Layout { .. }
        | Kind::Call { .. }
        | Kind::Sky => {
            anyhow::bail!("only a texture has texels")
        }
    }
}

fn matches(write: &Write, got: Color, want: Color) -> bool {
    match write.kind {
        Kind::Band { .. } => {
            let ((gh, gs, gv), (wh, ws, wv)) = (paint::hsv(got), paint::hsv(want));
            let dh = (gh - wh).rem_euclid(1.0);
            dh.min(1.0 - dh) <= HUE_SLACK
                && (gs - ws).abs() <= SV_SLACK
                && (gv - wv).abs() <= SV_SLACK
        }
        Kind::Tint { .. }
        | Kind::Param { .. }
        | Kind::Vfx { .. }
        | Kind::Layout { .. }
        | Kind::Call { .. }
        | Kind::Sky => got
            .iter()
            .zip(want)
            .all(|(g, w)| g.abs_diff(w) <= RGB_SLACK),
    }
}

/// The average color of `rgba`'s texels in `part`.
fn mean(rgba: &[u8], part: Part) -> Color {
    std::array::from_fn(|c| average(rgba, part, |px| px[c] as u32) as u8)
}

fn mean_luma(rgba: &[u8], part: Part) -> u32 {
    average(rgba, part, paint::luma)
}

fn average(rgba: &[u8], part: Part, of: impl Fn(&[u8]) -> u32) -> u32 {
    let (sum, n) =
        (part.texels(rgba)).fold((0u64, 0u64), |(sum, n), px| (sum + of(px) as u64, n + 1));
    (sum / n.max(1)) as u32
}

/// The tint that brings a part whose texels average `luma` to `goal`
/// on average: a tint scales by brightness, so a dark texture needs a
/// brighter one.
fn brightened(goal: Color, luma: u32) -> Color {
    goal.map(|c| (c as u32 * 255 / luma.max(1)).min(255) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_palette_has_a_unique_id_and_its_slots() {
        let mut ids: Vec<_> = PALETTES.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PALETTES.len());
        assert!(
            PALETTES
                .iter()
                .all(|p| !p.vanilla.is_empty() && !p.writes.is_empty())
        );
        for p in PALETTES {
            let slots = p.vanilla.len();
            let named = if slots == 1 { 0 } else { slots };
            assert_eq!(p.names.len(), named, "{} names each of its slots", p.id);
            for slot in 0..slots {
                assert!(
                    p.writes.iter().any(|w| w.slot == slot),
                    "{} slot {slot}",
                    p.id
                );
            }
            assert!(p.writes.iter().all(|w| w.slot < slots), "{}", p.id);
        }
        for &(follower, leader) in catalog::FOLLOWS {
            assert!(palette(follower).is_ok() && palette(leader).is_ok());
        }
    }

    #[test]
    fn a_param_keeps_its_brightest_channel() {
        let old = [0.5, 0.169, 0.0174, 1.0];
        let blue = param_value([0, 0, 255], old);
        assert_eq!(blue, [0.0, 0.0, 0.5, 1.0]);
        let grey = param_value([128, 128, 128], old);
        assert!(grey[..3].iter().all(|&c| (c - 0.5).abs() < 1e-6));
        assert_eq!(param_value([0, 0, 0], old), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_brows_always_follow_the_hair() {
        let hair = Picked::of([40, 60, 200]);
        let colors: Colors = [("hair".to_owned(), hair.clone())].into();
        let brows = with_followers(&colors).unwrap()["brows"].slots(palette("brows").unwrap());
        // The brows turn by the angle the hair turned.
        let hue = |c| oklch::lch(c).h;
        let turn = |to, from| (hue(to) - hue(from)).rem_euclid(1.0);
        let hair_turn = turn([40, 60, 200], palette("hair").unwrap().vanilla[0]);
        let brows_turn = turn(brows.unwrap()[0], palette("brows").unwrap().vanilla[0]);
        assert!(
            (brows_turn - hair_turn).abs() < 0.02,
            "{brows_turn} against {hair_turn}"
        );
        // A pick of their own, from an older config, gives way to the hair.
        let own = Picked::of([200, 20, 20]);
        let both: Colors = [("hair".to_owned(), hair), ("brows".to_owned(), own.clone())].into();
        assert_ne!(with_followers(&both).unwrap()["brows"], own);
        let alone: Colors = [("brows".to_owned(), own)].into();
        assert!(!with_followers(&alone).unwrap().contains_key("brows"));
    }

    #[test]
    fn a_dark_texture_takes_a_brighter_tint() {
        assert_eq!(brightened([100, 50, 20], 128), [199, 99, 39]);
        assert_eq!(brightened([200, 50, 20], 64), [255, 199, 79]);
    }

    /// A band and its metal map, a tint, a param, and a tint on a copy its
    /// models name in place of the game's.
    #[test]
    fn a_palette_paints_its_textures_and_params() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-colors");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let pink = [230, 80, 170];
        let gauntlets = ["silver-gauntlets", "gold-gauntlets"].map(|id| palette(id).unwrap());
        let picked = gauntlets.map(|p| (p.id.to_owned(), Picked::of(pink)));
        write(&mut builder, &picked.into(), &[]).unwrap();
        builder.finish().unwrap();
        let own = |path: &str| {
            let written = dir.join("romfs").join(path).exists();
            written.then(|| crate::game::read_built(&romfs, &dir, path))
        };
        let mut shown = shown::Painted::new(own);
        shown.all_show(gauntlets).unwrap();
        shown.icons_match(&romfs, gauntlets).unwrap();
        // A part takes the color itself, and its shine comes off.
        let gold = gauntlets[1].writes[0].texture().unwrap();
        let rgba = gold.texels(&own(gold.path()).unwrap()).unwrap().rgba;
        let hue = paint::hsv(pink).0;
        assert!(paint::mean(&rgba, (hue - 0.02, hue + 0.02)).is_some());
        assert!(own(gold.metal.unwrap()).is_some());
    }
}

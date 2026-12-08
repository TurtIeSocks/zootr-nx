//! Colors: a seed's palettes recolored, Link's tunics and gear first.
//! Romfs files only: the hook patch never differs by color. See
//! `superpowers/specs/2026-11-24-colors-design.md`.

pub mod bodies;
mod catalog;
pub mod files;
mod names;
pub use files::{LAYOUT_ARCHIVES, UPDATE_ONLY};
pub(crate) use oklch::{from_linear, to_linear};
pub mod model;
mod oklch;
pub mod paint;
mod pick;
pub mod preview;

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use ounce_formats::{
    ModBuilder, material_param, redraw, rename, set_material_param, top_level, vfx,
};

use bodies::{Bodies, Reach};
pub use catalog::{GREEN, Group, Kind, PALETTES, Palette, Write};
use files::Tex;
pub(crate) use names::{copies, marked, marked_kind, name, unvaried};
use paint::{Band, Color};
pub use pick::{
    Colors, Draft, Mode, Pick, Picked, args, draft, drawn, hex, parse_arg, parse_hex, resolve,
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

/// The files Colors reads, which the dump's cache extracts besides its
/// folders: the effect index too, which its tests check bundles against.
pub fn files() -> impl Iterator<Item = &'static str> {
    let writes = PALETTES.iter().flat_map(|p| p.writes).flat_map(|w| {
        let params: &[&str] = match &w.kind {
            Kind::Param { models, .. } => models,
            Kind::Vfx { bundle, .. } => std::slice::from_ref(bundle),
            Kind::Layout { archive, .. } => std::slice::from_ref(archive),
            _ => &[],
        };
        let texture = w.texture().into_iter().flat_map(|t| {
            let copies = t
                .copy
                .iter()
                .flat_map(|c| copies(t.path, c))
                .flat_map(|(_, m)| m.iter().copied());
            [t.path].into_iter().chain(t.metal).chain(copies)
        });
        texture.chain(params.iter().copied())
    });
    let models = PALETTES.iter().flat_map(|p| files::views(p.id));
    writes
        // A worn view's armor pack and Link's base pack are under Pack, a
        // subtree the dump extracts whole.
        .chain(models.flat_map(|v| v.models.iter().copied()))
        .chain([files::EFFECT_INDEX])
        .chain(files::LAYOUT_ARCHIVES)
}

/// The spoiler's section: each palette a seed changed and its colors.
/// Nothing for a seed in vanilla colors.
pub fn spoiler(colors: &Colors) -> String {
    let width = colors.keys().map(|id| id.len()).max().unwrap_or(0);
    let lines = colors.iter().map(|(id, p)| {
        let split = p.split.iter().map(|h| format!(" {h}")).collect::<String>();
        format!("  {id:<width$}  {}{split}\n", p.hex)
    });
    match colors.is_empty() {
        true => String::new(),
        false => format!("\nColors\n{}", lines.collect::<String>()),
    }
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
        if let Some(vanilla) = write.vanilla() {
            job.goal = job.follow(vanilla);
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
/// model a mod draws in place of Link's is painted as his, and by
/// material ([`bodies`]).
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
    let read = |p: &str| read(builder, p);
    let bodies = Bodies::read(&read);
    let mut by_file: BTreeMap<&str, Vec<(&Tex, Vec<Job>)>> = BTreeMap::new();
    let mut by_model: BTreeMap<&str, Vec<Job>> = BTreeMap::new();
    let mut by_bundle: BTreeMap<&str, Vec<Job>> = BTreeMap::new();
    let mut by_archive: BTreeMap<&str, Vec<Job>> = BTreeMap::new();
    for (id, picked) in &colors {
        for job in jobs(palette(id)?, picked)? {
            match (job.write.texture(), &job.write.kind) {
                (Some(texture), _) => {
                    let textures = by_file.entry(texture.path).or_default();
                    match textures.iter_mut().find(|(t, _)| t.key() == texture.key()) {
                        Some((_, jobs)) => jobs.push(job),
                        None => textures.push((texture, vec![job])),
                    }
                }
                (None, Kind::Param { models, .. }) => {
                    for model in models.iter().flat_map(|m| bodies.with_drawn(m)) {
                        by_model.entry(model).or_default().push(job.clone());
                    }
                }
                (None, Kind::Vfx { bundle, .. }) => by_bundle.entry(bundle).or_default().push(job),
                (None, Kind::Layout { archive, .. }) => {
                    by_archive.entry(archive).or_default().push(job)
                }
                (None, _) => unreachable!("a band or tint has a texture"),
            }
        }
    }
    let mut reach = Reach::new(&bodies);
    let own = bodies::land(&read, &colors, &mut by_file, &mut reach)?;
    for (path, textures) in &by_file {
        let touched = |(t, _): &&(&Tex, Vec<Job>)| {
            t.metal.is_some_and(modded)
                || t.copy.as_ref().is_some_and(|c| {
                    c.models.iter().any(|m| modded(m))
                        || c.aliases.iter().any(|(_, ms)| ms.iter().any(|m| modded(m)))
                })
        };
        let on_mod = modded(path) || textures.iter().any(|t| touched(&t));
        match paint_file(builder, path, textures, !modded(path), &reach) {
            Err(e) if on_mod => skip(path, e),
            done => done.with_context(|| path.to_string())?,
        }
    }
    for copied in &own {
        if let Err(e) = copied.paint(builder) {
            skip(&copied.path(), e);
        }
    }
    // After the textures: a copy renames its texture in these models too.
    for (model, jobs) in &by_model {
        match paint_model(&builder.read(model)?, jobs, !modded(model)) {
            Ok(data) => builder.write(model, &data)?,
            Err(e) if modded(model) => skip(model, e),
            Err(e) => return Err(e.context(model.to_string())),
        }
    }
    for (bundle, jobs) in &by_bundle {
        match paint_bundle(&builder.read(bundle)?, jobs) {
            Ok(data) => builder.write(bundle, &data)?,
            Err(e) if modded(bundle) => skip(bundle, e),
            Err(e) => return Err(e.context(bundle.to_string())),
        }
    }
    let release = crate::game::Release::of(builder.romfs().root());
    for (archive, jobs) in by_archive.iter().filter(|(a, _)| release.has(a)) {
        let game = builder.romfs().read(archive)?;
        match paint_archive(&builder.read(archive)?, &game, jobs) {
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

/// `bundle` with each of its effect jobs written, each checked first.
fn paint_bundle(bundle: &[u8], jobs: &[Job]) -> Result<Vec<u8>> {
    let mut data = bundle.to_vec();
    for job in jobs {
        let found = check_vfx(bundle, job.write).with_context(|| job.palette.id)?;
        for c in found {
            let Some(hue) = hue(c.value) else {
                continue;
            };
            let [r, g, b, _] = param_value(job.follow(hue), c.value);
            ounce_formats::set_rgb(&mut data, c.at, [r, g, b]);
        }
    }
    Ok(data)
}

/// `archive` with each of its layout jobs written, each checked first
/// against `game`, the archive as the game has it.
fn paint_archive(archive: &[u8], game: &[u8], jobs: &[Job]) -> Result<Vec<u8>> {
    let mut data = archive.to_vec();
    for job in jobs {
        let at = check_layout(archive, game, job.write).with_context(|| job.palette.id)?;
        let rgb = job.goal.map(|c| c as f32 / 255.0);
        for at in at {
            ounce_formats::set_rgb(&mut data, at, rgb);
        }
    }
    Ok(data)
}

/// Where the entries `write` changes are in `archive`: each one holding
/// its color in a layout it names, in every copy. Fails unless the layouts
/// `game` (the archive as the game has it) holds too have as many as
/// recorded, or when a layout's copies differ. A layout the seed added (the
/// Randomizer tab's page) is painted with the rest but not counted.
fn check_layout(archive: &[u8], game: &[u8], write: &Write) -> Result<Vec<usize>> {
    let Kind::Layout {
        prefix,
        vanilla,
        count,
        ..
    } = write.kind
    else {
        anyhow::bail!("not a layout");
    };
    let shows = |e: &&ounce_formats::layout::Entry| -> bool {
        (0..3).all(|i| (e.rgba[i] * 255.0).round() as u8 == vanilla[i])
    };
    let mut out = Vec::new();
    let mut per_layout = BTreeMap::new();
    let named = |n: &str| n.starts_with(prefix) && n.ends_with(LAYOUT);
    let games: BTreeSet<String> = (ounce_formats::copies_where(game, named)?.into_iter())
        .map(|(name, _)| name)
        .collect();
    let layouts = ounce_formats::copies_where(archive, named)?;
    for (name, copy) in layouts {
        let entries =
            ounce_formats::layout::palette(&archive[copy.clone()]).with_context(|| name.clone())?;
        let found: Vec<usize> = entries
            .iter()
            .filter(shows)
            .map(|e| copy.start + e.at)
            .collect();
        let first = *per_layout.entry(name.clone()).or_insert(found.len());
        ensure!(first == found.len(), "{name}'s copies differ");
        out.extend(found);
    }
    let got: usize = (per_layout.iter())
        .filter(|(name, _)| games.contains(*name))
        .map(|(_, n)| n)
        .sum();
    ensure!(
        got == count,
        "{} is in {got} entries of {prefix}* where {count} were recorded",
        hex(vanilla)
    );
    Ok(out)
}

/// A layout's file name ends so.
const LAYOUT: &str = ".buil";

/// The constants `write` changes in `bundle`: every one in its esets.
/// Fails when there's none, or their sum isn't the one recorded.
fn check_vfx(bundle: &[u8], write: &Write) -> Result<Vec<vfx::Constant>> {
    let Kind::Vfx { esets, sum, .. } = write.kind else {
        anyhow::bail!("not an effect");
    };
    let (got, found) = in_esets(bundle, esets)?;
    ensure!(!found.is_empty(), "no color in the esets {esets:?}");
    ensure!(
        got == sum,
        "the esets {esets:?} sum to {got:#010x} where {sum:#010x} was recorded"
    );
    Ok(found)
}

/// The color constants in `bundle`'s esets whose names start with one of
/// `esets`, and their sum: the crc32 of each one's descriptor hash and
/// floats, in file order.
pub fn in_esets(bundle: &[u8], esets: &[&str]) -> Result<(u32, Vec<vfx::Constant>)> {
    let within = |eset: &Option<String>| {
        let eset = eset.as_deref().unwrap_or_default();
        esets.iter().any(|e| eset.starts_with(e))
    };
    let found: Vec<_> = vfx::constants_by_eset(bundle)?
        .into_iter()
        .filter(|(eset, _)| within(eset))
        .map(|(_, c)| c)
        .collect();
    let bytes: Vec<u8> = found
        .iter()
        .flat_map(|c| {
            let floats = c.value.iter().flat_map(|v| v.to_le_bytes());
            c.hash.to_le_bytes().into_iter().chain(floats)
        })
        .collect();
    Ok((ounce_formats::crc32(&bytes), found))
}

/// An effect constant's hue, as sRGB at full brightness, or none for one
/// that isn't a color: grey, black, or below 0 in a channel.
fn hue(value: [f32; 4]) -> Option<Color> {
    let rgb = [value[0], value[1], value[2]];
    let top = rgb.iter().copied().fold(0.0, f32::max);
    if top <= 0.0 || rgb.iter().any(|&c| c < 0.0) {
        return None;
    }
    let hue = oklch::from_linear(rgb.map(|c| c / top));
    (!oklch::grey(hue)).then_some(hue)
}

/// The param that shows `goal` at the brightness `old` had: its color
/// from `goal`, its brightest channel from `old`. Black stays black.
fn param_value(goal: Color, old: [f32; 4]) -> [f32; 4] {
    let lin = oklch::to_linear(goal);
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
/// or the UI's atlas, whose textures are redrawn in turn and the file
/// written once (it's 64 MB).
fn paint_file(
    builder: &mut ModBuilder,
    path: &str,
    textures: &[(&Tex, Vec<Job>)],
    checked: bool,
    reach: &Reach,
) -> Result<()> {
    if let [(texture, jobs)] = textures
        && texture.name.is_none()
    {
        return paint_texture(builder, texture, jobs, checked, reach);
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
    let data = builder.read(texture.path)?;
    let mut rgba = top_level(&data)?.rgba;
    paint_jobs(&mut rgba, jobs, checked)?;
    let drawn = redraw(&data, &rgba, |_, _| false)?;
    let copy = texture.copy.as_ref();
    let names = copy.map(|c| {
        let names = copies(texture.path, c).map(|(a, ms)| (a, reach.models(a, ms)));
        (c.mark, names.collect())
    });
    write_painted(builder, texture.path, &drawn, names)?;
    if let Some(metal) = texture.metal {
        let data = builder.read(metal)?;
        let mut rgba = top_level(&data)?.rgba;
        paint::matte(&mut rgba);
        let drawn = redraw(&data, &rgba, |_, _| false)?;
        // A copied albedo's metal map is shared too, so it's copied with it.
        let names = copy.map(|c| {
            (
                c.mark,
                vec![(name(metal), reach.models(name(metal), c.models))],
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
        let like = read(builder, path)?.len();
        builder.add_sized(&path.replace(name, &alias_to), &drawn, path, like)?;
        for model in models {
            let data = builder.read(model)?;
            builder.write(model, &rename(&data, alias, &alias_to)?)?;
        }
    }
    Ok(())
}

/// `rel` as the seed has it: the builder's (a mod's or a write's), else
/// the game's, from the dump when the cache left it out (a texture only a
/// mod's model samples).
fn read(builder: &ModBuilder, rel: &str) -> Result<Vec<u8>> {
    builder
        .read(rel)
        .or_else(|e| crate::game::read_any(builder.romfs(), rel).map_err(|_| e))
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
            Kind::Band { hues, .. } => Some(Band {
                hues,
                to: paint::hsv(j.goal),
            }),
            _ => None,
        })
        .collect();
    let tints: Vec<_> = jobs
        .iter()
        .filter(|j| matches!(j.write.kind, Kind::Tint { .. }))
        .collect();
    ensure!(
        tints.is_empty() || (bands.is_empty() && tints.len() == 1),
        "a tint shares its texture"
    );
    paint::shift(rgba, &bands);
    if let [tint] = tints[..] {
        let color = brightened(tint.goal, mean_luma(rgba));
        paint::tint(rgba, color);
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

/// What a write's part averages in `rgba`: its band's texels, or every
/// texel for a tint.
fn measure(rgba: &[u8], write: &Write) -> Result<Color> {
    match write.kind {
        Kind::Band { hues, .. } => {
            let (h, s, v) = paint::mean(rgba, hues).context("no texel in the band")?;
            Ok(paint::rgb(h, s, v))
        }
        Kind::Tint { .. } => Ok(mean(rgba)),
        Kind::Param { .. } | Kind::Vfx { .. } | Kind::Layout { .. } => {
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
        Kind::Tint { .. } | Kind::Param { .. } | Kind::Vfx { .. } | Kind::Layout { .. } => got
            .iter()
            .zip(want)
            .all(|(g, w)| g.abs_diff(w) <= RGB_SLACK),
    }
}

/// The average color of `rgba`.
fn mean(rgba: &[u8]) -> Color {
    let n = (rgba.len() / 4).max(1) as u64;
    std::array::from_fn(|c| {
        let sum: u64 = rgba.chunks(4).map(|px| px[c] as u64).sum();
        (sum / n) as u8
    })
}

fn mean_luma(rgba: &[u8]) -> u32 {
    let n = (rgba.len() / 4).max(1) as u64;
    (rgba.chunks(4).map(|px| paint::luma(px) as u64).sum::<u64>() / n) as u32
}

/// The tint that brings a texture whose texels average `luma` to `goal`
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

    /// The menu text paints 1.0.0's layouts too, leaving out Zelda's
    /// Notes, which that build doesn't have.
    #[test]
    fn the_menu_text_paints_the_base_game_without_the_notes() {
        let Some(romfs) = crate::game::dev_dump_of(crate::game::Release::V100) else {
            return;
        };
        let dir = scratch::dir("zootr-colors-base");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let colors: Colors = [("ui-text".to_owned(), Picked::of([230, 80, 170]))].into();
        write(&mut builder, &colors, &[]).unwrap();
        let written = builder.finish().unwrap();
        assert!(written.iter().any(|w| w == files::COMMON_UI), "{written:?}");
        assert!(!written.iter().any(|w| w == files::NOTES_UI), "{written:?}");
    }

    /// Every palette paints: each texture rewritten in its color, a
    /// shared one as a copy Link's models name instead.
    #[test]
    fn every_palette_paints_its_textures() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-colors");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let pink = [230, 80, 170];
        let colors: Colors = PALETTES
            .iter()
            .map(|p| (p.id.to_owned(), Picked::of(pink)))
            .collect();
        write(&mut builder, &colors, &[]).unwrap();
        builder.finish().unwrap();
        let has = |data: &[u8], name: &str| data.windows(name.len()).any(|w| w == name.as_bytes());
        let mut pinked = std::collections::HashSet::new();
        for palette in PALETTES {
            for (i, w) in palette.writes.iter().enumerate() {
                if let Kind::Param {
                    models,
                    material,
                    hash,
                    vanilla,
                } = w.kind
                {
                    for model in models {
                        let data = crate::game::read_built(&romfs, &dir, model);
                        let got = material_param(&data, material, hash).unwrap();
                        // White (the hair's shine) stays white under a
                        // pick brighter than the slot's vanilla.
                        if vanilla != [1.0; 3] {
                            assert_ne!(got[..3], vanilla, "{} {model} {material}", palette.id);
                        }
                        // A follower (the brows) takes its leader's turn, not pink.
                        if i == 0 && leader(palette.id).is_none() {
                            let got = oklch::from_linear([got[0], got[1], got[2]]);
                            let near = (paint::hsv(got).0 - paint::hsv(pink).0).abs();
                            assert!(near < 0.03, "{} {material} is {got:?}", palette.id);
                        }
                    }
                    continue;
                }
                if let Kind::Vfx { bundle, .. } = w.kind {
                    let data = crate::game::read_built(&romfs, &dir, bundle);
                    assert!(
                        check_vfx(&data, w).is_err(),
                        "{} {bundle} is painted",
                        palette.id
                    );
                    // Some constant has its slot's hue and takes the
                    // slot's color: pink, or what follows pink.
                    let Kind::Vfx { esets, .. } = w.kind else {
                        unreachable!()
                    };
                    let (_, got) = in_esets(&data, esets).unwrap();
                    let slot = colors[palette.id].slots(palette).unwrap()[w.slot];
                    // A pale follower (Navi's light) is painted pale,
                    // which `hue` would call grey: read the hue as is.
                    let near = |c: &vfx::Constant| {
                        let rgb = [c.value[0], c.value[1], c.value[2]];
                        let top = rgb.iter().copied().fold(0.0, f32::max);
                        let h = oklch::from_linear(rgb.map(|c| c / top));
                        top > 0.0 && (paint::hsv(h).0 - paint::hsv(slot).0).abs() < 0.03
                    };
                    if got.iter().any(near) {
                        pinked.insert(palette.id);
                    }
                    continue;
                }
                if let Kind::Layout { archive, .. } = w.kind {
                    // Each entry moved off vanilla holds the write's goal:
                    // its slot's color, or what follows it.
                    let data = crate::game::read_built(&romfs, &dir, archive);
                    let game = romfs.read(archive).unwrap();
                    assert!(
                        check_layout(&data, &game, w).is_err(),
                        "{} {archive} is painted",
                        palette.id
                    );
                    let vanilla = check_layout(&game, &game, w).unwrap();
                    let goal = jobs(palette, &colors[palette.id]).unwrap()[i].goal;
                    for at in vanilla {
                        let got: [f32; 3] = std::array::from_fn(|i| {
                            let at = at + 4 * i;
                            f32::from_le_bytes(data[at..at + 4].try_into().unwrap())
                        });
                        assert_eq!(
                            got.map(|c| (c * 255.0).round() as u8),
                            goal,
                            "{}",
                            palette.id
                        );
                    }
                    continue;
                }
                let texture = w.texture().unwrap();
                let path = match &texture.copy {
                    None => texture.path.to_owned(),
                    Some(copy) => {
                        let name = name(texture.path);
                        for (alias, models) in copies(texture.path, copy) {
                            let to = marked(alias, copy.mark).unwrap();
                            let path = texture.path.replace(name, &to);
                            assert!(dir.join("romfs").join(&path).exists(), "{path} is written");
                            for model in models {
                                let data = crate::game::read_built(&romfs, &dir, model);
                                assert!(
                                    has(&data, &to) && !has(&data, alias),
                                    "{model} names {to}"
                                );
                            }
                        }
                        if let Some(metal) = texture.metal {
                            let to = marked(super::name(metal), copy.mark).unwrap();
                            assert!(
                                dir.join("romfs")
                                    .join(metal.replace(super::name(metal), &to))
                                    .exists()
                            );
                            assert!(
                                !dir.join("romfs").join(metal).exists(),
                                "{metal} is left alone"
                            );
                            for model in copy.models {
                                let data = crate::game::read_built(&romfs, &dir, model);
                                assert!(has(&data, &to), "{model} names {to}");
                            }
                        }
                        let to = marked(name, copy.mark).unwrap();
                        assert!(
                            !dir.join("romfs").join(texture.path).exists(),
                            "{name} is left alone"
                        );
                        texture.path.replace(name, &to)
                    }
                };
                let built = crate::game::read_built(&romfs, &dir, &path);
                let rgba = texture.texels(&built).unwrap().rgba;
                let vanilla = texture
                    .texels(&romfs.read(texture.path).unwrap())
                    .unwrap()
                    .rgba;
                assert_ne!(rgba, vanilla, "{} {path} is painted", palette.id);
                if let (0, Kind::Band { .. }) = (i, &w.kind) {
                    // The palette's first part takes the color itself.
                    let pink_hue = paint::hsv(pink).0;
                    let near = (pink_hue - 0.02, pink_hue + 0.02);
                    assert!(paint::mean(&rgba, near).is_some(), "{} {path}", palette.id);
                }
            }
        }
        for palette in PALETTES.iter().filter(|p| p.group == Group::Effects) {
            let vfx = |w: &Write| matches!(w.kind, Kind::Vfx { .. });
            let vfx = palette.writes.iter().any(vfx);
            assert!(
                !vfx || pinked.contains(palette.id),
                "{} takes pink",
                palette.id
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// Every effect write paints a bundle the game loads: `static`, or one
    /// its index lists. A bundle it doesn't list is a stale copy, and a
    /// write there never shows.
    #[test]
    fn every_effect_bundle_is_loaded() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let index = romfs.read(files::EFFECT_INDEX).unwrap();
        let index = ounce_formats::Byml::from_binary(&index).unwrap();
        let listed = index.as_map().unwrap()["BinaryDict"].as_map().unwrap();
        for palette in PALETTES {
            for w in palette.writes {
                let Kind::Vfx { bundle, .. } = w.kind else {
                    continue;
                };
                let owner = bundle.strip_prefix("Effect/").unwrap();
                let owner = owner.split('.').next().unwrap();
                assert!(
                    bundle == files::STATIC_FX || listed.contains_key(owner),
                    "{} paints {bundle}, which the game never loads",
                    palette.id
                );
            }
        }
    }

    /// A layout the seed adds, as the Randomizer tab's page copies Key
    /// Items', is painted with the game's own, which alone are counted.
    #[test]
    fn a_layout_the_seed_adds_is_painted_but_not_counted() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = romfs.read(files::COMMON_UI).unwrap();
        let source = format!("{}.buil", crate::known::menu::KEY_ITEMS_LAYOUT.get());
        let copies = ounce_formats::copies(&game, &source).unwrap();
        let layout = &game[copies[0].clone()];
        let added =
            ounce_formats::add_file(&game, "FakeMenu_00.buil", layout, copies.len()).unwrap();
        let writes = palette("ui-text").unwrap().writes.iter();
        let common = writes.filter(
            |w| matches!(w.kind, Kind::Layout { archive, .. } if archive == files::COMMON_UI),
        );
        let mut checked = 0;
        for write in common {
            let theirs = check_layout(&game, &game, write).unwrap();
            let all = check_layout(&added, &game, write).unwrap();
            assert!(all.len() > theirs.len(), "the added layout is painted too");
            checked += 1;
        }
        assert!(checked > 0, "ui-text paints the Common layouts");
    }

    /// Every write finds its part in the dump as recorded, and every
    /// palette paints without error.
    #[test]
    fn every_write_finds_its_vanilla_color() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut wrong = Vec::new();
        for palette in PALETTES {
            for write in palette.writes {
                if let Kind::Param { models, .. } = write.kind {
                    for model in models {
                        let checked = check_param(&romfs.read(model).unwrap(), write);
                        if let Err(e) = checked {
                            wrong.push(format!("{} {model}: {e:#}", palette.id));
                        }
                    }
                    continue;
                }
                if let Kind::Vfx { bundle, .. } = write.kind {
                    if let Err(e) = check_vfx(&romfs.read(bundle).unwrap(), write) {
                        wrong.push(format!("{} {bundle}: {e:#}", palette.id));
                    }
                    continue;
                }
                if let Kind::Layout { archive, .. } = write.kind {
                    let game = romfs.read(archive).unwrap();
                    if let Err(e) = check_layout(&game, &game, write) {
                        wrong.push(format!("{} {archive}: {e:#}", palette.id));
                    }
                    continue;
                }
                let texture = write.texture().unwrap();
                let path = texture.name.unwrap_or(texture.path);
                let rgba = texture
                    .texels(&romfs.read(texture.path).unwrap())
                    .unwrap()
                    .rgba;
                match measure(&rgba, write) {
                    Ok(got) if matches(write, got, write.vanilla().unwrap()) => {}
                    Ok(got) => wrong.push(format!("{} {path}: {}", palette.id, hex(got))),
                    Err(e) => wrong.push(format!("{} {path}: {e}", palette.id)),
                }
            }
        }
        assert!(wrong.is_empty(), "measured:\n{}", wrong.join("\n"));
    }
}

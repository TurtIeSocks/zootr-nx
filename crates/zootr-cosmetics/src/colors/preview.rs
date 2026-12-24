//! The app's preview of a palette: one of its game textures, painted as
//! the seed paints it, small enough to redraw as the picker moves, or a
//! sphere lit with a material's colors where the palette writes params.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use ounce_formats::Texture;
use ounce_romfs::Romfs;

use super::bodies::Bodies;
use super::files::{Tex, TexKey, stem};
use super::paint::{self, Part};
use super::{EFFECTS, Kind, PALETTES, Palette, Picked, SKY_PACK, jobs, model, paint_jobs, palette};
use crate::textures;

/// The longest side of a preview, in pixels.
pub const SIZE: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The texture as the seed writes it.
    Paint,
    /// The same, with every texel the palette leaves alone greyed, so a
    /// player sees what changes (the Hylian Shield's bird stays red).
    Changes,
}

/// One picture a palette previews on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    /// A texture it paints.
    Texture(TexKey),
    /// A material whose params it writes, shown as a lit sphere.
    Material(&'static str),
}

/// What `palette` previews on, each once, in catalog order: its textures,
/// then its materials.
pub fn sheets(palette: &Palette) -> Vec<Sheet> {
    let mut out = Vec::new();
    for w in palette.writes {
        let sheet = match (w.texture(), &w.kind) {
            (Some(t), _) => Sheet::Texture(t.key()),
            (None, Kind::Param { material, .. }) => Sheet::Material(material.name()),
            // An effect previews on a canvas the app draws.
            (None, Kind::Vfx { .. }) => continue,
            // A slash or a sky shows as its color.
            (None, Kind::Call { .. } | Kind::Sky) => continue,
            // The HUD previews on a mock the app draws.
            (None, Kind::Layout { .. }) => continue,
            (None, _) => unreachable!("a band or tint has a texture"),
        };
        if !out.contains(&sheet) {
            out.push(sheet);
        }
    }
    out.sort_by_key(|s| matches!(s, Sheet::Material(_)));
    out
}

/// Where a texture a palette paints comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Game,
    /// An on mod's, which a seed paints unless the build can't redraw
    /// its format.
    Mod {
        redraws: bool,
    },
}

/// The textures previews start from, as the game or the on mods (the
/// romfs's layers) have them, each decoded once: the ones palettes paint,
/// and the others a model's shapes name.
#[derive(Default)]
pub struct Previews {
    painted: Mutex<HashMap<TexKey, (Arc<Texture>, Source)>>,
    others: Mutex<HashMap<String, Arc<Texture>>>,
    /// Each palette's textures by material ([`super::bodies::landed`]).
    landed: Mutex<HashMap<&'static str, Arc<Landed>>>,
}

type Landed = Vec<(String, &'static super::Write, bool)>;

impl Previews {
    fn vanilla(&self, romfs: &Romfs, texture: &Tex) -> Result<(Arc<Texture>, Source)> {
        if let Some(kept) = self.painted.lock().unwrap().get(&texture.key()) {
            return Ok(kept.clone());
        }
        let data = romfs.read(texture.path())?;
        let source = match romfs.layer_of(texture.path()) {
            None => Source::Game,
            Some(_) => Source::Mod {
                redraws: ounce_formats::format(&data).is_ok_and(ounce_formats::redraws),
            },
        };
        let kept = (Arc::new(texture.texels(&data)?), source);
        (self.painted.lock().unwrap()).insert(texture.key(), kept.clone());
        Ok(kept)
    }

    /// Each file of `palette`'s an on mod has that a seed leaves as the
    /// mod has it, since the build can't paint it: a texture in a format
    /// it doesn't redraw, a model without the material, effects or a menu
    /// with none of the palette's colors.
    pub fn unpainted(&self, romfs: &Romfs, palette: &Palette) -> Result<Vec<String>> {
        // A mod's file `paints` fails on.
        let refused = |path: &str, paints: &dyn Fn(&[u8]) -> Result<()>| {
            romfs.layer_of(path).is_some() && romfs.read(path).is_ok_and(|d| paints(&d).is_err())
        };
        let mut out = Vec::new();
        for write in palette.writes {
            let path = match (write.texture(), &write.kind) {
                (Some(t), _) => {
                    let skipped = self.vanilla(romfs, t)?.1 == Source::Mod { redraws: false };
                    skipped.then_some(t.path())
                }
                (
                    None,
                    Kind::Param {
                        models,
                        material,
                        hash,
                        ..
                    },
                ) => models.paths().into_iter().find(|m| {
                    refused(m, &|d| {
                        ounce_formats::material_param(d, material.name(), *hash).map(drop)
                    })
                }),
                (None, Kind::Vfx { bundle, .. }) => {
                    let paints = |d: &[u8]| super::check_vfx(d, write, false).map(drop);
                    refused(bundle, &paints).then_some(*bundle)
                }
                (None, Kind::Layout { archive, .. }) => {
                    let paints = |d: &[u8]| super::check_layout(d, d, write, false).map(drop);
                    refused(archive, &paints).then_some(*archive)
                }
                (None, Kind::Call { .. }) => {
                    let paints = |d: &[u8]| super::slashes::tint_of(d, write).map(drop);
                    refused(EFFECTS, &paints).then_some(EFFECTS)
                }
                (None, Kind::Sky) => {
                    let paints = |d: &[u8]| super::sky::check(d, write);
                    refused(SKY_PACK, &paints).then_some(SKY_PACK)
                }
                (None, _) => unreachable!("a band or tint has a texture"),
            };
            if let Some(path) = path.filter(|p| !out.iter().any(|o| o == p)) {
                out.push(path.to_owned());
            }
        }
        Ok(out)
    }

    /// View `view` of palette `id` as [`model::mesh`] gives it, with its
    /// albedos' names, those textures read and kept ([`Previews::fetch`]).
    pub fn model(
        &self,
        romfs: &Romfs,
        game: &Path,
        id: &str,
        view: usize,
    ) -> Result<(Vec<u8>, Vec<String>)> {
        let (mesh, albedos) = model::mesh(romfs, id, view)?;
        self.fetch(romfs, game, &albedos)?;
        Ok((mesh, albedos))
    }

    /// Reads each texture `names` lists that no palette paints and isn't
    /// kept yet, in one walk of the dump at `game`: a model's albedos.
    /// One the dump doesn't have is left out.
    pub fn fetch(&self, romfs: &Romfs, game: &Path, names: &[String]) -> Result<()> {
        let mut wanted: Vec<&str> = {
            let kept = self.others.lock().unwrap();
            (names.iter())
                .filter(|n| !kept.contains_key(*n) && painted_as(n).is_none())
                .map(String::as_str)
                .collect()
        };
        // An on mod's own first, then the rest from the game.
        for name in wanted.clone() {
            let rel = textures::path(name);
            if romfs.layer_of(&rel).is_some() {
                let texture = ounce_formats::top_level(&romfs.read(&rel)?)?;
                (self.others.lock().unwrap()).insert(name.to_owned(), Arc::new(texture));
                wanted.retain(|n| *n != name);
            }
        }
        if wanted.is_empty() {
            return Ok(());
        }
        let named = |path: &str| -> Option<String> {
            let stem = stem(path)?;
            wanted.contains(&stem).then(|| stem.to_owned())
        };
        crate::game::each_where(
            game,
            |p| named(p).is_some(),
            |path, data| {
                let stem = named(&path).expect("kept by its name");
                let texture = ounce_formats::top_level(&romfs.dicts().decompress(&path, &data)?)?;
                (self.others.lock().unwrap()).insert(stem, Arc::new(texture));
                Ok(())
            },
        )
    }

    /// Texture `name` as palette `id` paints it with `picked` (vanilla
    /// when it isn't one of the palette's), as a PNG at most `SIZE` a
    /// side. One no palette paints must have been fetched.
    pub fn albedo(
        &self,
        romfs: &Romfs,
        id: &str,
        name: &str,
        picked: Option<&Picked>,
    ) -> Result<Vec<u8>> {
        let palette = palette(id)?;
        let mut mine = false;
        let (vanilla, mut rgba) = match painted_as(name) {
            Some(texture) => {
                mine = (palette.writes.iter().filter_map(|w| w.texture()))
                    .any(|t| t.key() == texture.key());
                self.painted(romfs, palette, texture, picked.filter(|_| mine))?
            }
            None => {
                let kept = self.others.lock().unwrap().get(name).cloned();
                let kept = kept.with_context(|| format!("no texture {name} fetched"))?;
                let rgba = kept.rgba.clone();
                (kept, rgba)
            }
        };
        // A texture the palette lands on by material, as the seed paints
        // it: on top of what other palettes paint there by name, unless
        // this one already does.
        if let Some(picked) = picked.filter(|_| !mine) {
            let landed = self.landed(romfs, palette);
            let here = |w: &super::Write| {
                (landed.iter()).any(|(t, l, redraws)| {
                    *redraws && std::ptr::eq(*l, w) && super::preview::file_name(t) == name
                })
            };
            let jobs: Vec<_> = (jobs(palette, picked)?.into_iter())
                .filter(|j| here(j.write))
                .map(|j| super::Job {
                    by_material: true,
                    ..j
                })
                .collect();
            paint_jobs(&mut rgba, &jobs, false)?;
        }
        // An albedo keeps its alpha (hair ends cut out); a mask is read by
        // its channels, so it shows opaque.
        let alpha = super::model::is_albedo(name);
        crate::pictures::png(&shrink(&rgba, vanilla.width, vanilla.height, alpha))
    }

    fn landed(&self, romfs: &Romfs, palette: &'static Palette) -> Arc<Landed> {
        let mut kept = self.landed.lock().unwrap();
        let landed = kept.entry(palette.id);
        landed
            .or_insert_with(|| {
                let bodies = Bodies::read(&|p: &str| romfs.read(p));
                Arc::new(super::bodies::landed(romfs, &bodies, palette))
            })
            .clone()
    }

    /// `texture`'s texels as the game or a mod has them, and the same
    /// painted by `palette`'s writes on it with `picked`, or as they are
    /// without (or where a seed can't paint the mod's).
    fn painted(
        &self,
        romfs: &Romfs,
        palette: &Palette,
        texture: &Tex,
        picked: Option<&Picked>,
    ) -> Result<(Arc<Texture>, Vec<u8>)> {
        let (vanilla, source) = self.vanilla(romfs, texture)?;
        let mut rgba = vanilla.rgba.clone();
        if let Some(picked) = picked.filter(|_| source != Source::Mod { redraws: false }) {
            let here = jobs(palette, picked)?.into_iter();
            let here: Vec<_> = here
                .filter(|j| j.write.texture().is_some_and(|t| t.key() == texture.key()))
                .collect();
            paint_jobs(&mut rgba, &here, source == Source::Game)?;
        }
        Ok((vanilla, rgba))
    }

    /// Why `palette` can't be painted on this dump, if it can't: a write
    /// whose part isn't the color the catalog recorded (a newer dump).
    /// An on mod's files aren't the game's, so they aren't checked: the
    /// build paints them as they are ([`Previews::unpainted`]).
    pub fn check(&self, romfs: &Romfs, palette: &Palette) -> Result<()> {
        let game = |rel: &str| romfs.layer_of(rel).is_none() && romfs.has(rel);
        for write in palette.writes {
            match (write.texture(), &write.kind) {
                (Some(t), _) => {
                    if let (vanilla, Source::Game) = self.vanilla(romfs, t)? {
                        super::check(&vanilla.rgba, write)?;
                    }
                }
                (None, Kind::Param { models, .. }) => {
                    for model in models.paths().into_iter().filter(|m| game(m)) {
                        super::check_param(&romfs.read(model)?, write)?;
                    }
                }
                (None, Kind::Vfx { bundle, .. }) if !game(bundle) => {}
                (None, Kind::Call { .. }) if !game(EFFECTS) => {}
                (None, Kind::Sky) if !game(SKY_PACK) => {}
                (None, Kind::Layout { archive, .. }) if !game(archive) => {}
                (None, Kind::Vfx { bundle, .. }) => {
                    super::check_vfx(&romfs.read(bundle)?, write, true)?;
                }
                (None, Kind::Call { .. }) => {
                    super::slashes::check_call(&romfs.read(EFFECTS)?, write)?;
                }
                (None, Kind::Sky) => super::sky::check(&romfs.read(SKY_PACK)?, write)?,
                (None, Kind::Layout { archive, .. }) => {
                    let game = romfs.read(archive)?;
                    super::check_layout(&game, &game, write, true)?;
                }
                (None, _) => unreachable!("a band or tint has a texture"),
            }
        }
        Ok(())
    }

    /// `id`'s sheet number `sheet` as a PNG, at most `SIZE` a side:
    /// painted with `picked`, or vanilla without one.
    pub fn png(
        &self,
        romfs: &Romfs,
        id: &str,
        sheet: usize,
        picked: Option<&Picked>,
        view: View,
    ) -> Result<Vec<u8>> {
        let palette = palette(id)?;
        let key = match sheets(palette).get(sheet) {
            Some(Sheet::Texture(key)) => *key,
            Some(Sheet::Material(material)) => {
                return crate::pictures::png(&sphere(&material_colors(palette, material, picked)?));
            }
            None => anyhow::bail!("{id} has no sheet {sheet}"),
        };
        let texture = palette
            .writes
            .iter()
            .filter_map(|w| w.texture())
            .find(|t| t.key() == key)
            .expect("a sheet is one of its palette's textures");
        let (vanilla, mut rgba) = self.painted(romfs, palette, texture, picked)?;
        if vanilla.height <= GRADIENT {
            // A gradient (the hair's) reads better on a sphere than as a strip.
            let row = rgba[..vanilla.width * 4].chunks(4);
            let ramp: Vec<_> = row
                .map(|px| paint::to_linear([px[0], px[1], px[2]]))
                .collect();
            return crate::pictures::png(&sphere(&ramp));
        }
        if view == View::Changes {
            grey_unchanged(&mut rgba, &vanilla.rgba, palette, key);
        }
        // UI art is drawn over the game by its alpha.
        let small = shrink(&rgba, vanilla.width, vanilla.height, texture.is_ui());
        crate::pictures::png(&small)
    }
}

/// Every texture some palette paints.
fn painted_textures() -> impl Iterator<Item = &'static Tex> {
    (PALETTES.iter().flat_map(|p| p.writes)).filter_map(|w| w.texture())
}

/// The texture some palette paints that a model names `name`: its file
/// is `Tex/<name>.bntx.zs`.
fn painted_as(name: &str) -> Option<&'static Tex> {
    painted_textures().find(|t| t.stem() == Some(name))
}

/// The name of the file a model's texture name `name` reads: its own, or
/// the one the texture table points it at (child Link's hair is Link's).
pub fn file_name(name: &str) -> &str {
    let aliased = painted_textures()
        .find(|t| (t.copy.as_ref()).is_some_and(|c| c.aliases.iter().any(|(a, _)| *a == name)));
    aliased.and_then(Tex::stem).unwrap_or(name)
}

/// Every texel no write of `palette` on `key` moves, greyed and dimmed.
fn grey_unchanged(rgba: &mut [u8], vanilla: &[u8], palette: &Palette, key: TexKey) {
    let parts: Vec<Part> = (palette.writes.iter())
        .filter_map(|w| match w.kind {
            Kind::Band { texture, part, .. } | Kind::Tint { texture, part, .. } => {
                (texture.key() == key).then_some(part)
            }
            _ => None,
        })
        .collect();
    let texels = rgba.chunks_mut(4).zip(vanilla.chunks(4));
    for (at, (px, was)) in paint::heights(vanilla.len()).zip(texels) {
        if !parts.iter().any(|p| p.take(was, at).is_some()) {
            let dim = (paint::luma(px) / 4) as u8;
            px[..3].copy_from_slice(&[dim; 3]);
        }
    }
}

/// The colors `palette` writes to `material`, as `picked` sets them or
/// vanilla without a pick, in linear light.
fn material_colors(
    palette: &Palette,
    material: &str,
    picked: Option<&Picked>,
) -> Result<Vec<[f32; 3]>> {
    let on = |kind: &Kind| matches!(kind, Kind::Param { material: m, .. } if m.name() == material);
    let goals: Vec<_> = match picked {
        Some(picked) => {
            let here = jobs(palette, picked)?
                .into_iter()
                .filter(|j| on(&j.write.kind));
            here.map(|j| j.goal).collect()
        }
        None => palette
            .writes
            .iter()
            .filter(|w| on(&w.kind))
            .filter_map(|w| w.vanilla())
            .collect(),
    };
    Ok(goals.into_iter().map(paint::to_linear).collect())
}

/// The tallest texture shown as a gradient on a sphere: a LUT.
const GRADIENT: usize = 16;

/// Where the sphere's light comes from: up, left and toward the viewer.
const LIGHT: [f32; 3] = [-0.45, 0.55, 0.7];

/// A sphere `SIZE` across lit by `LIGHT`, its shading running through
/// `colors` from the darkest in shadow to the brightest in the light,
/// with a white glint. On a dark ground, so a pale gem still reads.
fn sphere(colors: &[[f32; 3]]) -> Texture {
    let mut ramp = colors.to_vec();
    let luma = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    ramp.sort_by(|a, b| luma(a).total_cmp(&luma(b)));
    let norm = LIGHT.iter().map(|v| v * v).sum::<f32>().sqrt();
    let light = LIGHT.map(|v| v / norm);
    let r = SIZE as f32 / 2.0 - 4.0;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (nx, ny) = (
                (x as f32 + 0.5 - SIZE as f32 / 2.0) / r,
                (SIZE as f32 / 2.0 - y as f32 - 0.5) / r,
            );
            let d2 = nx * nx + ny * ny;
            let lin = if d2 > 1.0 {
                [0.012; 3]
            } else {
                let n = [nx, ny, (1.0 - d2).sqrt()];
                let lit = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
                let glint = lit.powi(40) * 0.6;
                ramp_at(&ramp, 0.15 + 0.85 * lit).map(|c| c + glint)
            };
            rgba.extend(paint::from_linear(lin));
            rgba.push(255);
        }
    }
    Texture {
        name: String::new(),
        width: SIZE,
        height: SIZE,
        rgba,
    }
}

/// `ramp` read at `t` from 0 to 1, blending its neighbours; grey if empty.
fn ramp_at(ramp: &[[f32; 3]], t: f32) -> [f32; 3] {
    match ramp {
        [] => [0.2; 3],
        [only] => only.map(|c| c * t),
        _ => {
            let at = t.clamp(0.0, 1.0) * (ramp.len() - 1) as f32;
            let (i, f) = (at.floor() as usize, at.fract());
            let (a, b) = (ramp[i], ramp[(i + 1).min(ramp.len() - 1)]);
            std::array::from_fn(|c| a[c] + (b[c] - a[c]) * f)
        }
    }
}

/// `rgba` scaled down by whole steps until it fits `SIZE`, each pixel the
/// average of the block it covers, opaque so an atlas reads plainly.
fn shrink(rgba: &[u8], width: usize, height: usize, alpha: bool) -> Texture {
    let step = width.max(height).div_ceil(SIZE).max(1);
    let (w, h) = (width.div_ceil(step), height.div_ceil(step));
    let mut out = vec![255; w * h * 4];
    // A UI texture's alpha is where it shows; a model albedo's is
    // something else, so it shows opaque.
    let channels = if alpha { 4 } else { 3 };
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut n) = ([0u32; 4], 0);
            for sy in y * step..((y + 1) * step).min(height) {
                for sx in x * step..((x + 1) * step).min(width) {
                    let at = (sy * width + sx) * 4;
                    (0..channels).for_each(|c| sum[c] += rgba[at + c] as u32);
                    n += 1;
                }
            }
            let at = (y * w + x) * 4;
            (0..channels).for_each(|c| out[at + c] = (sum[c] / n) as u8);
        }
    }
    Texture {
        name: String::new(),
        width: w,
        height: h,
        rgba: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_shrinks_by_whole_steps_to_fit() {
        let (w, h) = (600, 300);
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| [(i % 2 * 200) as u8, 10, 20, 0])
            .collect();
        let small = shrink(&rgba, w, h, false);
        assert_eq!((small.width, small.height), (200, 100));
        // A 3x3 block of columns 0, 200, 0 averages 66, opaque.
        assert_eq!(small.rgba[0], 66);
        assert_eq!(&small.rgba[1..4], &[10, 20, 255]);
    }

    #[test]
    fn a_ui_texture_keeps_its_alpha_as_it_shrinks() {
        let (w, h) = (600, 300);
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| [10, 20, 30, (i % 2 * 255) as u8])
            .collect();
        let small = shrink(&rgba, w, h, true);
        // A 3x3 block of alphas 0, 255, 0 averages 85.
        assert_eq!(&small.rgba[..4], &[10, 20, 30, 85]);
    }

    #[test]
    fn each_sheet_is_listed_once() {
        let sword = palette("kokiri-sword").unwrap();
        assert_eq!(sword.writes.len(), 3);
        // Its model's texture, painted twice, then its icon.
        assert_eq!(sheets(sword).len(), 2);
        assert_eq!(sheets(palette("kokiri-tunic").unwrap()).len(), 9);
        let brows = sheets(palette("brows").unwrap());
        assert_eq!(brows[0], Sheet::Material(super::super::files::EYEBROW));
        assert_eq!(sheets(palette("hair").unwrap()).len(), 3);
    }

    #[test]
    fn a_sphere_is_lit_through_its_colors() {
        let dark = [0.02, 0.0, 0.0];
        let bright = [0.9, 0.1, 0.1];
        let ball = sphere(&[bright, dark]);
        let px = |x: usize, y: usize| &ball.rgba[(y * SIZE + x) * 4..][..3];
        let (lit, shade) = (px(SIZE / 3, SIZE / 3), px(SIZE * 3 / 4, SIZE * 3 / 4));
        assert!(lit[0] > shade[0] + 60, "{lit:?} {shade:?}");
        assert!(lit[0] > lit[1] && lit[0] > lit[2]);
        assert_eq!(px(1, 1), px(SIZE - 2, 2), "the ground is flat");
    }

    #[test]
    fn every_palette_previews_each_texture_in_both_views() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let previews = Previews::default();
        let pink = Picked::of([220, 60, 160]);
        for palette in super::super::PALETTES {
            for t in 0..sheets(palette).len() {
                let vanilla = previews
                    .png(&romfs, palette.id, t, None, View::Paint)
                    .unwrap();
                let painted = previews.png(&romfs, palette.id, t, Some(&pink), View::Paint);
                let painted = painted.unwrap_or_else(|e| panic!("{} {t}: {e:#}", palette.id));
                let changes = previews.png(&romfs, palette.id, t, Some(&pink), View::Changes);
                assert_ne!(vanilla, painted, "{} {t} looks vanilla", palette.id);
                assert!(changes.is_ok(), "{} {t}", palette.id);
            }
        }
        assert!(
            previews
                .png(&romfs, "kokiri-tunic", 9, None, View::Paint)
                .is_err()
        );
        for palette in super::super::PALETTES {
            previews.check(&romfs, palette).unwrap();
        }
    }

    #[test]
    fn a_models_albedos_change_with_the_pick_only_where_the_palette_paints() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let previews = Previews::default();
        let (_, albedos) = super::super::model::mesh(&romfs, "goron-tunic", 0).unwrap();
        previews
            .fetch(&romfs, Path::new(crate::game::DEV_DUMP), &albedos)
            .unwrap();
        let red = Picked::of([200, 30, 30]);
        let look = |name: &str, picked| previews.albedo(&romfs, "goron-tunic", name, picked);
        let vest = super::super::files::GORON_VEST.stem().unwrap();
        assert_ne!(look(vest, None).unwrap(), look(vest, Some(&red)).unwrap());
        // Painted by another palette, so it keeps its colors here.
        let glove = super::super::files::ADULT_GLOVE.stem().unwrap();
        assert!(albedos.iter().any(|a| a == glove));
        assert_eq!(look(glove, None).unwrap(), look(glove, Some(&red)).unwrap());
        assert!(look("Mt_FakeCloak_Alb", None).is_err());
    }

    #[test]
    fn every_texture_a_view_names_is_found_or_painted() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut names = std::collections::BTreeSet::new();
        for palette in super::super::PALETTES {
            for v in 0..super::super::model::labels(palette.id).len() {
                names.extend(super::super::model::mesh(&romfs, palette.id, v).unwrap().1);
            }
        }
        let names: Vec<String> = names.into_iter().collect();
        let previews = Previews::default();
        previews
            .fetch(&romfs, Path::new(crate::game::DEV_DUMP), &names)
            .unwrap();
        let kept = previews.others.lock().unwrap();
        for name in names {
            assert!(
                kept.contains_key(&name) || painted_as(&name).is_some(),
                "no {name}"
            );
        }
    }

    #[test]
    fn a_preview_reads_an_on_mods_files_as_a_seed_paints_them() {
        let Some(game) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-preview-mod");
        // The mod puts another palette's texture where the tunic's is, and
        // another model where a param palette's is.
        let tunic = palette("kokiri-tunic").unwrap();
        let ours = tunic.writes.iter().find_map(|w| w.texture()).unwrap();
        let theirs = (painted_textures())
            .find(|t| t.name.is_none() && t.path() != ours.path())
            .unwrap();
        let (param, model) = (PALETTES.iter())
            .find_map(|p| {
                p.writes.iter().find_map(|w| match w.kind {
                    Kind::Param { models, .. } => Some((p, models.paths()[0])),
                    _ => None,
                })
            })
            .unwrap();
        let other = super::super::files::MASTER;
        assert_ne!(model, other);
        for (at, from) in [(ours.path(), theirs.path()), (model, other)] {
            let to = dir.join(at);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            let data = game.dicts().compress(at, &game.read(from).unwrap());
            std::fs::write(to, data.unwrap()).unwrap();
        }
        let romfs = game.layered(vec![dir.to_path_buf()]);
        assert_eq!(romfs.layer_of(ours.path()), Some(&*dir));
        assert_eq!(romfs.layer_of(theirs.path()), None);
        assert_eq!(
            romfs.read(ours.path()).unwrap(),
            game.read(theirs.path()).unwrap()
        );

        let previews = Previews::default();
        let (shown, source) = previews.vanilla(&romfs, ours).unwrap();
        assert_eq!(source, Source::Mod { redraws: true });
        assert_eq!(
            shown.rgba,
            theirs
                .texels(&game.read(theirs.path()).unwrap())
                .unwrap()
                .rgba
        );
        // The mod's texture isn't the game's color, so it isn't checked,
        // and paints as a seed would.
        previews.check(&romfs, tunic).unwrap();
        let red = Picked::of([200, 30, 30]);
        let (_, painted) = previews.painted(&romfs, tunic, ours, Some(&red)).unwrap();
        assert_ne!(painted, shown.rgba);
        // A model without the palette's material is one a seed leaves be.
        previews.check(&romfs, param).unwrap();
        assert_eq!(previews.unpainted(&romfs, param).unwrap(), [model]);
        assert!(previews.unpainted(&game, param).unwrap().is_empty());
        // Neither can it paint effects or a menu holding none of its colors.
        let of = |file: fn(&Kind) -> Option<&'static str>| {
            let mut found = PALETTES
                .iter()
                .flat_map(|p| p.writes.iter().map(move |w| (p, w)));
            found.find_map(|(p, w)| Some((p, file(&w.kind)?))).unwrap()
        };
        for (palette, path) in [
            of(|k| match k {
                Kind::Vfx { bundle, .. } => Some(bundle),
                _ => None,
            }),
            of(|k| match k {
                Kind::Layout { archive, .. } => Some(archive),
                _ => None,
            }),
        ] {
            let to = dir.join(path);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            let data = game.dicts().compress(path, b"a mod's own file");
            std::fs::write(to, data.unwrap()).unwrap();
            let romfs = game.layered(vec![dir.to_path_buf()]);
            let left = previews.unpainted(&romfs, palette).unwrap();
            assert!(left.contains(&path.to_owned()), "{path}: {left:?}");
            assert!(
                !previews
                    .unpainted(&game, palette)
                    .unwrap()
                    .contains(&path.to_owned())
            );
        }
    }
}

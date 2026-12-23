//! Effect bundles: the color constants in the esets a palette names, each
//! turned as the palette turns and as bright as it was.

use anyhow::{Context, Result, ensure};
use ounce_formats::vfx;

use super::{Color, Job, Kind, Write, oklch, paint, param_value};

/// `bundle` with each of its effect jobs written, each `checked` first
/// against the game's colors (not in a mod's bundle).
pub(super) fn paint_bundle(bundle: &[u8], jobs: &[Job], checked: bool) -> Result<Vec<u8>> {
    let mut data = bundle.to_vec();
    for job in jobs {
        let found = check_vfx(bundle, job.write, checked).with_context(|| job.palette.id)?;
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

/// The constants `write` changes in `bundle`: every one in its esets.
/// Fails when there's none, or, when `checked`, their sum isn't the one
/// recorded.
pub(super) fn check_vfx(bundle: &[u8], write: &Write, checked: bool) -> Result<Vec<vfx::Constant>> {
    let Kind::Vfx { esets, sum, .. } = write.kind else {
        anyhow::bail!("not an effect");
    };
    let (got, found) = in_esets(bundle, esets)?;
    ensure!(!found.is_empty(), "no color in the esets {esets:?}");
    ensure!(
        !checked || got == sum,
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
    let hue = paint::from_linear(rgb.map(|c| c / top));
    (!oklch::grey(hue)).then_some(hue)
}

#[cfg(test)]
mod tests {
    use ounce_romfs::ModBuilder;

    use super::*;
    use crate::colors::{Colors, PALETTES, Picked, files, write};

    /// A mod's effect bundle holds other colors than the game's: it's
    /// painted as it is, not refused.
    #[test]
    fn a_mods_effects_are_painted_as_they_are() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let effects = PALETTES.iter().find_map(|p| {
            let vfx = |w: &'static Write| match w.kind {
                Kind::Vfx { bundle, .. } => Some((p.id, bundle, w)),
                _ => None,
            };
            p.writes.iter().find_map(vfx)
        });
        let (id, bundle, one) = effects.unwrap();
        let mut theirs = romfs.read(bundle).unwrap();
        let at = check_vfx(&theirs, one, true).unwrap()[0].at;
        ounce_formats::set_rgb(&mut theirs, at, [0.1, 0.9, 0.4]);
        let dir = scratch::dir("zootr-colors-mod-effects");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        builder.write(bundle, &theirs).unwrap();
        let colors: Colors = [(id.to_owned(), Picked::of([230, 80, 170]))].into();
        let notes = write(&mut builder, &colors, &[bundle.to_owned()]).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        let built = builder.read(bundle).unwrap();
        assert_ne!(built[at..at + 12], theirs[at..at + 12], "{bundle}");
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
}

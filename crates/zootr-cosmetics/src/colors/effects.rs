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
    use super::*;
    use crate::colors::{PALETTES, Picked, files, jobs, palette};
    use crate::paths::{EFFECT_FILES, EFFECT_INDEX};

    /// A mod's effect bundle holds other colors than the game's: it's
    /// painted as it is, not refused.
    #[test]
    fn a_mods_effects_are_painted_as_they_are() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let navi = palette("navi-idle").unwrap();
        let pink = [230, 80, 170];
        let mut jobs = jobs(navi, &Picked::of(pink)).unwrap();
        jobs.retain(|j| j.write.files() == [files::NAVI_FX]);
        let mut theirs = romfs.read(files::NAVI_FX).unwrap();
        let at = check_vfx(&theirs, jobs[0].write, true).unwrap()[0].at;
        // The palette's own color, at half its brightness.
        let half = param_value(navi.vanilla[jobs[0].write.slot], [0.5, 0.0, 0.0, 1.0]);
        ounce_formats::set_rgb(&mut theirs, at, [half[0], half[1], half[2]]);
        assert!(paint_bundle(&theirs, &jobs, true).is_err());
        let built = paint_bundle(&theirs, &jobs, false).unwrap();
        let found = check_vfx(&built, jobs[0].write, false).unwrap();
        let got = found.iter().find(|c| c.at == at).unwrap().value;
        let top = got[..3].iter().copied().fold(0.0, f32::max);
        assert!((top - 0.5).abs() < 1e-3, "it's as bright: {got:?}");
        // As pale as it was, which `hue` would call grey.
        let shown = paint::from_linear([got[0], got[1], got[2]].map(|c| c / top));
        let turned = paint::hsv(shown).0 - paint::hsv(pink).0;
        assert!(turned.abs() < 0.03, "it takes the pick: {got:?}");
    }

    /// Every effect write paints a bundle the game loads: `static`, or one
    /// its index lists. A bundle it doesn't list is a stale copy, and a
    /// write there never shows.
    #[test]
    fn every_effect_bundle_is_loaded() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let index = romfs.read(EFFECT_INDEX).unwrap();
        let index = ounce_formats::Byml::from_binary(&index).unwrap();
        let listed = index.as_map().unwrap()[EFFECT_FILES].as_map().unwrap();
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

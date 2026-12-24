//! Material animations (`FMAA`): what a model info's variation anim (a
//! rupee's color, a potion's) sets each material parameter to at a frame.

use std::ops::Range;

use anyhow::{Context, Result};

use super::names::{find_magic, name_at, try_name_at};
use crate::curve::{self, Curve};
use crate::reader::Reader;

/// The header's offsets: its name, its material entries and their count.
const NAME: usize = 0x08;
const MATERIALS: usize = 0x28;
/// Its length in frames.
const LENGTH: usize = 0x58;
const MATERIAL_COUNT: usize = 0x62;
const HEADER: usize = 0x64;
/// A material entry: its name, parameter entries, curves and constants,
/// then their counts.
const MATERIAL_SIZE: usize = 0x40;
const PARAMS: usize = 0x08;
const CURVES: usize = 0x18;
const CONSTANTS: usize = 0x20;
const PARAM_COUNT: usize = 0x32;
/// A parameter entry: the parameter's name hash, then where its curves and
/// constants start in its material's and how many there are.
const PARAM_SIZE: usize = 0x18;
const CONSTANT_SIZE: usize = 0x08;

/// What an animation sets one material parameter to: each of its four
/// floats it sets, `None` where it leaves the material's own.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimParam {
    pub material: String,
    /// The parameter's name hash, as [`crate::materials`] keys it.
    pub param: u64,
    pub values: [Option<f32>; 4],
}

/// What material animation `anim` sets each parameter to at `frame`.
pub fn material_anim(data: &[u8], anim: &str, frame: f32) -> Result<Vec<AnimParam>> {
    let r = Reader(data);
    let at = named(data, anim)?;
    let first = r.ptr(at + MATERIALS)?;
    let mut out = Vec::new();
    for m in 0..usize::from(r.u16(at + MATERIAL_COUNT)?) {
        let entry = first + m * MATERIAL_SIZE;
        let name = try_name_at(data, entry)?.context("a material animation without a name")?;
        let material = String::from_utf8_lossy(name).into_owned();
        let (params, curves) = (r.ptr(entry + PARAMS)?, r.ptr(entry + CURVES)?);
        let constants = r.ptr(entry + CONSTANTS)?;
        for p in 0..usize::from(r.u16(entry + PARAM_COUNT)?) {
            let info = params + p * PARAM_SIZE;
            let mut values = [None; 4];
            for c in curves_of(&r, info)? {
                let curve = Curve::read(&r, curves + c * curve::SIZE)?;
                *(values.get_mut(curve.target as usize / 4))
                    .context("a curve past its parameter")? = Some(curve.at(frame));
            }
            let begin = usize::from(r.u16(info + 0x0e)?);
            for k in begin..begin + usize::from(r.u16(info + 0x10)?) {
                let constant = constants + k * CONSTANT_SIZE;
                let slot = r.u32(constant)? as usize / 4;
                *values
                    .get_mut(slot)
                    .context("a constant past its parameter")? = Some(r.f32(constant + 4)?);
            }
            out.push(AnimParam {
                material: material.clone(),
                param: r.u64(info)?,
                values,
            });
        }
    }
    Ok(out)
}

/// `data` with material animation `anim` running `frames` frames: each curve
/// of a material `values` answers for eases through them, evenly apart from
/// the first frame to the last. The others keep their curves.
pub fn set_material_anim(
    data: &[u8],
    anim: &str,
    frames: u32,
    values: impl Fn(&str) -> Option<Vec<f32>>,
) -> Result<Vec<u8>> {
    let r = Reader(data);
    let at = named(data, anim)?;
    let mut out = data.to_vec();
    out[at + LENGTH..][..4].copy_from_slice(&frames.to_le_bytes());
    let first = r.ptr(at + MATERIALS)?;
    for m in 0..usize::from(r.u16(at + MATERIAL_COUNT)?) {
        let entry = first + m * MATERIAL_SIZE;
        let name = try_name_at(data, entry)?.context("a material animation without a name")?;
        let Some(values) = values(&String::from_utf8_lossy(name)) else {
            continue;
        };
        let (params, curves) = (r.ptr(entry + PARAMS)?, r.ptr(entry + CURVES)?);
        for p in 0..usize::from(r.u16(entry + PARAM_COUNT)?) {
            for c in curves_of(&r, params + p * PARAM_SIZE)? {
                curve::set_keys(&mut out, curves + c * curve::SIZE, frames, &values)?;
            }
        }
    }
    Ok(out)
}

/// Where material animation `anim` is.
fn named(data: &[u8], anim: &str) -> Result<usize> {
    find_magic(data, b"FMAA", HEADER, 8)
        .find(|&at| name_at(data, at + NAME) == Some(anim.as_bytes()))
        .with_context(|| format!("no material animation {anim}"))
}

/// Which of its material's curves the parameter entry at `info` has.
fn curves_of(r: &Reader, info: usize) -> Result<Range<usize>> {
    let begin = usize::from(r.u16(info + 0x08)?);
    let count = usize::from(r.u16(info + 0x0a)?) + usize::from(r.u16(info + 0x0c)?);
    Ok(begin..begin + count)
}

/// A bone visibility animation's header offsets: its name, its base
/// values (one bit a bone, set while it shows), its bones' names, and how
/// many there are.
const BONE_NAME: usize = 0x08;
const BONE_BASE: usize = 0x30;
const BONE_NAMES: usize = 0x38;
const BONE_COUNT: usize = 0x58;
const BONE_HEADER: usize = 0x60;

/// Which bones bone visibility animation `anim` shows, by name, as its
/// base values set them: a variation (the Longshot's tip on the Hookshot's
/// model) holds them.
pub fn bone_visibility(data: &[u8], anim: &str) -> Result<Vec<(String, bool)>> {
    let r = Reader(data);
    let at = find_magic(data, b"FBVS", BONE_HEADER, 4)
        .find(|&at| name_at(data, at + BONE_NAME) == Some(anim.as_bytes()))
        .with_context(|| format!("no bone visibility animation {anim}"))?;
    let (base, names) = (r.ptr(at + BONE_BASE)?, r.ptr(at + BONE_NAMES)?);
    (0..usize::from(r.u16(at + BONE_COUNT)?))
        .map(|i| {
            let name = try_name_at(data, names + 8 * i)?.context("a bone without a name")?;
            let shown = r.u32(base + 4 * (i / 32))? >> (i % 32) & 1 == 1;
            Ok((String::from_utf8_lossy(name).into_owned(), shown))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A material animation, `Glow`, of one material, `Coal`, and one
    /// parameter: its second float on a curve easing 2 to 6 over 10 frames,
    /// its fourth constant.
    fn file() -> Vec<u8> {
        let mut d = vec![0u8; 0x200];
        let mut put = |at: usize, b: &[u8]| d[at..at + b.len()].copy_from_slice(b);
        let (anim, entry, param, curve, constant) = (0x08, 0x80, 0xc0, 0xe0, 0x110);
        let (frames, keys, names) = (0x120, 0x128, [0x180usize, 0x190]);
        put(anim, b"FMAA");
        for (at, name) in names.into_iter().zip(["Glow", "Coal"]) {
            put(at, &4u16.to_le_bytes());
            put(at + 2, name.as_bytes());
        }
        for (at, to) in [
            (anim + NAME, names[0]),
            (anim + MATERIALS, entry),
            (entry, names[1]),
            (entry + PARAMS, param),
            (entry + CURVES, curve),
            (entry + CONSTANTS, constant),
            (curve, frames),
            (curve + 0x08, keys),
        ] {
            put(at, &(to as u64).to_le_bytes());
        }
        put(anim + MATERIAL_COUNT, &1u16.to_le_bytes());
        put(entry + PARAM_COUNT, &1u16.to_le_bytes());
        put(param, &0xf686_dfde_f520_7cb8u64.to_le_bytes());
        put(param + 0x0a, &1u16.to_le_bytes());
        put(param + 0x10, &1u16.to_le_bytes());
        put(curve + 0x10, &0x4002u16.to_le_bytes());
        put(curve + 0x12, &2u16.to_le_bytes());
        put(curve + 0x14, &4u32.to_le_bytes());
        put(constant, &12u32.to_le_bytes());
        put(constant + 4, &0.5f32.to_le_bytes());
        put(frames, &[0, 10]);
        for (i, f) in [2.0f32, 0.0, 6.0, 0.0].iter().enumerate() {
            put(keys + 4 * i, &f.to_le_bytes());
        }
        d
    }

    #[test]
    fn a_parameter_eases_between_its_keys_and_keeps_its_constants() {
        let d = file();
        for (frame, want) in [(0.0, 2.0), (5.0, 4.0), (10.0, 6.0), (99.0, 6.0)] {
            let got = material_anim(&d, "Glow", frame).unwrap();
            let want = AnimParam {
                material: "Coal".into(),
                param: 0xf686_dfde_f520_7cb8,
                values: [None, Some(want), None, Some(0.5)],
            };
            assert_eq!(got, [want], "at {frame}");
        }
        assert!(material_anim(&d, "Shine", 0.0).is_err());
    }

    /// [`file`]'s curve has frames of a kind nothing here writes, so this
    /// one keeps them as the game's glows do: in 1/32 frames, with a key to
    /// spare.
    #[test]
    fn an_animation_eases_through_new_values_at_a_new_length() {
        let mut d = file();
        let (curve, frames, keys) = (0xe0, 0x120, 0x128);
        d[curve + 0x10..][..4].copy_from_slice(&[0x01, 0x40, 4, 0]);
        for (i, frame) in [0u16, 100, 200, 320].iter().enumerate() {
            d[frames + 2 * i..][..2].copy_from_slice(&frame.to_le_bytes());
            d[keys + 8 * i..][..8].copy_from_slice(&[0; 8]);
        }
        let lit = |m: &str| (m == "Coal").then(|| vec![12.0, 0.5, 12.0]);
        let new = set_material_anim(&d, "Glow", 120, lit).unwrap();
        let at = |frame| material_anim(&new, "Glow", frame).unwrap()[0].values;
        for (frame, want) in [(0.0, 12.0), (30.0, 6.25), (60.0, 0.5), (120.0, 12.0)] {
            assert_eq!(at(frame), [None, Some(want), None, Some(0.5)], "at {frame}");
        }
        assert_eq!(new.len(), d.len());
        assert_eq!(new[0x08 + LENGTH..][..4], 120u32.to_le_bytes());

        // One it has no values for stays, and one with more than its keys
        // hold is refused.
        let kept = set_material_anim(&d, "Glow", 120, |_| None).unwrap();
        assert_eq!(kept[curve..], d[curve..]);
        assert!(set_material_anim(&d, "Glow", 120, |_| Some(vec![1.0; 5])).is_err());
    }
}

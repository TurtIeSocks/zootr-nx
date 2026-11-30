//! Material animations (`FMAA`): what a model info's variation anim (a
//! rupee's color, a potion's) sets each material parameter to at a frame.

use anyhow::{Context, Result, bail};

use super::names::{find_magic, try_name_at};
use crate::reader::Reader;

/// The header's offsets: its name, its material entries and their count.
const NAME: usize = 0x08;
const MATERIALS: usize = 0x28;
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
const CURVE_SIZE: usize = 0x30;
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
    let at = find_magic(data, b"FMAA", HEADER, 8)
        .find(|&at| try_name_at(data, at + NAME).ok().flatten() == Some(anim.as_bytes()))
        .with_context(|| format!("no material animation {anim}"))?;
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
            let begin = usize::from(r.u16(info + 0x08)?);
            let count = usize::from(r.u16(info + 0x0a)?) + usize::from(r.u16(info + 0x0c)?);
            for c in begin..begin + count {
                let curve = curves + c * CURVE_SIZE;
                let slot = r.u32(curve + 0x14)? as usize / 4;
                *values.get_mut(slot).context("a curve past its parameter")? =
                    Some(at_frame(&r, curve, frame)?);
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

/// The value the curve at `curve` gives at `frame`.
fn at_frame(r: &Reader, curve: usize, frame: f32) -> Result<f32> {
    let (frames, keys) = (r.ptr(curve)?, r.ptr(curve + 0x08)?);
    let flags = r.u16(curve + 0x10)?;
    let count = usize::from(r.u16(curve + 0x12)?);
    let (scale, offset) = (r.f32(curve + 0x20)?, r.f32(curve + 0x24)?);
    let frame_at = |i: usize| -> Result<f32> {
        Ok(match flags & 3 {
            0 => r.f32(frames + 4 * i)?,
            1 => f32::from(r.u16(frames + 2 * i)? as i16) / 32.0,
            _ => f32::from(r.u8(frames + i)?),
        })
    };
    let key_type = (flags >> 2) & 3;
    let key_at = |i: usize| -> Result<f32> {
        Ok(match key_type {
            0 => r.f32(keys + 4 * i)?,
            1 => f32::from(r.u16(keys + 2 * i)? as i16) * scale + offset,
            _ => f32::from(r.u8(keys + i)? as i8) * scale + offset,
        })
    };
    if count == 0 {
        bail!("a curve with no keys");
    }
    let mut i = 0;
    while i + 1 < count && frame_at(i + 1)? <= frame {
        i += 1;
    }
    let span = if i + 1 < count {
        frame_at(i + 1)? - frame_at(i)?
    } else {
        0.0
    };
    let t = if span > 0.0 {
        (frame - frame_at(i)?) / span
    } else {
        0.0
    };
    Ok(match (flags >> 4) & 7 {
        // Cubic: four coefficients a key.
        0 => (0..4).try_fold(0.0, |sum, k| {
            Ok::<_, anyhow::Error>(sum + key_at(4 * i + k)? * t.powi(k as i32))
        })?,
        // Linear: a value and its change across the key.
        1 => key_at(2 * i)? + key_at(2 * i + 1)? * t,
        // Baked or stepped: one value a key.
        _ => key_at(i)?,
    })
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
        .find(|&at| try_name_at(data, at + BONE_NAME).ok().flatten() == Some(anim.as_bytes()))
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

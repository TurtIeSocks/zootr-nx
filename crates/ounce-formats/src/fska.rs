//! Skeletal animations in a BFRES: where an animation stands a bone.

use anyhow::{Context, Result, bail, ensure};

use crate::bfres::{find_magic, name_at};
use crate::curve::{self, Curve};
use crate::reader::Reader;

pub const MAGIC: &[u8; 4] = b"FSKA";
/// An animation header's fields: its name, its bone animations and how
/// many.
pub const NAME: usize = 0x08;
pub const BONES: usize = 0x28;
pub const BONE_COUNT: usize = 0x4c;
/// A bone animation's size and fields: its name, base values and flags.
pub const BONE_SIZE: usize = 0x38;
pub const BONE_NAME: usize = 0x00;
pub const BONE_BASE: usize = 0x10;
pub const BONE_FLAGS: usize = 0x28;
/// Which parts a bone's base values hold, in this order: scale (3
/// floats), rotation (4), translation (3).
pub const HAS_SCALE: usize = 1 << 3;
pub const HAS_ROTATE: usize = 1 << 4;
pub const HAS_TRANSLATE: usize = 1 << 5;
const SCALE_FLOATS: usize = 3;
const ROTATE_FLOATS: usize = 4;

/// A bone's values at an animation's first frame. Each is `None` where the
/// animation leaves that part of the bone alone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Base {
    pub scale: Option<[f32; 3]>,
    /// Euler angles in radians, X then Y then Z, and an unused fourth.
    pub rotate: Option<[f32; 4]>,
    pub translate: Option<[f32; 3]>,
}

/// Each bone animation `anim` moves, by name, with its values at the
/// first frame. `None` when the file has no such animation.
pub fn bases(data: &[u8], anim: &str) -> Result<Option<Vec<(String, Base)>>> {
    let Some(at) = animations(data).find(|&at| name_at(data, at + NAME) == Some(anim.as_bytes()))
    else {
        return Ok(None);
    };
    let r = Reader(data);
    let bones = r.ptr(at + BONES)?;
    let count = r.u16(at + BONE_COUNT)? as usize;
    let mut out = Vec::new();
    for b in (0..count).map(|i| bones + i * BONE_SIZE) {
        let name = name_at(data, b + BONE_NAME).context("a bone without a name")?;
        let name = String::from_utf8_lossy(name).into_owned();
        out.push((name, base_at(&r, b)?));
    }
    Ok(Some(out))
}

/// The values at the first frame of the bone animation at `b`.
fn base_at(r: &Reader, b: usize) -> Result<Base> {
    let flags = r.offset(b + BONE_FLAGS)?;
    let mut cursor = r.ptr(b + BONE_BASE)?;
    if cursor == 0 {
        return Ok(Base::default());
    }
    Ok(Base {
        scale: take::<SCALE_FLOATS>(r, flags, HAS_SCALE, &mut cursor)?,
        rotate: take::<ROTATE_FLOATS>(r, flags, HAS_ROTATE, &mut cursor)?,
        translate: take(r, flags, HAS_TRANSLATE, &mut cursor)?,
    })
}

/// The `N` floats at `cursor`, moving it past them, when `flags` has
/// `has`.
fn take<const N: usize>(
    r: &Reader,
    flags: usize,
    has: usize,
    cursor: &mut usize,
) -> Result<Option<[f32; N]>> {
    if flags & has == 0 {
        return Ok(None);
    }
    let v = r.f32s(*cursor)?;
    *cursor += N * 4;
    Ok(Some(v))
}

/// A bone animation's curves and how many.
pub const BONE_CURVES: usize = 0x08;
pub const BONE_CURVE_COUNT: usize = 0x2e;
/// What a curve animates, as an offset into a bone's values: scale X, Y,
/// Z, then translation, then rotation, each 4 bytes.
const TARGET_SCALE: u32 = 0x04;
pub const TARGET_TRANSLATE: u32 = 0x10;
const TARGET_ROTATE: u32 = 0x20;
/// A bone's values at every frame `anim` keys for it and at points between
/// them, its curves over its base values. Just the base where it has no
/// curves. `None` when the file has no such animation or bone.
pub fn frames(data: &[u8], anim: &str, bone: &str) -> Result<Option<Vec<Base>>> {
    let Some(at) = animations(data).find(|&at| name_at(data, at + NAME) == Some(anim.as_bytes()))
    else {
        return Ok(None);
    };
    let r = Reader(data);
    let bones = r.ptr(at + BONES)?;
    let count = r.u16(at + BONE_COUNT)? as usize;
    let Some(track) = (0..count)
        .map(|i| bones + i * BONE_SIZE)
        .find(|&b| name_at(data, b + BONE_NAME) == Some(bone.as_bytes()))
    else {
        return Ok(None);
    };
    let base = base_at(&r, track)?;
    let curves = r.ptr(track + BONE_CURVES)?;
    let n = r.u8(track + BONE_CURVE_COUNT)? as usize;
    let curves = (0..n)
        .map(|i| Curve::read(&r, curves + i * curve::SIZE))
        .collect::<Result<Vec<_>>>()?;
    let mut times: Vec<f32> = curves.iter().flat_map(Curve::times).collect();
    times.sort_by(f32::total_cmp);
    times.dedup();
    if times.is_empty() {
        return Ok(Some(vec![base]));
    }
    Ok(Some(
        times
            .into_iter()
            .map(|t| {
                let mut b = base;
                for c in &curves {
                    set(&mut b, c.target, c.at(t));
                }
                b
            })
            .collect(),
    ))
}

/// Put `v` where the curve animating `target` animates in `b`.
fn set(b: &mut Base, target: u32, v: f32) {
    let slot = |from: u32| ((target - from) / 4) as usize;
    if (TARGET_SCALE..TARGET_SCALE + 12).contains(&target) {
        b.scale.get_or_insert([1.0; 3])[slot(TARGET_SCALE)] = v;
    } else if (TARGET_TRANSLATE..TARGET_TRANSLATE + 12).contains(&target) {
        b.translate.get_or_insert([0.0; 3])[slot(TARGET_TRANSLATE)] = v;
    } else if (TARGET_ROTATE..TARGET_ROTATE + 16).contains(&target) {
        b.rotate.get_or_insert([0.0, 0.0, 0.0, 1.0])[slot(TARGET_ROTATE)] = v;
    }
}

/// Where the curves of the clip `anim` are, each with its bone's name.
fn curves(data: &[u8], anim: &str) -> Result<Vec<(String, usize)>> {
    let at = animations(data)
        .find(|&at| name_at(data, at + NAME) == Some(anim.as_bytes()))
        .with_context(|| format!("no clip {anim}"))?;
    let r = Reader(data);
    let bones = r.ptr(at + BONES)?;
    let mut out = Vec::new();
    for b in (0..r.u16(at + BONE_COUNT)? as usize).map(|i| bones + i * BONE_SIZE) {
        let name = name_at(data, b + BONE_NAME).context("a bone without a name")?;
        let name = String::from_utf8_lossy(name);
        let first = r.ptr(b + BONE_CURVES)?;
        let count = r.u8(b + BONE_CURVE_COUNT)? as usize;
        out.extend((0..count).map(|i| (name.to_string(), first + i * curve::SIZE)));
    }
    Ok(out)
}

/// Plays the clip `anim` backwards. A clip it shares curves with would play
/// them so too: see [`lone_clip`](crate::lone_clip).
pub fn reverse(data: &mut [u8], anim: &str) -> Result<()> {
    let curves: Vec<_> = curves(data, anim)?.into_iter().map(|(_, at)| at).collect();
    let mut end = 0.0f32;
    for &at in &curves {
        end = end.max(Reader(data).f32(at + curve::END)?);
    }
    curve::reverse(data, &curves, end)
}

/// Makes `bone` turn about its Z axis `by` times as far from `rest`, an
/// angle in radians, over the clip `anim`.
pub fn scale_turn(data: &mut [u8], anim: &str, bone: &str, rest: f32, by: f32) -> Result<()> {
    let curves = curves(data, anim)?;
    let r = Reader(data);
    let mut turns = Vec::new();
    for (of, at) in &curves {
        if of == bone && r.u32(at + curve::TARGET)? == TARGET_ROTATE + 8 {
            turns.push(*at);
        }
    }
    let &[turn] = &turns[..] else {
        bail!("{} curves turn {bone} in {anim}", turns.len());
    };
    let keys = r.ptr(turn + curve::KEYS)?;
    for (of, at) in &curves {
        ensure!(
            *at == turn || r.ptr(at + curve::KEYS)? != keys,
            "{bone} turns with {of} in {anim}"
        );
    }
    curve::scale_from(data, turn, rest, by)
}

/// Every skeletal animation's name.
pub fn names(data: &[u8]) -> Vec<String> {
    animations(data)
        .filter_map(|at| name_at(data, at + NAME))
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .collect()
}

/// Where a bone's base translation sits, given its `flags` and its base
/// values at `base`: past the scale and rotation the flags say come first.
/// `None` when it has no base translation.
pub fn translation_at(flags: usize, base: usize) -> Option<usize> {
    if flags & HAS_TRANSLATE == 0 || base == 0 {
        return None;
    }
    let floats = |has, n: usize| if flags & has != 0 { n * 4 } else { 0 };
    Some(base + floats(HAS_SCALE, SCALE_FLOATS) + floats(HAS_ROTATE, ROTATE_FLOATS))
}

/// Every skeletal animation header's offset, by magic, 8-aligned.
pub fn animations(data: &[u8]) -> impl Iterator<Item = usize> + '_ {
    // Its last field read is the 16-bit bone count.
    find_magic(data, MAGIC, BONE_COUNT + 2, 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One animation, `Pose`, with bone `Root` (scale, rotate, translate)
    /// and bone `Leg` (translate only).
    fn file() -> Vec<u8> {
        let mut d = vec![0u8; 0x200];
        let put = |d: &mut Vec<u8>, at: usize, b: &[u8]| d[at..at + b.len()].copy_from_slice(b);
        let string = |d: &mut Vec<u8>, at: usize, s: &str| {
            put(d, at, &(s.len() as u16).to_le_bytes());
            put(d, at + 2, s.as_bytes());
        };
        let (anim, bones, base_root, base_leg) = (0x10, 0x80, 0x100, 0x140);
        put(&mut d, anim, MAGIC);
        put(&mut d, anim + NAME, &0x180u64.to_le_bytes());
        put(&mut d, anim + BONES, &(bones as u64).to_le_bytes());
        put(&mut d, anim + BONE_COUNT, &2u32.to_le_bytes());
        string(&mut d, 0x180, "Pose");
        string(&mut d, 0x190, "Root");
        string(&mut d, 0x1a0, "Leg");
        for (i, (name, base, flags)) in [
            (0x190u64, base_root, HAS_SCALE | HAS_ROTATE | HAS_TRANSLATE),
            (0x1a0, base_leg, HAS_TRANSLATE),
        ]
        .into_iter()
        .enumerate()
        {
            let b = bones + i * BONE_SIZE;
            put(&mut d, b + BONE_NAME, &name.to_le_bytes());
            put(&mut d, b + BONE_BASE, &(base as u64).to_le_bytes());
            put(&mut d, b + BONE_FLAGS, &(flags as u32).to_le_bytes());
        }
        let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<_>>();
        put(
            &mut d,
            base_root,
            &floats(&[1., 1., 1., 0., 0., 0., 1., 0.5, 0.18, -0.5]),
        );
        put(&mut d, base_leg, &floats(&[0., 0.3, 0.]));
        d
    }

    #[test]
    fn a_bones_translation_skips_its_scale_and_rotation() {
        let d = file();
        let bones = bases(&d, "Pose").unwrap().unwrap();
        let translate = |name: &str| {
            bones
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, b)| b.translate)
        };
        assert_eq!(translate("Root"), Some(Some([0.5, 0.18, -0.5])));
        assert_eq!(translate("Leg"), Some(Some([0., 0.3, 0.])));
        assert_eq!(translate("Arm"), None);
        assert!(bases(&d, "Walk").unwrap().is_none());
        assert_eq!(names(&d), ["Pose"]);
    }

    /// One animation, `Spin`, with bone `Root` turning about Y on one
    /// curve: the item spin's own bytes, 360 frames stored as 0 and 180 at
    /// a frame scale of 2, keys stepping 0 to 255 at 2π/255.
    fn spin() -> Vec<u8> {
        let mut d = vec![0u8; 0x300];
        let put = |d: &mut Vec<u8>, at: usize, b: &[u8]| d[at..at + b.len()].copy_from_slice(b);
        let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<_>>();
        let (anim, bones, base, curve, frames, keys) = (0x10, 0x80, 0x100, 0x140, 0x180, 0x188);
        put(&mut d, anim, MAGIC);
        put(&mut d, anim + NAME, &0x200u64.to_le_bytes());
        put(&mut d, anim + BONES, &(bones as u64).to_le_bytes());
        put(&mut d, anim + BONE_COUNT, &1u32.to_le_bytes());
        put(&mut d, 0x200, &4u16.to_le_bytes());
        put(&mut d, 0x202, b"Spin");
        put(&mut d, 0x210, &4u16.to_le_bytes());
        put(&mut d, 0x212, b"Root");
        put(&mut d, bones + BONE_NAME, &0x210u64.to_le_bytes());
        put(&mut d, bones + BONE_CURVES, &(curve as u64).to_le_bytes());
        put(&mut d, bones + BONE_BASE, &(base as u64).to_le_bytes());
        put(
            &mut d,
            bones + BONE_FLAGS,
            &((HAS_ROTATE) as u32).to_le_bytes(),
        );
        d[bones + BONE_CURVE_COUNT] = 1;
        put(&mut d, base, &floats(&[0.0, 0.0, 0.0, 1.0]));
        put(
            &mut d,
            curve + curve::FRAMES,
            &(frames as u64).to_le_bytes(),
        );
        put(&mut d, curve + curve::KEYS, &(keys as u64).to_le_bytes());
        put(&mut d, curve + curve::FLAGS, &0x4c0au16.to_le_bytes());
        put(&mut d, curve + curve::KEY_COUNT, &2u16.to_le_bytes());
        put(&mut d, curve + curve::TARGET, &0x24u32.to_le_bytes());
        put(&mut d, curve + 0x1c, &floats(&[360.0]));
        put(
            &mut d,
            curve + curve::FRAME_SCALE,
            &floats(&[2.0, TAU / 255.0, 0.0]),
        );
        put(&mut d, frames, &[0, 180]);
        put(&mut d, keys, &floats(&[1.0 / 255.0, PI / 180.0]));
        put(&mut d, keys + 8, &[0, 0, 255, 0]);
        d
    }

    use std::f32::consts::{PI, TAU};

    #[test]
    fn the_item_spin_turns_once_evenly_over_its_length() {
        let d = spin();
        let got = frames(&d, "Spin", "Root").unwrap().unwrap();
        // Two keys, 360 frames apart, sampled eight times between them.
        assert_eq!(got.len(), 9);
        for (i, f) in got.iter().enumerate() {
            let want = TAU * i as f32 / 8.0;
            assert!((f.rotate.unwrap()[1] - want).abs() < 1e-4, "{i}: {f:?}");
        }
        assert!(frames(&d, "Spin", "Leg").unwrap().is_none());
        assert!(frames(&d, "Walk", "Root").unwrap().is_none());
    }

    /// The same spin with its keys stored as floats, as the game's 10,299
    /// such curves are: each value and slope as it is, with nothing before
    /// them and a scale and offset of 0.
    #[test]
    fn a_spin_keyed_in_floats_turns_as_one_keyed_in_bytes() {
        let mut d = spin();
        let (curve, keys) = (0x140, 0x188);
        d[curve + curve::FLAGS..][..2].copy_from_slice(&0x4402u16.to_le_bytes());
        d[curve + curve::SCALE..][..8].fill(0);
        for (k, f) in [0.0, PI / 180.0, TAU, PI / 180.0].iter().enumerate() {
            d[keys + 4 * k..][..4].copy_from_slice(&f32::to_le_bytes(*f));
        }
        let floats = frames(&d, "Spin", "Root").unwrap().unwrap();
        let bytes = frames(&spin(), "Spin", "Root").unwrap().unwrap();
        assert_eq!(floats.len(), bytes.len());
        for (f, b) in floats.iter().zip(&bytes) {
            assert!((f.rotate.unwrap()[1] - b.rotate.unwrap()[1]).abs() < 1e-4);
        }
        assert_eq!(curve::spans(&d, curve).unwrap()[1], (keys, 16));
        assert_eq!(curve::float_keys(&d, curve).unwrap(), Some((keys, 4)));
    }

    #[test]
    fn a_curve_says_where_its_frames_and_keys_are() {
        let mut d = spin();
        let (curve, frames, keys) = (0x140, 0x180, 0x188);
        // Two one-byte frames, then two floats and two keys of two bytes.
        assert_eq!(curve::spans(&d, curve).unwrap(), [(frames, 2), (keys, 12)]);
        assert_eq!(curve::float_keys(&d, curve).unwrap(), None);
        d[curve + curve::KEY_COUNT] = 0;
        assert!(super::frames(&d, "Spin", "Root").is_err(), "no keys");
        d[curve + curve::FLAGS] |= curve::QUATERNION as u8;
        assert!(curve::spans(&d, curve).is_err());
    }

    #[test]
    fn a_curves_value_lands_on_the_axis_it_animates() {
        let mut b = Base::default();
        set(&mut b, TARGET_TRANSLATE + 4, 0.5);
        assert_eq!(b.translate, Some([0.0, 0.5, 0.0]));
    }

    #[test]
    fn a_translation_sits_past_the_scale_and_rotation_its_flags_carry() {
        let all = HAS_SCALE | HAS_ROTATE | HAS_TRANSLATE;
        assert_eq!(translation_at(all, 0x100), Some(0x100 + 12 + 16));
        assert_eq!(
            translation_at(HAS_ROTATE | HAS_TRANSLATE, 0x100),
            Some(0x110)
        );
        assert_eq!(translation_at(HAS_TRANSLATE, 0x100), Some(0x100));
        assert_eq!(translation_at(HAS_SCALE | HAS_ROTATE, 0x100), None);
        assert_eq!(translation_at(all, 0), None);
    }

    #[test]
    fn a_curve_whose_frames_are_kept_some_other_way_is_refused() {
        let mut d = spin();
        d[0x140 + curve::FLAGS] |= 3;
        assert!(frames(&d, "Spin", "Root").is_err());
    }
}

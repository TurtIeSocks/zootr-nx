//! An animation archive's skeletal animations (FSKA, bfres version 10)
//! resized to another Link's skeleton, in place, so the archive keeps its
//! size. Every clip played as it ships on the other Link stretches his
//! body to the first Link's bone lengths. Resized, it plays at his own
//! (research note, "Animations: the adult archive at child size").
//!
//! Each bone the target has, but for the weapon bones, takes the target's
//! constant translation. A translation curve scales by the bone's length
//! ratio, through its scale and offset, or its keys where those are floats.
//! The root bones scale by the leg
//! ratio, since their translation is where the body stands.
//!
//! What a Link lifts hangs from a weapon bone under his hips, so that
//! bone's height scales with his legs too, or a rock on an adult's hands
//! floats over a child's. How far ahead it is stays: that's where the rock
//! lies when he takes it.
//!
//! The eyelids are rigged at other angles at each age, so a lent archive
//! leaves them unbound and the Link keeps his own.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use memchr::memmem;
use ounce_formats::curve::{self, FRAMES, KEYS, SCALE, TARGET};
use ounce_formats::fska::{
    self, BONE_BASE as BASE, BONE_COUNT as TRACK_COUNT, BONE_CURVE_COUNT as CURVE_COUNT,
    BONE_CURVES as CURVES, BONE_FLAGS as FLAGS, BONE_SIZE as TRACK, BONES as TRACKS, NAME,
    TARGET_TRANSLATE,
};

use crate::known::field;

/// The flag bits saying which translation axes have curves, X first.
const TRANSLATION_CURVES: u32 = 13;
/// The curve targets of the translation's X, Y and Z.
const TRANSLATIONS: [u32; 3] = [TARGET_TRANSLATE, TARGET_TRANSLATE + 4, TARGET_TRANSLATE + 8];
/// The translation's axis that is height.
const HEIGHT: usize = 1;
/// The bones whose names start so hold weapons, not the body.
const WEAPON: &str = "Weapon";
/// Shorter than this, a length is no length.
const TINY: f64 = 1e-4;
/// The bones whose names start so are the eyelids, rigged at other angles
/// at each age: an eyelid turned to the other Link's angles rolls his eyes.
const EYELID: &str = "Eyelid_";
/// The first letter of a hidden clip's or bone's name. No name starts so.
const HIDDEN: u8 = b'~';

/// The `len` bytes at `at`, an offset read from the file, if they're all
/// in it.
fn span(d: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    d.get(at..at.checked_add(len)?)
}

fn span_mut(d: &mut [u8], at: usize, len: usize) -> Option<&mut [u8]> {
    d.get_mut(at..at.checked_add(len)?)
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(span(d, at, 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(span(d, at, 4)?.try_into().ok()?))
}

fn offset_at(d: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(span(d, at, 8)?.try_into().ok()?)).ok()
}

fn put_offset(d: &mut [u8], at: usize, value: usize) -> Option<()> {
    span_mut(d, at, 8)?.copy_from_slice(&(value as u64).to_le_bytes());
    Some(())
}

fn floats_at<const N: usize>(d: &[u8], at: usize) -> Option<[f32; N]> {
    let mut out = [0.0; N];
    for (i, f) in out.iter_mut().enumerate() {
        *f = f32::from_bits(u32_at(d, at.checked_add(4 * i)?)?);
    }
    Some(out)
}

fn put_floats(d: &mut [u8], at: usize, values: &[f32]) -> Option<()> {
    for (i, f) in values.iter().enumerate() {
        span_mut(d, at.checked_add(4 * i)?, 4)?.copy_from_slice(&f.to_le_bytes());
    }
    Some(())
}

/// Scale the `count` floats at `at`.
fn scale(d: &mut [u8], at: usize, count: usize, ratio: f64) -> Option<()> {
    for at in (0..count).map(|i| at + 4 * i) {
        let [v] = floats_at(d, at)?;
        put_floats(d, at, &[(f64::from(v) * ratio) as f32])?;
    }
    Some(())
}

/// The string a bfres offset points at: a u16 length, then its bytes.
fn string_at(d: &[u8], at: usize) -> Option<&str> {
    let len = usize::from(u16_at(d, at)?);
    std::str::from_utf8(span(d, at.checked_add(2)?, len)?).ok()
}

/// In f64, as each value is worked out before it's stored back as f32.
fn length(v: [f32; 3]) -> f64 {
    v.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>().sqrt()
}

/// One bone's track in one animation.
struct Track<'a> {
    name: &'a str,
    /// Where its constant translation sits, and its value, if it has one.
    translation: Option<(usize, [f32; 3])>,
    /// Which translation axes are curves, X in bit 0.
    curved: u32,
    curves: usize,
    curve_count: usize,
}

/// The track at `at`, which [`tracks`] found in the file, if its base
/// values and its curves are in the file too.
fn track(d: &[u8], at: usize) -> Option<Track<'_>> {
    let flags = u32_at(d, at + FLAGS)?;
    // Past the end, adding the scale and rotation to it could wrap.
    let base = offset_at(d, at + BASE).filter(|&base| base < d.len())?;
    let translation = match fska::translation_at(flags as usize, base) {
        Some(at) => Some((at, floats_at::<3>(d, at)?)),
        None => None,
    };
    let curves = offset_at(d, at + CURVES)?;
    let curve_count = usize::from(*d.get(at + CURVE_COUNT)?);
    span(d, curves, curve_count * curve::SIZE)?;
    Some(Track {
        name: string_at(d, offset_at(d, at)?)?,
        translation,
        curved: (flags >> TRANSLATION_CURVES) & 0b111,
        curves,
        curve_count,
    })
}

/// Where the clip whose header is at `at` keeps its bone tracks, and how
/// many, if they're all in the file.
fn tracks(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let tracks = offset_at(d, at + TRACKS)?;
    let count = (u32_at(d, at + TRACK_COUNT)? & 0xffff) as usize;
    span(d, tracks, count * TRACK)?;
    Some((tracks, count))
}

/// Each animation in the archive: where its header is, and where its bone
/// tracks are and how many. Found as [`fska::animations`] finds them, as
/// the archive's own tables would give them; a match whose name or tracks
/// don't read is not one.
fn animations(d: &[u8]) -> Vec<(usize, usize, usize)> {
    fska::animations(d)
        .filter_map(|at| {
            string_at(d, offset_at(d, at + NAME)?)?;
            let (tracks, count) = tracks(d, at)?;
            Some((at, tracks, count))
        })
        .collect()
}

/// Each bone's constant translation, by name.
pub type Skeleton<'a> = HashMap<&'a str, Option<[f32; 3]>>;

/// The archive's skeleton, from the animation that animates the most bones.
pub fn skeleton(d: &[u8]) -> Result<Skeleton<'_>> {
    let (_, tracks, count) = (animations(d).into_iter())
        .max_by_key(|&(_, _, count)| count)
        .context("no skeletal animation in the archive")?;
    (0..count)
        .map(|i| {
            let t = track(d, tracks + i * TRACK).context("a bone track doesn't read")?;
            Ok((t.name, t.translation.map(|(_, v)| v)))
        })
        .collect()
}

/// The length of a skeleton's leg, thigh to foot: the size of the body.
fn leg(skeleton: &Skeleton) -> Result<f64> {
    [field::LEG_2_L, field::ANKLE_L]
        .iter()
        .map(|bone| {
            let v = skeleton.get(bone.get()).copied().flatten();
            Ok(length(
                v.with_context(|| format!("no {bone} in the skeleton"))?,
            ))
        })
        .sum()
}

/// What [`resize`] changed.
#[derive(Debug, PartialEq)]
pub struct Resized {
    pub clips: usize,
    pub bones: usize,
    pub curves: usize,
}

/// Resize every animation in `archive` to the skeleton `to`, the other
/// Link's. Values shared between animations change once.
pub fn resize(archive: &mut [u8], to: &Skeleton) -> Result<Resized> {
    let from = skeleton(archive)?;
    let legs = leg(to)? / leg(&from)?;
    let roots = [field::ROOT, field::SKL_ROOT];
    let all = animations(archive);
    let (mut bones, mut curves) = (0, 0);
    let mut done = HashSet::new();
    for &(_, tracks, count) in &all {
        for i in 0..count {
            let t = track(archive, tracks + i * TRACK).context("a bone track doesn't read")?;
            let (Some(target), Some((at, now))) = (to.get(t.name), t.translation) else {
                continue;
            };
            let lifted = t.name == field::WEAPON_ROOT.get();
            if (t.name.starts_with(WEAPON) && !lifted) || !done.insert(at) {
                continue;
            }
            let target = target.filter(|_| !lifted);
            let axes = if lifted { HEIGHT..HEIGHT + 1 } else { 0..3 };
            let root = roots.iter().any(|r| r.get() == t.name);
            let ratio = match target {
                Some(v) if !root && length(now) >= TINY && length(v) >= TINY => {
                    length(v) / length(now)
                }
                _ => legs,
            };
            let new: Vec<f32> = (0..3)
                .map(|axis| match target {
                    _ if !axes.contains(&axis) => now[axis],
                    Some(v) if t.curved >> axis & 1 == 0 => v[axis],
                    _ => (f64::from(now[axis]) * ratio) as f32,
                })
                .collect();
            let scaled: Vec<usize> = (0..t.curve_count)
                .map(|j| t.curves + j * curve::SIZE)
                .filter(|&c| {
                    u32_at(archive, c + TARGET)
                        .is_some_and(|k| TRANSLATIONS[axes.clone()].contains(&k))
                })
                .filter(|&c| done.insert(c))
                .collect();
            put_floats(archive, at, &new).context("a bone doesn't write")?;
            bones += 1;
            for c in scaled {
                scale(archive, c + SCALE, 2, ratio).context("a curve doesn't scale")?;
                let keys = curve::float_keys(archive, c).ok().flatten();
                if let Some((keys, n)) = keys.filter(|&(keys, _)| done.insert(keys)) {
                    scale(archive, keys, n, ratio).context("a curve's keys don't scale")?;
                }
                curves += 1;
            }
        }
    }
    Ok(Resized {
        clips: all.len(),
        bones,
        curves,
    })
}

/// Each clip in the archive: its name, and where its header is.
pub fn clips(d: &[u8]) -> impl Iterator<Item = (&str, usize)> {
    (animations(d).into_iter())
        .filter_map(|(at, _, _)| Some((string_at(d, offset_at(d, at + NAME)?)?, at)))
}

/// Hide each clip `hidden` names, so a lookup by name never finds it here:
/// its name, which the clip and the archive's index share, starts with
/// [`HIDDEN`] instead. How many it hid.
pub fn hide(archive: &mut [u8], hidden: impl Fn(&str) -> bool) -> usize {
    let names: Vec<usize> = (animations(archive).into_iter())
        .filter_map(|(at, _, _)| offset_at(archive, at + NAME))
        .collect();
    mark(archive, names, hidden)
}

/// Leave the eyelids to the Link's own pose: each eyelid's name, which
/// every track of it shares, starts with [`HIDDEN`] instead, so no track
/// binds to his bone. How many names it changed.
pub fn unbind_eyelids(archive: &mut [u8]) -> usize {
    let names: Vec<usize> = (animations(archive).into_iter())
        .flat_map(|(_, tracks, count)| (0..count).map(move |i| tracks + i * TRACK))
        .filter_map(|at| offset_at(archive, at))
        .collect();
    mark(archive, names, |bone| bone.starts_with(EYELID))
}

/// Start each name at `names` (string offsets) that `marked` picks with
/// [`HIDDEN`], once each. How many it changed.
fn mark(archive: &mut [u8], names: Vec<usize>, marked: impl Fn(&str) -> bool) -> usize {
    let picked: HashSet<usize> = (names.into_iter())
        .filter(|&at| string_at(archive, at).is_some_and(&marked))
        .map(|at| at + 2)
        .collect();
    for &at in &picked {
        archive[at] = HIDDEN;
    }
    picked.len()
}

/// The curves of the clip whose header is at `at`, each with its bone.
fn curves(d: &[u8], at: usize) -> impl Iterator<Item = (&str, usize)> {
    (tracks(d, at).into_iter())
        .flat_map(|(tracks, count)| (0..count).map(move |i| tracks + i * TRACK))
        .filter_map(move |at| track(d, at))
        .flat_map(|t| (0..t.curve_count).map(move |j| (t.name, t.curves + j * curve::SIZE)))
}

/// The clip's root curves, the motion of where its body stands, by target,
/// in target order: `rooted` takes room for each in turn, so the order
/// decides where the data lands.
fn roots(d: &[u8], at: usize) -> BTreeMap<u32, usize> {
    (curves(d, at).filter(|&(bone, _)| bone == field::ROOT.get()))
        .filter_map(|(_, c)| Some((u32_at(d, c + TARGET)?, c)))
        .collect()
}

/// The bytes only hidden clips' curves use, free for other curves' data,
/// as runs from start to end.
fn room(d: &[u8]) -> Vec<(usize, usize)> {
    let (hidden, playing): (Vec<_>, Vec<_>) = (animations(d).into_iter())
        .map(|(at, _, _)| at)
        .partition(|at| {
            let name = offset_at(d, at + NAME).and_then(|n| d.get(n.checked_add(2)?));
            name == Some(&HIDDEN)
        });
    // What a clip that plays uses too is taken back after.
    let mut free = vec![false; d.len()];
    for (clips, mark) in [(hidden, true), (playing, false)] {
        let used = (clips.into_iter())
            .flat_map(|at| curves(d, at))
            .filter_map(|(_, c)| curve::spans(d, c).ok())
            .flatten();
        for (at, len) in used {
            if let Some(bytes) = free.get_mut(at..).and_then(|b| b.get_mut(..len)) {
                bytes.fill(mark);
            }
        }
    }
    let mut runs = vec![];
    let mut start = None;
    for (i, &free) in free.iter().chain([&false]).enumerate() {
        match (free, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                runs.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    runs
}

/// Take `len` bytes, 8-aligned, from the first run of `room` they fit in.
fn take(room: &mut [(usize, usize)], len: usize) -> Option<usize> {
    room.iter_mut().find_map(|(start, end)| {
        let at = start.next_multiple_of(8);
        (at + len <= *end).then(|| {
            *start = at + len;
            at
        })
    })
}

/// Give each clip that `base` pairs with a clip of the Link's own (the
/// archive it's in, and where its header is) that clip's root curves,
/// copied, data and all, into the room hidden clips left. A lent item
/// clip's root, scaled from the other Link's, keeps the other Link's
/// timing: his body drifts from where he stands and the camera trails
/// him. How many clips got one.
pub fn rooted<'a>(
    archive: &mut [u8],
    base: impl Fn(&str) -> Option<(&'a [u8], usize)>,
) -> Result<usize> {
    let mut room = room(archive);
    let paired: Vec<(usize, &[u8], usize)> = (clips(archive))
        .filter_map(|(name, at)| base(name).map(|(own, from)| (at, own, from)))
        .collect();
    let mut rooted = 0;
    for &(at, own, from) in &paired {
        let mine = roots(archive, at);
        let mut copied = false;
        for (target, theirs) in roots(own, from) {
            let Some(&to) = mine.get(&target) else {
                continue;
            };
            let spans = curve::spans(own, theirs)?;
            let mut put = [0; 2];
            for (slot, (src, len)) in put.iter_mut().zip(spans) {
                let data = span(own, src, len).context("a root curve's data doesn't read")?;
                *slot = take(&mut room, len).context("no room left for a root curve")?;
                archive[*slot..*slot + len].copy_from_slice(data);
            }
            let fields = curve::SIZE - curve::FLAGS;
            let theirs =
                span(own, theirs + curve::FLAGS, fields).context("a root curve doesn't read")?;
            (span_mut(archive, to + curve::FLAGS, fields).context("a root curve doesn't write")?)
                .copy_from_slice(theirs);
            put_offset(archive, to + FRAMES, put[0]).context("a root curve doesn't write")?;
            put_offset(archive, to + KEYS, put[1]).context("a root curve doesn't write")?;
            copied = true;
        }
        rooted += usize::from(copied);
    }
    Ok(rooted)
}

/// The frames and keys of every curve in the clips that aren't hidden, by
/// where they are.
#[cfg(test)]
pub fn playing(d: &[u8]) -> BTreeMap<usize, Vec<u8>> {
    (clips(d).filter(|(name, _)| !name.starts_with(char::from(HIDDEN))))
        .flat_map(|(_, at)| curves(d, at))
        .filter_map(|(_, c)| curve::spans(d, c).ok())
        .flatten()
        .map(|(at, len)| (at, d[at..at + len].to_vec()))
        .collect()
}

/// Rename the archive `from` to `to`, a name of the same length, wherever
/// the archive names itself. How many times it did.
pub fn rename(archive: &mut [u8], from: &str, to: &str) -> Result<usize> {
    let (from, to) = (from.as_bytes(), to.as_bytes());
    ensure!(from.len() == to.len(), "a rename keeps the name's length");
    let named: Vec<usize> = memmem::find_iter(archive, from).collect();
    ensure!(!named.is_empty(), "the archive doesn't name itself");
    for &at in &named {
        archive[at..at + to.len()].copy_from_slice(to);
    }
    Ok(named.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_replaces_every_copy_and_keeps_the_length() {
        let mut d = b"..FakeA_01..FakeA_01.".to_vec();
        assert_eq!(rename(&mut d, "FakeA_01", "FakeB_01").unwrap(), 2);
        assert_eq!(d, b"..FakeB_01..FakeB_01.");
        assert!(rename(&mut d, "FakeB_01", "FakeLonger").is_err());
        assert!(rename(&mut d, "FakeC_01", "FakeD_01").is_err());
    }

    #[test]
    fn offsets_past_the_file_read_and_write_nothing() {
        assert_eq!(string_at(&[5, 0, b'a'], 0), None);
        assert_eq!(string_at(&[0; 4], usize::MAX), None);
        assert_eq!(offset_at(&[0; 16], usize::MAX - 3), None);
        assert_eq!(put_offset(&mut [0; 4], 0, 1), None);
        assert_eq!(put_floats(&mut [0; 8], 4, &[1.0, 2.0]), None);
        assert_eq!(put_floats(&mut [0; 8], usize::MAX - 1, &[1.0]), None);
        let mut d = [0; 8];
        assert_eq!(put_floats(&mut d, 0, &[1.0, 2.0]), Some(()));
        assert_eq!(floats_at::<2>(&d, 0), Some([1.0, 2.0]));
    }

    /// A track named "a" with a translation and one curve, after it in the
    /// file, with its base values and its curve at the given offsets.
    fn one_track(base: usize, curves: usize) -> Vec<u8> {
        let mut d = vec![0; TRACK + 4 * 3 + curve::SIZE + 3];
        let name = d.len() - 3;
        put_offset(&mut d, 0, name).unwrap();
        put_offset(&mut d, BASE, base).unwrap();
        put_offset(&mut d, CURVES, curves).unwrap();
        d[FLAGS] = fska::HAS_TRANSLATE as u8;
        d[CURVE_COUNT] = 1;
        d[name..].copy_from_slice(&[1, 0, b'a']);
        d
    }

    /// A clip `FakeLend` with one root bone and `count` curves on it.
    fn root_clip(count: usize) -> Vec<u8> {
        let bone = field::ROOT.get().as_bytes();
        let (track, curves) = (0x50, 0x88);
        let clip = curves + count * curve::SIZE;
        let name = clip + 10;
        let mut d = vec![0; name + 2 + bone.len()];
        d[..4].copy_from_slice(fska::MAGIC);
        put_offset(&mut d, NAME, clip).unwrap();
        put_offset(&mut d, TRACKS, track).unwrap();
        d[TRACK_COUNT] = 1;
        d[clip..name].copy_from_slice(b"\x08\0FakeLend");
        put_offset(&mut d, track, name).unwrap();
        put_offset(&mut d, track + CURVES, curves).unwrap();
        d[track + CURVE_COUNT] = count as u8;
        d[name] = bone.len() as u8;
        d[name + 2..].copy_from_slice(bone);
        d
    }

    /// A clip with no curve to take the root's was counted as rooted.
    #[test]
    fn a_clip_is_rooted_only_once_a_curve_is_copied() {
        needs_names!();
        let own = root_clip(1);
        let (_, from) = clips(&own).next().unwrap();
        let mut lent = root_clip(0);
        assert_eq!(rooted(&mut lent, |_| Some((&own[..], from))).unwrap(), 0);
    }

    #[test]
    fn a_track_whose_offsets_leave_the_file_does_not_read() {
        let (base, curve) = (TRACK, TRACK + 4 * 3);
        let d = one_track(base, curve);
        let t = track(&d, 0).unwrap();
        assert_eq!((t.name, t.translation), ("a", Some((base, [0.0; 3]))));
        assert_eq!(t.curves, curve);
        // Near the end of the address space, adding to them wraps around
        // to a small offset that does read.
        assert!(track(&one_track(usize::MAX - 4, curve), 0).is_none());
        assert!(track(&one_track(base, usize::MAX - 4), 0).is_none());
        assert!(track(&one_track(base, curve + 4), 0).is_none());
    }
}

#[cfg(test)]
mod dump_tests {
    use super::*;
    use crate::known::field;
    use crate::paths::anim_file;

    /// A sleeve bone keyed in floats kept the adult's place on the child:
    /// its scale and offset are 0, so scaling those moved nothing.
    #[test]
    fn a_curve_keyed_in_floats_is_resized_too() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let read = |name: &crate::known::Name| romfs.read(&anim_file(name)).unwrap();
        let child = read(field::PLAYER_CHILD_01_ANIMATION);
        let adult = read(field::PLAYER_ADULT_02_H_ANIMATION);
        let to = skeleton(&child).unwrap();
        let mut resized = adult.clone();
        resize(&mut resized, &skeleton(&child).unwrap()).unwrap();
        let legs = leg(&to).unwrap() / leg(&skeleton(&adult).unwrap()).unwrap();
        let mut seen = HashSet::new();
        for (_, first, count) in animations(&adult) {
            for t in (0..count).filter_map(|i| track(&adult, first + i * TRACK)) {
                let (Some(Some(v)), Some((_, now))) = (to.get(t.name), t.translation) else {
                    continue;
                };
                let sized = length(*v) >= TINY && length(now) >= TINY;
                let ratio = if sized {
                    length(*v) / length(now)
                } else {
                    legs
                } as f32;
                for c in (0..t.curve_count).map(|j| t.curves + j * curve::SIZE) {
                    let target = u32_at(&adult, c + TARGET).unwrap();
                    let Ok(Some((at, 4))) = curve::float_keys(&adult, c) else {
                        continue;
                    };
                    if !TRANSLATIONS.contains(&target) || !seen.insert(at) {
                        continue;
                    }
                    let was = floats_at::<4>(&adult, at).unwrap();
                    let is = floats_at::<4>(&resized, at).unwrap();
                    for (is, was) in is.into_iter().zip(was) {
                        assert!((is - was * ratio).abs() < 1e-6, "{}: {was} to {is}", t.name);
                    }
                }
            }
        }
        assert!(seen.len() > 20, "{}", seen.len());
    }

    #[test]
    fn an_adult_archive_resized_to_the_child_has_his_legs_and_keeps_its_size() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let read = |name: &crate::known::Name| romfs.read(&anim_file(name)).unwrap();
        let child = read(field::PLAYER_CHILD_01_ANIMATION);
        let adult = read(field::PLAYER_ADULT_02_H_ANIMATION);
        let mut resized = adult.clone();
        let done = resize(&mut resized, &skeleton(&child).unwrap()).unwrap();
        // The research note's counts, from the spike's script, and since then
        // the bone a lifted thing hangs from, one in each clip.
        let counts = (done.clips, done.bones, done.curves);
        assert_eq!(counts, (525, 116_025 + 525, 35_026 + 217));
        assert_eq!(resized.len(), adult.len());
        let leg_of = |d: &[u8]| leg(&skeleton(d).unwrap()).unwrap();
        assert!((leg_of(&resized) - leg_of(&child)).abs() < 1e-4);
        assert!(
            leg_of(&adult) > leg_of(&child) * 1.5,
            "the adult's are longer"
        );
    }

    /// Unscaled, a silver rock floated a third of a metre over the child's
    /// hands.
    #[test]
    fn a_rock_the_child_holds_comes_down_with_his_hips_and_no_nearer() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let read = |name: &crate::known::Name| romfs.read(&anim_file(name)).unwrap();
        let child = read(field::PLAYER_CHILD_01_ANIMATION);
        let adult = read(field::PLAYER_ADULT_02_ANIMATION);
        let mut resized = adult.clone();
        resize(&mut resized, &skeleton(&child).unwrap()).unwrap();
        // Where the hold starts, and each height curve's scale and offset.
        let hold = |d: &[u8], bone: &crate::known::Name| {
            let named = |&(name, _): &(&str, usize)| name == field::LIFT_WAIT_ROCK_M.get();
            let (_, at) = clips(d).find(named).unwrap();
            let (first, count) = tracks(d, at).unwrap();
            let t = (0..count)
                .map(|i| track(d, first + i * TRACK).unwrap())
                .find(|t| t.name == bone.get())
                .unwrap();
            let curve = (0..t.curve_count)
                .map(|j| t.curves + j * curve::SIZE)
                .find(|&c| u32_at(d, c + TARGET) == Some(TRANSLATIONS[HEIGHT]))
                .unwrap();
            (
                t.translation.unwrap().1,
                floats_at::<2>(d, curve + SCALE).unwrap(),
            )
        };
        let legs = (leg(&skeleton(&child).unwrap()).unwrap()
            / leg(&skeleton(&adult).unwrap()).unwrap()) as f32;
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        for bone in [field::SKL_ROOT, field::WEAPON_ROOT] {
            let ((was, was_curve), (now, curve)) = (hold(&adult, bone), hold(&resized, bone));
            assert!(near(now[HEIGHT], was[HEIGHT] * legs), "{bone}");
            for (now, was) in curve.into_iter().zip(was_curve) {
                assert!(near(now, was * legs), "{bone}'s curve");
            }
        }
        let ahead = |d: &[u8]| hold(d, field::WEAPON_ROOT).0[2];
        assert_eq!(ahead(&resized), ahead(&adult));
    }

    /// The eyelids bound to the other Link's angles rolled the child's
    /// eyes back through every borrowed clip.
    #[test]
    fn unbound_eyelids_bind_no_track_and_the_eyes_still_do() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let read = |name: &crate::known::Name| romfs.read(&anim_file(name)).unwrap();
        for name in [
            field::PLAYER_ADULT_CBA_ANIMATION,
            field::PLAYER_CHILD_CBA_ANIMATION,
        ] {
            let shipped = read(name);
            let bones = |d: &[u8]| -> HashSet<String> {
                (animations(d).into_iter())
                    .flat_map(|(_, tracks, count)| (0..count).map(move |i| tracks + i * TRACK))
                    .filter_map(|at| track(d, at).map(|t| t.name.to_string()))
                    .collect()
            };
            let mut unbound = shipped.clone();
            let changed = unbind_eyelids(&mut unbound);
            let (before, after) = (bones(&shipped), bones(&unbound));
            let eyelids = before.iter().filter(|b| b.starts_with(EYELID)).count();
            assert!(eyelids > 0, "{name} animates eyelids");
            assert_eq!(changed, eyelids, "{name}: one name a bone");
            assert!(!after.iter().any(|b| b.starts_with(EYELID)), "{name}");
            assert!(after.contains(field::EYEBALL_L.get()), "{name}");
            assert_eq!(unbound.len(), shipped.len());
        }
    }
}

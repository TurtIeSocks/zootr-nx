//! A key ring holding its dungeon's boss key too: the boss key hangs in the
//! middle of the fan, a bit bigger than the small keys either side.
//!
//! The boss key's model hosts it, since its skull glows through a material
//! the small key's model hasn't got. Its body's mesh takes the small keys
//! and the hoop in, and their textures go where its back plate's were: the
//! front's drawing serves both plates, the same one twice.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Lod, Texture, lods, replace_mesh, set_bone_translation, skeleton};
use ounce_romfs::ModBuilder;

use super::rings::{self, BOW, Hoop, SLOT, append};
use crate::known::{Name, field};
use crate::paint::{Color, Corner, Host};

/// The boss key's two shapes.
const BODY: &Name = field::BODY_MT_ITEM_DUNGEON_BOSS_KEY;
const SKULL: &Name = field::SKULL_MT_ITEM_DUNGEON_BOSS_KEY_GEM;
/// The bone both keys hang from.
const BONE: &Name = field::SKL_ROOT;

/// How far right of and below the front plate's drawing the back's is, in
/// u and v.
const BACK: [f32; 2] = [0.1962, 0.4594];
/// Where the small key's textures go, from here to the far corner: past
/// the skull's drawing, and below the front plate's.
const ROOM: [f32; 2] = [0.455, 0.56];

/// The small key's level of detail each of the boss key's four draws.
const LEVELS: [usize; 4] = [0, 3, 6, 8];
/// The boss key's height in small keys, how much of it is above the
/// hoop's middle, and how many slots are between it and the key either side.
const SIZE: f32 = 1.3;
const ABOVE: f32 = 0.1;
const GAP: f32 = 2.7;

/// The ring `name` of `keys` of `small`'s and `boss`'s own, every key
/// tinted `tint`.
pub(super) fn write(
    builder: &mut ModBuilder,
    name: &str,
    (small, boss): (&Host, &Host),
    keys: usize,
    tint: Color,
) -> Result<()> {
    let model = model(&boss.model, &small.model, keys)?;
    let ring = small.painted(tint, &rings::CORNER)?;
    let corner = Corner {
        draw: &|t, _, kind| {
            if let Some((_, ring)) = ring.iter().find(|(k, _)| *k == kind) {
                paste(t, ring);
            }
            Ok(())
        },
        holds: &in_room,
    };
    boss.write_as(builder, name, &model, tint, Some(&corner))
}

/// `boss`, the boss key's model, as a ring of itself and `keys` of `small`,
/// the small key's, as tall as the small key and centred where it is.
fn model(boss: &[u8], small: &[u8], keys: usize) -> Result<Vec<u8>> {
    let key = lods(small, rings::SHAPE)?;
    let (body, skull) = (lods(boss, BODY)?, lods(boss, SKULL)?);
    ensure!(
        body.len() == LEVELS.len() && skull.len() == LEVELS.len(),
        "the boss key has {} and {} levels of detail",
        body.len(),
        skull.len()
    );
    let hoop = Hoop::new();
    let hang = Hang::new(&body[0], &key[0]);
    let (boss_at, keys_at) = angles(keys);
    let mut bodies = Vec::new();
    let mut skulls = Vec::new();
    for ((body, skull), level) in body.iter().zip(&skull).zip(LEVELS) {
        let mut ring = Lod::default();
        for &angle in &keys_at {
            append(&mut ring, &hoop.turned(&key[level], angle));
        }
        append(&mut ring, &hoop.lod(level));
        for v in &mut ring.vertices {
            v.uv = std::array::from_fn(|k| ROOM[k] + v.uv[k] * (1.0 - ROOM[k]));
        }
        append(&mut ring, &hoop.turned(&hang.on(&one_plate(body)), boss_at));
        bodies.push(ring);
        skulls.push(hoop.turned(&hang.on(skull), boss_at));
    }
    let fit = rings::Fit::new(&bodies[0], &key[0]);
    (bodies.iter_mut().chain(&mut skulls)).for_each(|lod| fit.apply(lod));
    let ring = replace_mesh(&replace_mesh(boss, BODY, &bodies)?, SKULL, &skulls)?;
    // Hung where the small key hangs, so whatever turns one turns the ring
    // about the same point.
    set_bone_translation(&ring, BONE, bone(small)?)
}

/// Where a model's [`BONE`] hangs.
fn bone(model: &[u8]) -> Result<[f32; 3]> {
    let bones = skeleton(model)?;
    let at = bones
        .bone(BONE)
        .with_context(|| format!("no bone {BONE}"))?;
    Ok(bones.parts[at].translate)
}

/// The boss key's turn about the hoop, and each of `keys` small keys', half
/// either side of it, the whole centred on the bottom.
fn angles(keys: usize) -> (f32, Vec<f32>) {
    let left = keys.div_ceil(2);
    let slot = |k: usize| match k < left {
        true => k as f32 + 1.0 - left as f32 - GAP,
        false => (k - left) as f32 + GAP,
    };
    let ends = [slot(0), if keys > left { slot(keys - 1) } else { 0.0 }];
    let middle = (ends[0] + ends[1]) / 2.0;
    let turn = |slot: f32| (slot - middle) * SLOT;
    (turn(0.0), (0..keys).map(|k| turn(slot(k))).collect())
}

/// How the boss key goes from its own space to the small key's, the hoop
/// through its crest.
struct Hang {
    size: f32,
    /// Its height that sits at the bow's.
    at: f32,
}

impl Hang {
    fn new(boss: &Lod, key: &Lod) -> Self {
        let ((lo, hi), (key_lo, key_hi)) = (boss.bounds(), key.bounds());
        let tall = hi[1] - lo[1];
        Self {
            size: SIZE * (key_hi[1] - key_lo[1]) / tall,
            at: hi[1] - ABOVE * tall,
        }
    }

    fn on(&self, lod: &Lod) -> Lod {
        let mut lod = lod.clone();
        for v in &mut lod.vertices {
            let [x, y, z] = v.position;
            v.position = [
                BOW[0] + x * self.size,
                BOW[1] + (y - self.at) * self.size,
                BOW[2] + z * self.size,
            ];
        }
        lod
    }
}

/// `body` with its back plate drawn as its front is.
fn one_plate(body: &Lod) -> Lod {
    let mut body = body.clone();
    for v in &mut body.vertices {
        if on_back(v.uv) {
            v.uv = std::array::from_fn(|k| v.uv[k] - BACK[k]);
        }
    }
    body
}

/// Whether `uv` is on the back plate's drawing: the bottom of the
/// textures, and its crest's point, which reaches up between the feet of
/// the front plate's and a side's.
fn on_back([u, v]: [f32; 2]) -> bool {
    let point = [0.696, 0.46];
    v > 0.545 || (u - point[0]).abs() < 1.15 * (v - point[1])
}

/// `ring`, a key ring's texture, drawn over `t`'s [`ROOM`], the boss key's
/// of the same kind.
fn paste(t: &mut Texture, ring: &Texture) {
    // The texel of `ring` at or before texel `at` of `len`, and how far past
    // its middle.
    let from = |at: usize, len: usize, room: f32, to: usize| {
        let share = ((at as f32 + 0.5) / len as f32 - room) / (1.0 - room);
        let texel = (share * to as f32 - 0.5).clamp(0.0, to as f32 - 1.0);
        let first = (texel as usize).min(to - 2);
        (first, texel - first as f32)
    };
    for y in 0..t.height {
        for x in 0..t.width {
            if !in_room(t.width, t.height, x, y) {
                continue;
            }
            let (x0, right) = from(x, t.width, ROOM[0], ring.width);
            let (y0, down) = from(y, t.height, ROOM[1], ring.height);
            for c in 0..4 {
                let texel = |x: usize, y: usize| ring.rgba[4 * (y * ring.width + x) + c] as f32;
                let row = |y: usize| texel(x0, y) * (1.0 - right) + texel(x0 + 1, y) * right;
                let value = row(y0) * (1.0 - down) + row(y0 + 1) * down;
                t.rgba[4 * (y * t.width + x) + c] = value.round() as u8;
            }
        }
    }
}

/// Whether texel `x`, `y` of a `w` by `h` texture is in [`ROOM`].
fn in_room(w: usize, h: usize, x: usize, y: usize) -> bool {
    in_room_uv([(x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32])
}

fn in_room_uv([u, v]: [f32; 2]) -> bool {
    u >= ROOM[0] && v >= ROOM[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::key_tints::{BOSS_LOOK, SMALL_LOOK};

    fn hosts() -> Option<(Host, Host)> {
        let romfs = dev_dump()?;
        let read = |look| Host::read(&romfs, look).unwrap();
        Some((read(&SMALL_LOOK), read(&BOSS_LOOK)))
    }

    /// `lod`'s triangles, as the UVs of their corners.
    fn drawn(lod: &Lod) -> impl Iterator<Item = [[f32; 2]; 3]> + '_ {
        let uv = |i: &u16| lod.vertices[*i as usize].uv;
        (lod.indices.as_chunks::<3>().0.iter()).map(move |[a, b, c]| [uv(a), uv(b), uv(c)])
    }

    #[test]
    fn the_small_keys_go_either_side_of_the_boss_key_clear_of_it() {
        for keys in 1..=9 {
            let (boss, at) = angles(keys);
            assert_eq!(at.len(), keys);
            let left = at.iter().filter(|&&a| a < boss).count();
            assert_eq!(left, keys.div_ceil(2), "{keys}");
            for (k, a) in at.iter().enumerate() {
                assert!((a - boss).abs() > GAP * SLOT - 1e-5, "{keys}: {k}");
                assert!(at[..k].iter().all(|b| a - b > SLOT - 1e-5), "{keys}: {k}");
            }
            let ends = at.iter().chain([&boss]);
            let (lo, hi) = ends.fold((f32::MAX, f32::MIN), |(l, h), &a| (l.min(a), h.max(a)));
            assert!((lo + hi).abs() < 1e-5, "{keys}: {lo} {hi}");
        }
    }

    #[test]
    fn the_back_plate_s_drawing_is_the_front_s_and_moving_it_empties_the_room() {
        let Some((_, boss)) = hosts() else { return };
        let body = lods(&boss.model, BODY).unwrap();
        for (level, lod) in body.iter().enumerate() {
            for tri in drawn(lod) {
                let back = tri.map(on_back);
                assert!(back == [back[0]; 3], "level {level}: {tri:?} is cut");
            }
            for uv in drawn(&one_plate(lod)).flatten() {
                assert!(!in_room_uv(uv), "level {level}: {uv:?}");
                assert!(uv.iter().all(|c| (0.0..=1.0).contains(c)), "{uv:?}");
            }
        }
        for lod in lods(&boss.model, SKULL).unwrap() {
            assert!(drawn(&lod).flatten().all(|uv| !in_room_uv(uv)));
        }
        // What each of the back's corners shows there and on the front.
        for (kind, t) in boss.painted([255; 3], &NOTHING).unwrap() {
            let texel = |[u, v]: [f32; 2]| {
                let (x, y) = (u * t.width as f32, v * t.height as f32);
                i32::from(t.rgba[4 * (y as usize * t.width + x as usize)])
            };
            let mut off = Vec::new();
            for uv in drawn(&body[0]).flatten().filter(|&uv| on_back(uv)) {
                let front = std::array::from_fn(|k| uv[k] - BACK[k]);
                off.push((texel(uv) - texel(front)).abs());
            }
            off.sort();
            // The skull's own maps have no plate on them.
            if SMALL_LOOK.kinds.contains(&kind) {
                assert!(off[off.len() / 2] < 16, "{kind}: {}", off[off.len() / 2]);
            }
        }
    }

    const NOTHING: Corner<'static> = Corner {
        draw: &|_, _, _| Ok(()),
        holds: &|_, _, _, _| false,
    };

    #[test]
    fn a_ring_holds_the_boss_key_whole_with_every_small_key_and_hangs_as_one() {
        let Some((small, boss)) = hosts() else { return };
        let key = lods(&small.model, rings::SHAPE).unwrap();
        let (body, skull) = (
            lods(&boss.model, BODY).unwrap(),
            lods(&boss.model, SKULL).unwrap(),
        );
        for keys in [4, 5, 8] {
            let ring = model(&boss.model, &small.model, keys).unwrap();
            let (made, gem) = (lods(&ring, BODY).unwrap(), lods(&ring, SKULL).unwrap());
            for (i, level) in LEVELS.into_iter().enumerate() {
                let hoop = Hoop::new().lod(level);
                let count =
                    |of: fn(&Lod) -> usize| keys * of(&key[level]) + of(&hoop) + of(&body[i]);
                assert_eq!(
                    made[i].vertices.len(),
                    count(|l| l.vertices.len()),
                    "{keys}"
                );
                assert_eq!(made[i].indices.len(), count(|l| l.indices.len()), "{keys}");
                assert_eq!(gem[i].indices, skull[i].indices);
                // The keys and the hoop draw from the room, the boss key
                // from the rest.
                let small = keys * key[level].vertices.len() + hoop.vertices.len();
                let mut uvs = made[i].vertices.iter().map(|v| in_room_uv(v.uv));
                assert!(uvs.by_ref().take(small).all(|r| r) && !uvs.any(|r| r));
            }
            let ((lo, hi), (key_lo, key_hi)) = (made[0].bounds(), key[0].bounds());
            for k in 0..3 {
                assert!(((lo[k] + hi[k]) - (key_lo[k] + key_hi[k])).abs() < 1e-3);
            }
            assert!(((hi[1] - lo[1]) - (key_hi[1] - key_lo[1])).abs() < 1e-3);
            assert_eq!(bone(&ring).unwrap(), bone(&small.model).unwrap());
        }
    }

    #[test]
    fn a_ring_s_texture_fills_the_room_and_nothing_past_it() {
        let size = 64;
        let flat = |v: u8| Texture {
            name: String::new(),
            width: size,
            height: size,
            rgba: vec![v; 4 * size * size],
        };
        // The ring's left half dark and its right half light.
        let mut ring = flat(200);
        for (i, px) in ring.rgba.chunks_mut(4).enumerate() {
            if i % size < size / 2 {
                px.fill(50);
            }
        }
        let mut t = flat(0);
        paste(&mut t, &ring);
        for (i, px) in t.rgba.chunks(4).enumerate() {
            let (x, y) = (i % size, i / size);
            assert_eq!(px[0] > 0, in_room(size, size, x, y), "{x} {y}");
        }
        let row = |x: usize| t.rgba[4 * ((size - 1) * size + x)];
        assert_eq!((row(size / 2), row(size - 1)), (50, 200));
    }
}

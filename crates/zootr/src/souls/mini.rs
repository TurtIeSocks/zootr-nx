//! Each soul's look: its boss, small, as the enemy dictionary shows it.
//! The dictionary's actor for each boss names the model and what it plays
//! on it: a pose, and the bones it hides. Both are baked into a copy of the
//! model, shrunk to a pickup's size and stood on its origin. The animations
//! a soul's copy plays (the small key's and the items' own) set the two root
//! bones by name: the root spins, and the skeleton root under it takes the
//! key's tilt and size. So the copy's root rests unmoved and unturned, its
//! place moved into the bones under it, and it spins the boss about its
//! middle as a key spins. Its skeleton root is renamed, so the key's tilt moves nothing.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use ounce_formats::{
    Base, Parts, Shape, Skeleton, attribute, attributes, bases, hide_shape, materials,
    posed_vertices, rename_keeping, rename_whole, repose, scale_points, shapes_of, skeleton,
};
use ounce_romfs::{ModBuilder, Romfs};

use crate::fish::look::{Anim, Shown};
use crate::known::{Name, actor, field};
use crate::model::model_path;

/// Each soul's boss as the enemy dictionary shows it, in [`super::SOULS`]'
/// order. Ganon's is the beast he turns into.
pub(super) const BOSSES: [&Name; super::SOULS.len()] = [
    actor::ENEMY_DUNGEON_BOSS_GOHMA_DICTIONARY,
    actor::ENEMY_DUNGEON_BOSS_DODONGO_DICTIONARY,
    actor::ENEMY_DUNGEON_BOSS_BARINADE_DICTIONARY,
    actor::ENEMY_DUNGEON_BOSS_PHANTOM_GANON_DICTIONARY,
    actor::ENEMY_DUNGEON_BOSS_VOLVAGIA_DICTIONARY,
    actor::ENEMY_DUNGEON_BOSS_MORPHA_DICTIONARY,
    actor::ENEMY_DUNGEON_BOSS_BONGO_BONGO_DICTIONARY,
    actor::ENEMY_DUNGEON_BOSS_TWINROVA_DICTIONARY,
    actor::ENEMY_DUNGEON_BOSS_GANON_DICTIONARY,
];

/// How long a mini boss's longest side is, in metres: a little taller than
/// a small key.
const SIZE: f32 = 0.6;

/// What each mini boss's name starts with: ours, as `_Rando_` says, so
/// nothing looks for it in the dump.
const MINI: &str = "Item_Rando_SoulMini";

/// What the skeleton root's name says in place of the root's: a word of the
/// same length.
const SOUL: &str = "Soul";

/// A soul's mini boss: the model's name and bytes, and the dump's file it
/// was made from.
pub(super) struct Mini {
    pub name: String,
    pub data: Vec<u8>,
    pub like: String,
}

/// What the dictionary shows of soul `n`'s boss.
pub(super) fn shown(romfs: &Romfs, n: usize) -> Result<Shown> {
    Shown::of(&ounce_romfs::ActorPack::load(romfs, BOSSES[n - 1])?)
}

/// Soul `n`'s mini boss, made from the dump as [`write`] writes it.
pub(super) fn mini(romfs: &Romfs, n: usize) -> Result<Mini> {
    let shown = shown(romfs, n)?;
    ensure!(
        shown.project == shown.fmdb,
        "{}: a model in another project",
        shown.fmdb
    );
    let like = shown.model();
    let data = romfs.read(&like)?;
    let read = |path: &str| romfs.read(path);
    let skel = skeleton(&data)?;
    let mut moved: BTreeMap<String, Base> = BTreeMap::new();
    for v in shown.variations.iter().filter(|v| v.kind == Anim::Pose) {
        moved.extend(bases(&read(&v.archive())?, &v.anim)?.unwrap_or_default());
    }
    let parts = skel.posed_parts(|bone| moved.get(bone).copied());
    let hidden = shown.hidden(&read)?;
    let shapes = shapes_of(&data)?;
    let drawn: BTreeSet<&str> = (shapes.iter())
        .filter(|s| !skel.names.get(s.bone).is_some_and(|b| hidden.contains(b)))
        .map(|s| s.name.as_str())
        .collect();
    let world = skel.placed(&parts);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for shape in &drawn {
        for p in posed_vertices(&data, &skel, shape, &world)? {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
    }
    let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
    ensure!(longest > 0.0, "{}: nothing drawn", shown.fmdb);
    let by = SIZE / longest;
    // Centred over the origin, standing on it.
    let offset = [
        -(lo[0] + hi[0]) / 2.0 * by,
        -lo[1] * by,
        -(lo[2] + hi[2]) / 2.0 * by,
    ];
    let rest: Vec<_> = (parts.iter().zip(&skel.parents))
        .map(|(part, parent)| {
            let mut part = *part;
            let moved = if parent.is_none() { offset } else { [0.0; 3] };
            for (t, m) in part.translate.iter_mut().zip(moved) {
                *t = *t * by + m;
            }
            part
        })
        .collect();
    let rest = rooted(&skel, &shapes, rest)?;
    let mut out = repose(&data, &rest, by)?;
    let every: BTreeSet<&str> = shapes.iter().map(|s| s.name.as_str()).collect();
    for shape in every {
        for points in ["_p0".to_owned()]
            .into_iter()
            .chain(pivots(&data, shape, longest)?)
        {
            out = scale_points(&out, shape, &points, by)?;
        }
        if !drawn.contains(shape) {
            out = hide_shape(&out, shape)?;
        }
    }
    let skl = field::SKL_ROOT.get();
    out = rename_whole(&out, skl, &skl.replace(field::ROOT.get(), SOUL))?;
    // The boss's own textures stay its own: the copy draws with them.
    let textures: BTreeSet<String> = (materials(&data)?.into_iter())
        .flat_map(|m| m.textures)
        .filter(|t| t.contains(&shown.project))
        .collect();
    let kept: Vec<&str> = textures.iter().map(String::as_str).collect();
    let name = named(n, shown.project.len());
    let data = rename_keeping(&out, &shown.project, &name, &kept)?;
    Ok(Mini { name, data, like })
}

/// `rest` with `Root`'s place moved into the bones under it, so `Root`
/// rests unmoved, unturned and at its size: where a spin's first frame
/// sets it. Each bone keeps its place in the model. `Root` carries no
/// shape, so nothing drawn moves.
fn rooted(skel: &Skeleton, shapes: &[Shape], mut rest: Vec<Parts>) -> Result<Vec<Parts>> {
    let root = skel.bone(field::ROOT.get()).context("no Root")?;
    ensure!(skel.parents[root].is_none(), "Root has a parent");
    ensure!(
        !skel.matrices.contains(&root) && !shapes.iter().any(|s| s.skin == 0 && s.bone == root),
        "Root carries a shape"
    );
    let top = rest[root];
    ensure!(top.scale == [1.0; 3], "Root is sized {:?}", top.scale);
    let turned = |v: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|row| (0..3).map(|k| top.turn[row][k] * v[k]).sum())
    };
    for b in (0..rest.len()).filter(|&b| skel.parents[b] == Some(root)) {
        let part = &mut rest[b];
        let moved = turned(part.translate);
        part.translate = std::array::from_fn(|k| moved[k] + top.translate[k]);
        part.turn = std::array::from_fn(|row| {
            std::array::from_fn(|col| (0..3).map(|k| top.turn[row][k] * part.turn[k][col]).sum())
        });
    }
    rest[root] = Parts {
        scale: [1.0; 3],
        turn: std::array::from_fn(|row| std::array::from_fn(|col| f32::from(row == col))),
        translate: [0.0; 3],
    };
    Ok(rest)
}

/// How near its vertex, on average, a pivot lies: a share of the model's
/// size.
const PIVOT: f32 = 0.05;

/// The float color attributes of shape `shape` that hold points in the
/// model's space, as `_p0` does: a pivot its shader turns each vertex
/// about. Volvagia's flames have one, and drew at her full size about a
/// mini whose vertices shrank. Each lies on average within [`PIVOT`] of
/// `size` from its vertex (about 1% for hers); a length or a scale kept
/// the same way lies far off (80% and more).
fn pivots(data: &[u8], shape: &str, size: f32) -> Result<Vec<String>> {
    let positions = attribute(data, shape, "_p0")?;
    let mut out = Vec::new();
    for a in attributes(data, shape)? {
        if !a.name.starts_with("_c") || a.format & 0xff != FLOAT {
            continue;
        }
        let points = attribute(data, shape, &a.name)?;
        let gap: f32 = (positions.iter().zip(&points))
            .map(|(p, c)| (0..3).map(|k| (p[k] - c[k]).powi(2)).sum::<f32>().sqrt())
            .sum();
        if gap / (positions.len() as f32) < PIVOT * size {
            out.push(a.name);
        }
    }
    Ok(out)
}

/// The low byte of a vertex attribute's format that says its values are
/// floats.
const FLOAT: u32 = 5;

/// Soul `n`'s mini boss's name, as long as its boss's model's.
pub(super) fn name(romfs: &Romfs, n: usize) -> Result<String> {
    Ok(named(n, shown(romfs, n)?.project.len()))
}

/// A mini boss's name `len` long: [`MINI`] and soul `n`'s number.
fn named(n: usize, len: usize) -> String {
    format!("{MINI}{n:0width$}", width = len - MINI.len())
}

/// Writes soul `n`'s mini boss and gives its model's name.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder, n: usize) -> Result<String> {
    let mini = mini(romfs, n)?;
    builder.add(&model_path(&mini.name), &mini.data, &mini.like)?;
    Ok(mini.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    /// Each drawn vertex of `data` where the game draws it with `Root`
    /// turned `spin` radians about up and the other bones at rest, a skin
    /// through the file's binds.
    fn drawn(data: &[u8], spin: f32) -> Vec<(String, Vec<[f32; 3]>, Vec<usize>)> {
        let skel = skeleton(data).unwrap();
        let root = skel.bone(field::ROOT.get()).unwrap();
        let (sin, cos) = spin.sin_cos();
        let mut parts = skel.parts.clone();
        parts[root].turn = [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]];
        let world = skel.placed(&parts);
        (shapes_of(data).unwrap().into_iter())
            .map(|s| {
                let at = posed_vertices(data, &skel, &s.name, &world).unwrap();
                let tris = ounce_formats::triangles(data, &s.name).unwrap();
                (s.name, at, tris)
            })
            .filter(|(_, _, tris)| !tris.is_empty())
            .collect()
    }

    #[test]
    fn the_files_list_is_fresh() {
        let Some(romfs) = dev_dump() else { return };
        let mut want = BTreeSet::from([super::super::look::ICON.to_owned()]);
        for n in 1..=BOSSES.len() {
            let shown = shown(&romfs, n).unwrap();
            want.insert(shown.model());
            let read = shown.variations.iter().filter(|v| v.kind != Anim::Material);
            want.extend(read.map(|v| v.archive()));
        }
        let have: BTreeSet<String> = super::super::FILES.iter().map(|f| f.to_string()).collect();
        assert_eq!(have, want);
    }

    /// Volvagia's flames turn about pivots that shrink with her.
    #[test]
    fn volvagias_pivots_shrink_with_her() {
        let Some(romfs) = dev_dump() else { return };
        let mini = mini(&romfs, 5).unwrap();
        let held: Vec<String> = (shapes_of(&mini.data).unwrap().into_iter())
            .flat_map(|s| pivots(&mini.data, &s.name, SIZE).unwrap())
            .collect();
        assert_eq!(held.len(), 3, "{held:?}");
    }

    /// The corners of what `data` draws with `Root` turned `spin`.
    fn corners(data: &[u8], spin: f32) -> ([f32; 3], [f32; 3]) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (_, at, tris) in drawn(data, spin) {
            for &i in &tris {
                for a in 0..3 {
                    lo[a] = lo[a].min(at[i][a]);
                    hi[a] = hi[a].max(at[i][a]);
                }
            }
        }
        (lo, hi)
    }

    /// The spin a pickup plays turns the root about up, and the skeleton
    /// root takes the key's tilt. Each mini boss keeps its root, resting unmoved and
    /// unturned, and turns about its middle with it, standing where it
    /// stood. The skeleton root is renamed, so the tilt moves nothing.
    #[test]
    fn every_mini_boss_spins_about_its_middle() {
        let Some(romfs) = dev_dump() else { return };
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for n in 1..=BOSSES.len() {
            let mini = mini(&romfs, n).unwrap();
            let skel = skeleton(&mini.data).unwrap();
            assert!(!skel.names.iter().any(|b| b == field::SKL_ROOT.get()));
            let root = skel.bone(field::ROOT.get()).unwrap();
            let rest = skel.parts[root];
            assert_eq!(skel.parents[root], None, "soul {n}");
            assert_eq!(
                (rest.scale, rest.turn, rest.translate),
                ([1.0; 3], identity, [0.0; 3]),
                "soul {n}"
            );
            let (lo, hi) = corners(&mini.data, 0.0);
            // Turned about the middle, it stays as tall and within the
            // circle the rest's corners reach.
            let reach = lo[0].hypot(lo[2]) + 0.01;
            for spin in [0.7, 1.9, 3.1, 4.4] {
                let (l, h) = corners(&mini.data, spin);
                for (a, b) in [(l[0], h[0]), (l[2], h[2])] {
                    assert!(
                        a >= -reach && b <= reach,
                        "soul {n} at {spin}: {l:?}..{h:?}"
                    );
                }
                assert!((l[1] - lo[1]).abs() < 0.001, "soul {n} at {spin}");
                assert!((h[1] - hi[1]).abs() < 0.001, "soul {n} at {spin}");
            }
        }
    }

    #[test]
    fn every_mini_boss_stands_on_its_origin_at_its_size() {
        let Some(romfs) = dev_dump() else { return };
        for n in 1..=BOSSES.len() {
            let mini = mini(&romfs, n).unwrap();
            assert_eq!(mini.name.len(), shown(&romfs, n).unwrap().project.len());
            let (lo, hi) = corners(&mini.data, 0.0);
            let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
            let near = |a: f32, b: f32| (a - b).abs() < 0.01;
            assert!(near(longest, SIZE), "soul {n}: {lo:?}..{hi:?}");
            assert!(near(lo[1], 0.0), "soul {n}: {lo:?}..{hi:?}");
            assert!(
                near(lo[0], -hi[0]) && near(lo[2], -hi[2]),
                "soul {n}: {lo:?}..{hi:?}"
            );
            if let Ok(dir) = std::env::var("ZOOTR_SOUL_OBJ") {
                let mut obj = String::new();
                let mut base = 1;
                for (name, at, tris) in drawn(&mini.data, 0.0) {
                    obj += &format!("o {name}\n");
                    for p in &at {
                        obj += &format!("v {} {} {}\n", p[0], p[1], p[2]);
                    }
                    for t in tris.chunks(3) {
                        obj += &format!("f {} {} {}\n", t[0] + base, t[1] + base, t[2] + base);
                    }
                    base += at.len();
                }
                std::fs::write(format!("{dir}/soul{n}.obj"), obj).unwrap();
            }
        }
    }
}

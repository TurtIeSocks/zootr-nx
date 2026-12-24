//! A map's collision meshes as the game's collision filter sorts them.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::ShapeMesh;
use ounce_formats::vec3::{add, bounds, cross, dot, flat_area, length, normalized, scale, sub};
use ounce_romfs::Romfs;

use super::formats::print_types;
use super::tally;
use zootr_derive::nav::filter::Filter;
use zootr_derive::nav::mesh::{self, MeshUse};
use zootr_game::checks::xyz;
use zootr_game::placed;

/// How far below a placement's feet its floor may be and still count as
/// under it, and how far above (a foot sunk into the floor).
const BELOW: f32 = 0.3;
const ABOVE: f32 = 0.1;
/// How far down the floor under a placement is looked for.
const LOOK: f32 = 3.0;
/// How far out from a placement's origin its footprint is sampled: a
/// chest stands over a seam between two pieces as often as not.
const FOOT: f32 = 0.5;

/// The least a box's every side measures, in m, for [`boxes`].
const BOX_SIDE: f32 = 1.5;
/// How much of a box's top its upward faces must cover.
const BOX_TOP: f32 = 0.98;

/// Every `__Physical` mesh in the dump that is a plain box: its top flat and
/// whole, and every side at least [`BOX_SIDE`]. Prints its size, its
/// vertex count and its top's material, widest top first.
pub fn boxes(romfs: &Romfs, game: &Path) -> Result<()> {
    let filter = Filter::get(romfs)?;
    let name = |names: &[String], n: u32| names.get(n as usize).cloned().unwrap_or_default();
    let mut found = Vec::new();
    each_mesh(romfs, game, "__Physical.", |piece, m| {
        let Some((lo, hi)) = m.bounds() else {
            return;
        };
        let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        if size.iter().any(|&s| s < BOX_SIDE) {
            return;
        }
        let mut top = 0.0;
        let mut material = None;
        for (t, &mat) in m.triangles.iter().zip(&m.triangle_materials) {
            let [a, b, c] = t.map(|v| m.vertices[v as usize]);
            if [a, b, c].iter().any(|v| (v[1] - hi[1]).abs() > 0.01) {
                continue;
            }
            top += flat_area(a, b, c);
            material = m.materials.get(usize::from(mat));
        }
        if top < BOX_TOP * size[0] * size[2] {
            return;
        }
        let surface = material.map_or_else(String::new, |mat| {
            format!(
                "{} {:?}",
                name(&filter.materials, mat.material),
                filter.tag_names(mat.tags)
            )
        });
        found.push((size, m.vertices.len(), piece.to_owned(), surface));
    })?;
    found.sort_by(|a, b| (b.0[0] * b.0[2]).total_cmp(&(a.0[0] * a.0[2])));
    for (size, vertices, piece, surface) in &found {
        println!(
            "{piece}: {:.2} wide, {:.2} deep, {:.2} tall, {vertices} vertices, top {surface}",
            size[0], size[2], size[1]
        );
    }
    Ok(())
}

/// Prints the size of the dump's mesh `name`: its vertex and triangle
/// counts and the box it fills.
pub fn mesh(romfs: &Romfs, game: &Path, name: &str) -> Result<()> {
    let mesh =
        mesh::mesh(romfs, game, name)?.with_context(|| format!("the dump has no mesh {name}"))?;
    let xyz = |p: [f32; 3]| format!("{:.3},{:.3},{:.3}", p[0], p[1], p[2]);
    let (lo, hi) = mesh.bounds().context("the mesh has no vertices")?;
    println!(
        "{} vertices, {} triangles, from {} to {}",
        mesh.vertices.len(),
        mesh.triangles.len(),
        xyz(lo),
        xyz(hi)
    );
    Ok(())
}

/// Prints the dump's collision mesh `name` in full: its file's types, its
/// sections, its tag runs and its materials.
pub fn types(romfs: &Romfs, game: &Path, name: &str) -> Result<()> {
    let bytes = zootr_derive::nav::dump_file(romfs, game, &format!("Phive/Shape/Dcc/{name}."))?;
    let bytes = bytes.with_context(|| format!("no mesh {name}"))?;
    print_types(&bytes)?;
    let m = ShapeMesh::parse(&bytes)?;
    println!("sections {:?}", m.section_sizes);
    for (key, tag) in &m.tag_runs {
        println!("tag run {key:#x} ({key}) -> {tag}");
    }
    let filter = Filter::get(romfs)?;
    for (i, mat) in m.materials.iter().enumerate() {
        let name = |names: &[String], n: u32| names.get(n as usize).cloned().unwrap_or_default();
        println!(
            "material {i}: {} / {}, tags {:?}",
            name(&filter.materials, mat.material),
            name(&filter.sub_materials, mat.sub),
            filter.tag_names(mat.tags)
        );
    }
    Ok(())
}

/// Hands `f` each `Phive/Shape/Dcc/` mesh in the dump whose path contains
/// `part`, with its piece's name.
fn each_mesh(
    romfs: &Romfs,
    game: &Path,
    part: &str,
    mut f: impl FnMut(&str, ShapeMesh),
) -> Result<()> {
    const DIR: &str = "Phive/Shape/Dcc/";
    zootr_game::game::each_where(
        game,
        |path| path.starts_with(DIR) && path.contains(part),
        |path, data| {
            let mesh = ShapeMesh::parse(&romfs.dicts().decompress(&path, &data)?)?;
            let piece = path.trim_start_matches(DIR).split('.').next();
            f(piece.unwrap_or_default(), mesh);
            Ok(())
        },
    )
}

/// Every mesh in the dump whose material table carries shape tag `tag`,
/// with how many of its triangles take such a material.
pub fn tagged(romfs: &Romfs, game: &Path, tag: &str) -> Result<()> {
    let filter = Filter::get(romfs)?;
    let mut hits = BTreeMap::new();
    each_mesh(romfs, game, "", |piece, m| {
        let carries = |i: u16| {
            (m.materials.get(usize::from(i)))
                .is_some_and(|mat| filter.tag_names(mat.tags).contains(&tag))
        };
        let tagged: Vec<_> = (m.triangles.iter().zip(&m.triangle_materials))
            .filter(|&(_, &i)| carries(i))
            .flat_map(|(t, _)| t.map(|v| m.vertices[v as usize]))
            .collect();
        if !tagged.is_empty() {
            let (low, high) = bounds(tagged.iter().copied());
            hits.insert(
                piece.to_owned(),
                (tagged.len() / 3, m.triangles.len(), low, high),
            );
        }
    })?;
    for (name, (n, all, low, high)) in &hits {
        println!(
            "{name}: {n} of {all} triangles, from {} to {} in its actor's space",
            xyz(*low),
            xyz(*high)
        );
    }
    println!("{} meshes carry {tag}", hits.len());
    Ok(())
}

/// Prints each piece placed in `map` with a collision mesh once: how many
/// times it's placed, each mesh, whether it's an invisible wall (`air`)
/// or not (`solid`), what it does to Link (`foot`, `climb`, `unridable`,
/// or `none`), and each of its materials with its tags. With `under`,
/// the floor under each other placement instead: its height below the
/// placement's feet, and how many stand within [`BELOW`] of theirs.
pub fn collision(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    under: bool,
    at: Option<[f32; 3]>,
    near: Option<f32>,
) -> Result<()> {
    super::map_files(romfs, map)?;
    let placed = placed::placements_in(romfs, map)?;
    let filter = Filter::get(romfs)?;
    let mut uses: BTreeMap<&str, (usize, Vec<MeshUse>)> = BTreeMap::new();
    for p in &placed {
        tally(&mut uses, &p.name, || {
            mesh::mesh_names(romfs, filter, &p.name)
        })?;
    }
    if under {
        return floors_under(romfs, game, map, &placed, &uses);
    }
    let wanted: HashSet<&str> = (uses.values().flat_map(|(_, u)| u))
        .map(|u| u.name.as_str())
        .collect();
    let meshes = mesh::meshes(romfs, game, &wanted)?;
    if let Some(at) = at {
        let walls = mesh::walls(romfs, game, map, &placed)?;
        return triangles_at(filter, &placed, &uses, &meshes, &walls, at, near);
    }
    for (actor, (count, uses)) in uses.iter().filter(|(_, (_, u))| !u.is_empty()) {
        for u in uses {
            let Some(m) = meshes.get(&u.name) else {
                println!("{count:>4} {actor} {} missing", u.name);
                continue;
            };
            let t = mesh::touch(filter, u.body, m);
            let does = match (t.on_foot, t.climbing, t.ridable) {
                (false, false, _) => "none",
                (false, true, _) => "climb",
                (true, _, false) => "foot unridable",
                (true, _, true) => "foot",
            };
            let kind = if u.air { "air" } else { "solid" };
            let materials: Vec<String> = m.materials.iter().map(|m| material(filter, m)).collect();
            println!(
                "{count:>4} {actor} {} {kind} {does} {} tris [{}]",
                u.name,
                m.triangles.len(),
                materials.join(", ")
            );
        }
    }
    Ok(())
}

/// A mesh material as `Material/Sub` and its shape tags, as `Stone/Hot`
/// or `Stone/Undefined Slip+NoStick`.
pub(super) fn material(filter: &Filter, m: &ounce_formats::Material) -> String {
    let name = |list: &[String], i: u32| {
        list.get(i as usize)
            .cloned()
            .unwrap_or_else(|| i.to_string())
    };
    let tags = filter.tag_names(m.tags).join("+");
    format!(
        "{}/{}{}{}",
        name(&filter.materials, m.material),
        name(&filter.sub_materials, m.sub),
        if tags.is_empty() { "" } else { " " },
        tags,
    )
}

/// Prints the floor under each chest, pot and start spot: the highest
/// ridable solid floor from [`ABOVE`] over its feet to [`LOOK`] under
/// them, anywhere within [`FOOT`] of its origin.
fn floors_under(
    romfs: &Romfs,
    game: &Path,
    map: &str,
    placed: &[placed::Placement],
    uses: &BTreeMap<&str, (usize, Vec<MeshUse>)>,
) -> Result<()> {
    let walls = mesh::walls(romfs, game, map, placed)?;
    let stands = |p: &&placed::Placement| {
        let held = p.name.starts_with("Obj_") && zootr_derive::nav::kinds::is_chest_or_pot(&p.name);
        uses[p.name.as_str()].1.is_empty()
            && (held || p.name == zootr_game::known::actor::START_POS.get())
    };
    let ring = [(0.0, 0.0)].into_iter().chain((0..8).flat_map(|i| {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        [0.5, 1.0].map(|r| (FOOT * r * a.cos(), FOOT * r * a.sin()))
    }));
    let ring: Vec<(f32, f32)> = ring.collect();
    let (mut near, mut all) = (0, 0);
    for p in placed.iter().filter(stands) {
        let [x, y, z] = p.pose.at;
        let floor = (walls.solid.iter().filter(|w| w.ridable))
            .flat_map(|w| ring.iter().flat_map(|(dx, dz)| w.floors_at(x + dx, z + dz)))
            .filter(|&h| h <= y + ABOVE && h >= y - LOOK)
            .max_by(f32::total_cmp);
        all += 1;
        let gap = floor.map(|h| y - h);
        near += usize::from(gap.is_some_and(|g| g <= BELOW));
        let gap = gap.map_or("none".to_owned(), |g| format!("{g:.2}"));
        let hash = p.hash.map(|h| h.to_string()).unwrap_or_default();
        println!("{gap:>6} {} {hash} {}", p.name, xyz(p.pose.at));
    }
    println!("{near} of {all} stand within {BELOW} m of a floor");
    Ok(())
}

/// Prints every collision triangle straight over or under `at` within
/// [`LOOK`], highest first: its height, its piece and mesh, its material
/// and what that does to Link, whether it faces up gently enough to
/// stand on (`floor`) or not (`steep`), and its [`lean`]. With `near`,
/// every triangle within that many m of `at` instead, walls included, at
/// the height of its point nearest `at`, with that point's distance.
fn triangles_at(
    filter: &Filter,
    placed: &[placed::Placement],
    uses: &BTreeMap<&str, (usize, Vec<MeshUse>)>,
    meshes: &std::collections::HashMap<String, ounce_formats::ShapeMesh>,
    walls: &mesh::Walls,
    [x, y, z]: [f32; 3],
    near: Option<f32>,
) -> Result<()> {
    let mut found = vec![];
    for p in placed {
        for u in &uses[p.name.as_str()].1 {
            let Some(m) = meshes.get(&u.name) else {
                continue;
            };
            let touches = mesh::touches(filter, u.body, m);
            let posed = mesh::Wall::posed(&u.name, m, &p.pose);
            for (i, t) in posed.triangles.iter().enumerate() {
                let hit = match near {
                    Some(r) => {
                        let c = closest(t, [x, y, z]);
                        let d = length(sub(c, [x, y, z]));
                        (d <= r).then(|| (c[1], format!(" d {d:.2}")))
                    }
                    None => (mesh::height_in(t, x, z))
                        .filter(|h| (h - y).abs() <= LOOK)
                        .map(|h| (h, String::new())),
                };
                let Some((h, far)) = hit else {
                    continue;
                };
                let k = usize::from(m.triangle_materials.get(i).copied().unwrap_or(0));
                let touch = mesh::touch_of(&touches, k);
                let material = m
                    .materials
                    .get(k)
                    .map_or(String::new(), |m| material(filter, m));
                let up = match (mesh::floor_normal(t), mesh::facing_up(t)) {
                    (true, true) => "floor",
                    (true, false) => "ceiling",
                    (false, _) => "steep",
                };
                let does = match (touch.on_foot, touch.ridable) {
                    (false, _) => "none",
                    (true, false) => "unridable",
                    (true, true) => "foot",
                };
                let kind = if u.air { "air" } else { "solid" };
                let (rise, heading) = lean(t);
                found.push((
                    h,
                    format!(
                        "{} {} {kind} {up} {does} [{material}] lean {rise:+.0} to {heading:.0}{far}",
                        p.name, u.name
                    ),
                ));
            }
        }
    }
    let round = zootr_derive::nav::floors::Round::of(walls);
    let rays_from = if near.is_some() { &[][..] } else { &found[..] };
    for (h, _) in rays_from.iter().filter(|(h, _)| (h - y).abs() <= 0.5) {
        let rays = round.rays([x, *h, z]);
        let shown: Vec<String> = (rays.iter())
            .map(|r| {
                r.map_or("-".to_owned(), |(d, back)| {
                    format!("{d:.1}{}", if back { "b" } else { "f" })
                })
            })
            .collect();
        println!(
            "rays from {h:.2} (east first, b = a wall's back): {}",
            shown.join(" ")
        );
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (h, line) in found {
        println!("{h:>8.2} {line}");
    }
    Ok(())
}

/// How far triangle `t` faces up from level, in degrees (90 a level floor,
/// 0 a sheer wall, below 0 an overhang), and the compass heading it faces
/// (0 along +z, 90 along +x).
fn lean(t: &[[f32; 3]; 3]) -> (f32, f32) {
    let n = normalized(cross(sub(t[1], t[0]), sub(t[2], t[0])));
    let rise = n[1].clamp(-1.0, 1.0).asin().to_degrees();
    (rise, n[0].atan2(n[2]).to_degrees().rem_euclid(360.0))
}

/// The point on triangle `t` nearest `p` (Ericson, Real-Time Collision
/// Detection, 5.1.5).
fn closest(&[a, b, c]: &[[f32; 3]; 3], p: [f32; 3]) -> [f32; 3] {
    let (ab, ac) = (sub(b, a), sub(c, a));
    let ap = sub(p, a);
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add(a, scale(ab, d1 / (d1 - d3)));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add(a, scale(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return add(b, scale(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let w = 1.0 / (va + vb + vc);
    add(a, add(scale(ab, vb * w), scale(ac, vc * w)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall in the x = 0 plane, wound to face +x.
    const WALL: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]];

    #[test]
    fn a_sheer_wall_leans_zero_and_faces_its_side() {
        let (rise, heading) = lean(&WALL);
        assert!(rise.abs() < 0.01, "{rise}");
        assert!((heading - 90.0).abs() < 0.01, "{heading}");
    }

    #[test]
    fn a_floor_leans_ninety() {
        let floor = [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
        assert!((lean(&floor).0 - 90.0).abs() < 0.01);
    }

    #[test]
    fn the_nearest_point_is_inside_the_face_or_on_its_rim() {
        assert_eq!(closest(&WALL, [1.0, 0.5, 0.5]), [0.0, 0.5, 0.5]);
        assert_eq!(closest(&WALL, [0.5, -1.0, -1.0]), [0.0, 0.0, 0.0]);
        assert_eq!(closest(&WALL, [0.0, -1.0, 1.0]), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_map_that_matches_nothing_is_refused() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
        assert!(collision(&romfs, game, "FakeMap", false, None, None).is_err());
    }
}

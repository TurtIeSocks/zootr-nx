//! The Havok meshes a level piece collides with, read straight from the
//! dump since zootr doesn't extract them: its walls and floors
//! (`__Physical`) and its invisible walls (`__Airwall`). Only meshes the
//! game's collision filter lets touch Link on foot count ([`filter`]).
//!
//! [`filter`]: super::filter

use std::collections::{HashMap, HashSet};
use std::ops::{Deref, DerefMut};
use std::sync::OnceLock;

use anyhow::Result;
use ounce_formats::ShapeMesh;
use ounce_formats::vec3::{cross, dot, sub};
use ounce_romfs::Romfs;
pub use zootr_raw::mesh::{MeshUse, mesh_names, touches};

use super::filter::{Filter, Touch};
use super::near::Near;
use super::shape::{Solid, cached, parts_of, place};
use zootr_game::known::{MapName, field};
use zootr_game::placed::Placement;
use zootr_game::world::Presence;

/// Where the shape meshes live, by the name a `PhshMeshPath` gives.
const MESHES: &str = "Phive/Shape/Dcc/";

/// A mesh placed in the world, as triangles, with the bounds of them all.
#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    /// The mesh's name, like `<piece>__Physical`.
    pub name: String,
    pub triangles: Vec<[[f32; 3]; 3]>,
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// Link stands on it where it faces up: no unridable tag.
    pub ridable: bool,
    /// `None` when it's always there.
    pub presence: Option<Presence>,
    /// The placement it's of, by its hash: none for a map's own terrain.
    pub placed: Option<u64>,
}

impl Wall {
    /// `mesh` moved into the world by `pose`.
    pub fn posed(name: &str, mesh: &ShapeMesh, pose: &zootr_game::placed::Pose) -> Self {
        Self::posed_where(name, mesh, pose, |_| true)
    }

    /// The triangles of `mesh` that `keep` holds, by index, moved into the
    /// world by `pose`.
    pub fn posed_where(
        name: &str,
        mesh: &ShapeMesh,
        pose: &zootr_game::placed::Pose,
        keep: impl Fn(usize) -> bool,
    ) -> Self {
        let at: Vec<[f32; 3]> = mesh.vertices.iter().map(|&v| place(v, pose)).collect();
        let triangles = (mesh.triangles.iter().enumerate())
            .filter(|(i, _)| keep(*i))
            .map(|(_, t)| t.map(|i| at[i as usize]))
            .collect();
        Self::new(name, triangles)
    }

    /// The wall of `triangles`, already in the world.
    pub fn new(name: &str, triangles: Vec<[[f32; 3]; 3]>) -> Self {
        let first = triangles.first().map(|t| t[0]).unwrap_or_default();
        let (lo, hi) = triangles
            .iter()
            .flatten()
            .fold((first, first), |(lo, hi), v| {
                (
                    std::array::from_fn(|i| lo[i].min(v[i])),
                    std::array::from_fn(|i| hi[i].max(v[i])),
                )
            });
        Self {
            name: name.to_owned(),
            triangles,
            lo,
            hi,
            ridable: true,
            presence: None,
            placed: None,
        }
    }

    /// Whether the segment from `a` to `b` stays clear of its bounds, so
    /// passes through none of its triangles.
    fn apart(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).any(|i| a[i].max(b[i]) < self.lo[i] || a[i].min(b[i]) > self.hi[i])
    }

    /// The heights of its floor straight under or over `(x, z)`: the
    /// triangles there that face up, no steeper than Link walks.
    pub fn floors_at(&self, x: f32, z: f32) -> Vec<f32> {
        if x < self.lo[0] || x > self.hi[0] || z < self.lo[2] || z > self.hi[2] {
            return vec![];
        }
        (self.triangles.iter())
            .filter(|t| floor_normal(t) && facing_up(t))
            .filter_map(|t| height_in(t, x, z))
            .collect()
    }
}

/// The least a floor's normal points up: steeper ground is a wall.
const FLOOR_UP: f32 = 0.7;

/// The steepest ground Link walks, in degrees from level.
pub fn steepest() -> f32 {
    FLOOR_UP.acos().to_degrees()
}

/// Whether `t` lies no steeper than Link walks, facing up or down:
/// [`facing_up`] tells which.
pub fn floor_normal(t: &[[f32; 3]; 3]) -> bool {
    level(t) >= FLOOR_UP
}

/// How level `t` lies, facing up or down: 1 flat, 0 a sheer wall.
pub fn level([p, q, r]: &[[f32; 3]; 3]) -> f32 {
    let n = cross(sub(*q, *p), sub(*r, *p));
    let len = dot(n, n).sqrt();
    if len > 1e-9 { n[1].abs() / len } else { 0.0 }
}

/// Whether triangle `t` faces up by its winding: the side Link stands on.
pub fn facing_up([p, q, r]: &[[f32; 3]; 3]) -> bool {
    cross(sub(*q, *p), sub(*r, *p))[1] > 0.0
}

/// The height of triangle `t` at `(x, z)`, when it lies over that spot.
pub fn height_in([p, q, r]: &[[f32; 3]; 3], x: f32, z: f32) -> Option<f32> {
    let det = (q[2] - r[2]) * (p[0] - r[0]) + (r[0] - q[0]) * (p[2] - r[2]);
    if det.abs() < 1e-9 {
        return None;
    }
    let u = ((q[2] - r[2]) * (x - r[0]) + (r[0] - q[0]) * (z - r[2])) / det;
    let v = ((r[2] - p[2]) * (x - r[0]) + (p[0] - r[0]) * (z - r[2])) / det;
    let w = 1.0 - u - v;
    (u >= 0.0 && v >= 0.0 && w >= 0.0).then(|| u * p[1] + v * q[1] + w * r[1])
}

/// Where the line from `o` by `d` meets triangle `t`'s plane, Moller and
/// Trumbore's way: `(u, v, t)`, the hit's weights along the triangle's
/// second and third corners and how far along `d` (times its length).
/// `None` when the line runs along the plane.
pub(super) fn moller(o: [f32; 3], d: [f32; 3], [p, q, r]: &[[f32; 3]; 3]) -> Option<[f32; 3]> {
    let (e1, e2) = (sub(*q, *p), sub(*r, *p));
    let h = cross(d, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = sub(o, *p);
    let k = cross(s, e1);
    Some([dot(s, h) / det, dot(d, k) / det, dot(e2, k) / det])
}

/// Whether the segment from `a` to `b` passes through triangle `t`.
pub(crate) fn through(a: [f32; 3], b: [f32; 3], tri: &[[f32; 3]; 3]) -> bool {
    moller(a, sub(b, a), tri).is_some_and(|[u, v, t]| {
        (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)
    })
}

/// What material `k` does to Link by `touches`, one a material. An index
/// past them goes by the first.
pub fn touch_of(touches: &[Touch], k: usize) -> Touch {
    let touch = touches.get(k).or(touches.first());
    touch.copied().unwrap_or_default()
}

/// What a mesh does to Link as a whole: it touches him if any of its
/// materials does, and is ridable only if all are.
pub fn touch(filter: &Filter, body: [u64; 2], mesh: &ShapeMesh) -> Touch {
    (touches(filter, body, mesh).into_iter()).fold(
        Touch {
            on_foot: false,
            climbing: false,
            ridable: true,
        },
        |a, t| Touch {
            on_foot: a.on_foot || t.on_foot,
            climbing: a.climbing || t.climbing,
            ridable: a.ridable && t.ridable,
        },
    )
}

/// The mesh name a dump path under [`MESHES`] holds.
fn mesh_name(path: &str) -> Option<&str> {
    path.strip_prefix(MESHES)?.split('.').next()
}

/// Walls of one kind, their triangles found by where they lie.
#[derive(Clone, Debug, Default)]
pub struct WallSet {
    walls: Vec<Wall>,
    /// Built by the first line tested, and again after any change.
    found: OnceLock<Found>,
}

/// A wall set's triangles, wall after wall, in a tree, and the count of
/// them up to the end of each wall.
#[derive(Clone, Debug)]
struct Found {
    near: Near,
    ends: Vec<usize>,
}

impl WallSet {
    /// No walls: a graph's before it's given any.
    pub fn none() -> &'static Self {
        static NONE: WallSet = WallSet {
            walls: vec![],
            found: OnceLock::new(),
        };
        &NONE
    }

    fn found(&self) -> &Found {
        self.found.get_or_init(|| {
            let each = self.walls.iter().flat_map(|w| w.triangles.iter().copied());
            let ends = self.walls.iter().scan(0, |n, w| {
                *n += w.triangles.len();
                Some(*n)
            });
            Found {
                near: Near::of(each),
                ends: ends.collect(),
            }
        })
    }

    /// Its triangles in a tree, each by its place among them all, wall
    /// after wall.
    pub fn near(&self) -> &Near {
        &self.found().near
    }

    /// Whether `hit` holds for any triangle the line from `a` to `b` may
    /// pass through ([`Near::any`]), given with its wall.
    pub fn any_near(
        &self,
        a: [f32; 3],
        b: [f32; 3],
        mut hit: impl FnMut(&Wall, &[[f32; 3]; 3]) -> bool,
    ) -> bool {
        let found = self.found();
        let wall = |i: usize| &self.walls[found.ends.partition_point(|&end| end <= i)];
        found.near.any(a, b, |i, t| hit(wall(i), t))
    }

    /// Whether the segment from `a` to `b` leaves solid: passes through a
    /// triangle from behind, the side it faces away from.
    pub fn leaves(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let d = sub(b, a);
        self.any_near(a, b, |_, t| {
            through(a, b, t) && dot(cross(sub(t[1], t[0]), sub(t[2], t[0])), d) > 0.0
        })
    }

    /// Whether the segment from `a` to `b` rises through a floor: passes up
    /// through a triangle Link could stand on, from under it.
    pub fn rises_through_floor(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let floor = |t: &[[f32; 3]; 3]| floor_normal(t) && facing_up(t);
        b[1] > a[1] && self.any_near(a, b, |_, t| floor(t) && through(a, b, t))
    }

    /// Whether the segment from `a` to `b` passes through a triangle of
    /// any wall whose bounds it reaches.
    pub fn crosses(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let found = self.found();
        let apart = |i: usize| self.walls[found.ends.partition_point(|&end| end <= i)].apart(a, b);
        found.near.any(a, b, |i, t| through(a, b, t) && !apart(i))
    }
}

impl Deref for WallSet {
    type Target = Vec<Wall>;

    fn deref(&self) -> &Vec<Wall> {
        &self.walls
    }
}

impl DerefMut for WallSet {
    /// The walls to change, which drops the tree built of them.
    fn deref_mut(&mut self) -> &mut Vec<Wall> {
        self.found = OnceLock::new();
        &mut self.walls
    }
}

impl From<Vec<Wall>> for WallSet {
    fn from(walls: Vec<Wall>) -> Self {
        Self {
            walls,
            found: OnceLock::new(),
        }
    }
}

impl<'a> IntoIterator for &'a WallSet {
    type Item = &'a Wall;
    type IntoIter = std::slice::Iter<'a, Wall>;

    fn into_iter(self) -> Self::IntoIter {
        self.walls.iter()
    }
}

/// A level's collision meshes, each posed by its placement.
#[derive(Clone, Debug, Default)]
pub struct Walls {
    /// The invisible walls, which the navmesh runs through.
    pub air: WallSet,
    /// The walls and floors Link sees, which the navmesh keeps off.
    pub solid: WallSet,
    /// The footprints of placed pieces whose collision mesh the dump
    /// lacks: an elastic body's, which the game builds as it runs.
    pub unread: Vec<Solid>,
    /// The triangles of poison bog, by their material: the Shadow
    /// Temple's, which its waterfall's mesh carries.
    pub bog: Vec<Wall>,
}

impl Walls {
    /// Seen walls `solid`, no invisible ones, as a test builds them.
    #[cfg(test)]
    pub fn solid_only(solid: Vec<Wall>) -> Self {
        Self {
            solid: solid.into(),
            ..Self::default()
        }
    }
}

/// The collision meshes placed in a level, from one walk of the dump, its
/// terrain's holes filled.
pub fn walls(romfs: &Romfs, map: &MapName, placed: &[Placement]) -> Result<Walls> {
    walls_with(romfs, map, placed, false)
}

/// [`walls`], with the terrain's holes `cut` or not.
pub fn walls_with(romfs: &Romfs, map: &MapName, placed: &[Placement], cut: bool) -> Result<Walls> {
    let filter = Filter::get(romfs)?;
    let names = uses(romfs, filter, placed)?;
    let mut walls = Walls::default();
    let meshes = meshes(romfs, &names)?;
    for p in placed {
        if names[p.name.as_str()]
            .iter()
            .any(|u| !meshes.contains_key(&u.name))
        {
            walls.unread.extend(parts_of(romfs, p)?);
        }
        for u in &names[p.name.as_str()] {
            let Some(mesh) = meshes.get(&u.name) else {
                continue;
            };
            let bog = bog_materials(filter, mesh);
            if !bog.is_empty() {
                let of = |i: usize| mesh.triangle_materials.get(i).copied().unwrap_or(0);
                let wall = Wall::posed_where(&u.name, mesh, &p.pose, |i| bog.contains(&of(i)));
                walls
                    .bog
                    .extend(Some(wall).filter(|w| !w.triangles.is_empty()));
            }
            // Each triangle goes by its own material: one that never
            // touches Link on foot (a camera's, an animal's, a climbing
            // wall's) is no wall to a walk or a fall, and an unridable one
            // is a wall he can't stand on.
            let touches = touches(filter, u.body, mesh);
            let of = |i: usize| {
                let m = mesh.triangle_materials.get(i).copied().unwrap_or(0);
                touch_of(&touches, usize::from(m))
            };
            for ridable in [true, false] {
                let keep = |i: usize| of(i).on_foot && of(i).ridable == ridable;
                let wall = Wall {
                    ridable,
                    presence: p.presence.clone(),
                    placed: p.hash,
                    ..Wall::posed_where(&u.name, mesh, &p.pose, keep)
                };
                match (wall.triangles.is_empty(), u.air) {
                    (true, _) => {}
                    (false, true) => walls.air.push(wall),
                    (false, false) => walls.solid.push(wall),
                }
            }
        }
    }
    walls
        .solid
        .extend(super::terrain::walls(romfs, map, placed, cut)?);
    Ok(walls)
}

/// Which of `mesh`'s materials, by index, are poison bog.
fn bog_materials(filter: &Filter, mesh: &ShapeMesh) -> Vec<u16> {
    let bog = |m: &ounce_formats::Material| {
        (filter.materials.get(m.material as usize)).is_some_and(|n| n == field::POISON_BOG.get())
    };
    (mesh.materials.iter().enumerate())
        .filter(|(_, m)| bog(m))
        .map(|(i, _)| i as u16)
        .collect()
}

/// The meshes of each actor in `placed`, by the actor's name.
pub fn uses<'a>(
    romfs: &Romfs,
    filter: &Filter,
    placed: &'a [Placement],
) -> Result<HashMap<&'a str, Vec<MeshUse>>> {
    let mut uses = HashMap::new();
    for p in placed {
        cached(&mut uses, p.name.as_str(), || {
            mesh_names(romfs, filter, &p.name)
        })?;
    }
    Ok(uses)
}

/// The meshes `uses` names, by name, from one walk of the dump.
pub fn meshes(
    romfs: &Romfs,
    uses: &HashMap<&str, Vec<MeshUse>>,
) -> Result<HashMap<String, ShapeMesh>> {
    let wanted: HashSet<&str> = uses.values().flatten().map(|u| u.name.as_str()).collect();
    let mut meshes = HashMap::new();
    if wanted.is_empty() {
        return Ok(meshes);
    }
    let keep = |path: &str| mesh_name(path).is_some_and(|n| wanted.contains(n));
    romfs.each_where(keep, |path, data| {
        let mesh = ShapeMesh::parse(&romfs.dicts().decompress(&path, &data)?)?;
        meshes.insert(mesh_name(&path).unwrap_or_default().to_owned(), mesh);
        Ok(())
    })?;
    Ok(meshes)
}

/// The mesh named `name`, like `<piece>__Airwall`, in its
/// actor's space, or `None` when the dump has none.
pub fn mesh(romfs: &Romfs, name: &str) -> Result<Option<ShapeMesh>> {
    (romfs.find(&format!("{MESHES}{name}."))?)
        .map(|bytes| ShapeMesh::parse(&bytes))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::paths;
    use ounce_romfs::{ActorPack, pack_file};
    use zootr_game::placed::Map;

    /// The faces the graph reaches from `start`.
    fn reached(graph: &super::super::graph::Graph, start: usize) -> Vec<bool> {
        let mut seen = vec![false; graph.arcs.len()];
        let mut stack = vec![start];
        while let Some(f) = stack.pop() {
            if !std::mem::replace(&mut seen[f], true) {
                stack.extend(graph.arcs[f].iter().map(|a| a.to));
            }
        }
        seen
    }

    /// Whether a jump or a fall joins the faces `island` holds to the rest.
    fn joined(graph: &super::super::graph::Graph, island: &[bool]) -> bool {
        let jump = super::super::limits::limits().level_jump();
        (graph.gaps(jump).into_iter().chain(graph.plunges()))
            .any(|hop| island[hop.from] != island[hop.to])
    }

    #[test]
    fn a_material_past_the_table_touches_as_the_first_does() {
        let on_foot = Touch {
            on_foot: true,
            ..Default::default()
        };
        assert_eq!(touch_of(&[on_foot, Touch::default()], 1), Touch::default());
        assert_eq!(touch_of(&[on_foot, Touch::default()], 2), on_foot);
        assert_eq!(touch_of(&[], 0), Touch::default());
    }

    #[test]
    fn a_walls_floor_is_only_what_faces_up() {
        let floor = [[0.0, 0.0, 0.0], [0.0, 0.0, 4.0], [4.0, 0.0, 0.0]];
        let ceiling = [[0.0, 2.0, 0.0], [4.0, 2.0, 0.0], [0.0, 2.0, 4.0]];
        let wall = Wall::new("FakeRoom", vec![floor, ceiling]);
        assert_eq!(wall.floors_at(1.0, 1.0), [0.0]);
    }

    #[test]
    fn a_line_leaves_solid_only_through_a_faces_back() {
        // A wall's face at x 0, turned to -x: the open side.
        let face = [[0.0, 0.0, -4.0], [0.0, 0.0, 4.0], [0.0, 4.0, 0.0]];
        let set: WallSet = vec![Wall::new("FakeWall", vec![face])].into();
        let (open, inside) = ([-1.0, 1.0, 0.0], [1.0, 1.0, 0.0]);
        assert!(set.leaves(inside, open));
        assert!(!set.leaves(open, inside));
        assert!(!set.leaves(open, [-0.5, 1.0, 0.0]));
    }

    /// The Deku basement's strip beside the ivy, where derive once measured
    /// the vine gold skulltula from, stands behind the lobby shaft's solid
    /// wall. The navmesh covers it and no walk reaches it, but a level gap
    /// from the shallows did, through the wall.
    #[test]
    fn a_solid_wall_cuts_the_deku_basement_strip_off() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let deku = zootr_game::known::map::INSIDE_THE_DEKU_TREE;
        let mut level = crate::nav::Level::of(&romfs, deku).unwrap();
        assert!(!level.walls.air.is_empty() && !level.walls.solid.is_empty());
        let (shallows, strip) = ([3.05, 81.31, 1.04], [5.2, 81.76, 1.35]);
        let walled = level.graph();
        assert!(walled.leap_walled(shallows, strip));
        let island = reached(&walled, walled.locate(strip).unwrap().face);
        assert!(!island[walled.locate(shallows).unwrap().face]);
        assert!(
            !joined(&walled, &island),
            "a jump or fall still joins the strip"
        );
        drop(walled);
        level.walls.solid.clear();
        assert!(
            joined(&level.graph(), &island),
            "nothing joined the strip to cut"
        );
    }

    /// Jabu-Jabu's rooms wobble, and name their meshes another way than the
    /// rest of the game's pieces do.
    #[test]
    fn every_mesh_jabu_jabus_pieces_name_is_found() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let jabu = zootr_game::known::map::INSIDE_JABU_JABU_BELLY;
        let map = Map::open(&romfs, jabu).unwrap();
        let placed = map.placements();
        let uses = uses(&romfs, Filter::get(&romfs).unwrap(), &placed).unwrap();
        let found = meshes(&romfs, &uses).unwrap();
        let named = uses.values().flatten().map(|u| &u.name);
        let missing: Vec<_> = named.filter(|n| !found.contains_key(*n)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// Every mesh in the game reads, and lands within 10 km of its
    /// piece: none of them is far off from a section read the wrong way.
    #[test]
    fn every_mesh_reads_near_its_piece() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut read = 0;
        romfs
            .each(MESHES, |path, data| {
                let mesh = ShapeMesh::parse(&romfs.dicts().decompress(&path, &data)?)?;
                let far = mesh.vertices.iter().flatten().any(|c| c.abs() > 10_000.0);
                assert!(!far, "{path} has a vertex past 10 km");
                read += 1;
                Ok(())
            })
            .unwrap();
        assert!(read > 5000, "only {read} meshes read");
    }

    /// Every Deku Tree piece's mesh reads to the bounds its shape file
    /// stores, to the mesh's 1/512 m step.
    #[test]
    fn each_deku_mesh_reads_to_its_shapes_bounds() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut checked = 0;
        romfs
            .each(&format!("{MESHES}Land_Deku_"), |path, data| {
                let name = paths::stem(&path);
                let actor = name.split("__").next().unwrap_or_default();
                let mesh = ShapeMesh::parse(&romfs.dicts().decompress(&path, &data)?)?;
                // A mesh can be named for a piece with no pack of its own.
                if !romfs.root().join(pack_file(actor)).exists() {
                    return Ok(());
                }
                let pack = ActorPack::load(&romfs, actor)?;
                let param = format!("Phive/ShapeParam/{name}.phive__ShapeParam.gyml");
                let Some(shape) = pack.resolve(&param)? else {
                    return Ok(());
                };
                let (min, max) = super::super::shape::bounds(&shape).unwrap();
                let (lo, hi) = mesh.bounds().unwrap();
                // Each triangle's shape tag run names one of its materials.
                let materials = mesh.materials.len().max(1);
                assert_eq!(
                    mesh.triangle_materials.len(),
                    mesh.triangles.len(),
                    "{name}"
                );
                assert!(
                    (mesh.triangle_materials.iter()).all(|&m| usize::from(m) < materials),
                    "{name}: a triangle's tag is past its {materials} materials"
                );
                for i in 0..3 {
                    assert!((lo[i] - min[i]).abs() < 0.003, "{name} min {lo:?} {min:?}");
                    assert!((hi[i] - max[i]).abs() < 0.003, "{name} max {hi:?} {max:?}");
                }
                checked += 1;
                Ok(())
            })
            .unwrap();
        assert!(checked > 20, "only {checked} meshes checked");
    }

    /// The Deku shaft's big mesh mixes floor Link stands on with walls
    /// tagged unridable, so its triangles split by their own materials:
    /// some go to a ridable wall, some to an unridable one. A camera's
    /// airwall that never touches Link on foot is no wall at all.
    #[test]
    fn deku_walls_split_by_each_triangles_material() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let deku = zootr_game::known::map::INSIDE_THE_DEKU_TREE;
        let placed = Map::open(&romfs, deku).unwrap().placements();
        let walls = walls(&romfs, deku, &placed).unwrap();
        let named = |ridable: bool| {
            (walls.solid.iter())
                .filter(|w| w.ridable == ridable)
                .map(|w| w.name.as_str())
                .collect::<HashSet<_>>()
        };
        let (ridable, unridable) = (named(true), named(false));
        let both: Vec<_> = ridable.intersection(&unridable).collect();
        assert!(!both.is_empty(), "no mesh splits by material");
        let filter = Filter::get(&romfs).unwrap();
        let uses = uses(&romfs, filter, &placed).unwrap();
        let meshes = meshes(&romfs, &uses).unwrap();
        let untouched: Vec<&str> = (uses.values().flatten())
            .filter(|u| {
                meshes
                    .get(&u.name)
                    .is_some_and(|m| !touch(filter, u.body, m).on_foot)
            })
            .map(|u| u.name.as_str())
            .collect();
        assert!(!untouched.is_empty(), "every Deku mesh touches Link");
        for name in untouched {
            let kept = walls.air.iter().chain(&walls.solid).any(|w| w.name == name);
            assert!(!kept, "{name} touches nothing on foot but stays a wall");
        }
    }

    /// A line rising through a floor from under it passes through it; one
    /// coming down onto it, or rising past its edge, doesn't.
    #[test]
    fn a_line_rises_through_a_floor_only_from_under_it() {
        let (p, q, r, t) = (
            [0.0, 3.0, 0.0],
            [0.0, 3.0, 2.0],
            [2.0, 3.0, 2.0],
            [2.0, 3.0, 0.0],
        );
        let walls = Walls::solid_only(vec![Wall::new("FakeFloor", vec![[p, q, r], [p, r, t]])]);
        let rises = |a, b| walls.solid.rises_through_floor(a, b);
        assert!(rises([1.0, 2.5, 1.0], [1.0, 3.5, 1.0]));
        assert!(!rises([1.0, 3.5, 1.0], [1.0, 2.5, 1.0]), "down onto it");
        assert!(!rises([3.0, 2.5, 1.0], [3.0, 3.5, 1.0]), "past its edge");
    }
}

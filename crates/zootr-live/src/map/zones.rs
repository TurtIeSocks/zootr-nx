//! A map's floor cut into zones (derive from rooms, step 3): each a
//! stretch of floor of one surface in one room, joined by a shared edge,
//! a seam between the navmesh's tiles or a walk derive links. Surfaces come from the
//! pause map's paint ([`zootr::map::paint`]), the game's materials only
//! where it has no say, and say nothing yet of what each does to Link:
//! that's step 5. Floor the map's art leaves bare, and no room plan draws,
//! is no zone: the map doesn't show it. The clean slate's floor
//! ([`Floor::as_age`]) keeps it as zones marked bare, for its links to
//! keep where Link reaches them, and gives each gate's footprint a zone of
//! its own.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::Path;

use anyhow::Result;
use ounce_formats::{NavMesh, Romfs};
use serde::Serialize;
use zootr::known::field;
use zootr::map::paint::{Paint, Paintings};
use zootr::map::rooms::Lookup;
use zootr::shape::materials;

use super::outlines::{central, rings};
use super::room_links::{WIDEN, face_rooms};
use super::sketch::{self, room_floors};
use crate::checks::dist;
use crate::nav::Level;
use crate::nav::floors::{self, Grid, Tri};
use crate::nav::graph::{Cross, Graph, Via};
use crate::nav::lava::on_lava;
use crate::nav::mesh::{Wall, facing_up, floor_normal, height_in};
use crate::nav::near::Near;
use crate::nav::shape::Solid;
use crate::nav::water::{self, Water, model_shape, planes};
use crate::nav::{kinds, lens, refine};

/// Under this, in m², a zone is small: most likely a navmesh sliver, kept
/// and listed rather than folded into a neighbour.
pub const SMALL: f32 = 1.0;

/// How far over or under a bog triangle floor may lie and still be on
/// it, in m.
const ON_BOG: f32 = 0.5;
/// How near a floor Link sees a face stands to stand on it, in m.
const ON_ROCK: f32 = 0.15;
/// The size of the cells faces are looked up by, in m.
const CELL: f32 = 2.0;
/// How far round a spot of water its floor is looked for, in m: past the
/// navmesh's keep off the walls, so the strip it leaves along a moat's
/// wall stays with the moat's bed rather than a sheet over it.
const ROUND: f32 = 0.5;
/// How far over a water's surface floor still stands in it, in m.
const ABOVE: f32 = 0.5;

/// What a stretch of floor is, as the map paints it or by the material of
/// what covers or carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    Ground,
    Water,
    PoisonWater,
    PoisonBog,
    Lava,
}

impl Surface {
    pub fn name(self) -> &'static str {
        match self {
            Surface::Ground => "ground",
            Surface::Water => "water",
            Surface::PoisonWater => "poison water",
            Surface::PoisonBog => "poison bog",
            Surface::Lava => "lava",
        }
    }
}

/// A connected stretch of floor of one surface within one room.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Zone {
    /// Its room by the game's masks. None on a map with no masks (an
    /// area, one room), or on floor no mask paints and no walk reaches.
    pub room: Option<u32>,
    /// Its room's name in logic's rooms, when logic has it.
    pub name: Option<String>,
    pub surface: Surface,
    /// Its flat area, in m².
    pub area: f32,
    /// Its lowest and highest floor, in m.
    pub heights: [f32; 2],
    /// The map floor it draws on, by its label: none off a dungeon.
    pub floor: Option<String>,
    /// Its outline: rings of `[x, z]` points.
    pub rings: Vec<Vec<[f32; 2]>>,
    /// Its most central face's middle.
    pub label: [f32; 3],
    /// Under [`SMALL`].
    pub small: bool,
    /// The map's art leaves it bare: a room behind a cracked wall, or the
    /// mountain round a trail. Only the clean slate's floor keeps one.
    pub bare: bool,
    /// The gate whose footprint it is, by placement hash: only in the
    /// clean slate's floor.
    pub doorway: Option<u64>,
    /// Floor beside a lens hole ([`lens::beside_hole`]): only in the
    /// clean slate's floor.
    pub pit: bool,
}

/// What a face's zone is joined by: faces of one kind walked between
/// make one zone.
#[derive(Clone, Copy, PartialEq)]
struct Group {
    room: Option<u32>,
    surface: Surface,
    bare: bool,
    /// The gate whose footprint it lies in, by placement hash.
    doorway: Option<u64>,
    pit: bool,
}

/// How far under a gate's footprint floor still lies in it, in m.
const UNDER_GATE: f32 = 0.5;

/// `map`'s floor zones: its navmesh, the collision floors derive adds
/// ([`Level::with_floors`]) and the water Link swims where the navmesh
/// lays no sheet ([`swum`]), its lens floors cut out. A zone with none of
/// the navmesh in it is kept only from [`SMALL`] up: collision floors as
/// zones of their own were slivers by the thousand (the maintainer,
/// 2026-12-17).
pub fn zones(romfs: &Romfs, game: &Path, map: &str) -> Result<Vec<Zone>> {
    Ok(Floor::of(romfs, game, map)?.zones)
}

/// A map's floor zones with the navmesh they're cut from.
pub struct Floor {
    /// The level, its faces cut where a surface or a lens hole ends.
    pub level: Level,
    /// Each of its faces' zone, none off every zone.
    pub zone: Vec<Option<usize>>,
    pub zones: Vec<Zone>,
    /// The map's rooms: none in an area.
    pub rooms: Option<Lookup>,
}

impl Floor {
    /// [`zones`], with the faces each is drawn from.
    pub fn of(romfs: &Romfs, game: &Path, map: &str) -> Result<Self> {
        Self::build(romfs, game, map, None, None)
    }

    /// The clean slate's floor (the maintainer, 2026-12-18): [`Floor::of`]
    /// with Link a child or not where `child` says (else as [`Level::of`]
    /// reads the map's name), floor the map's art leaves bare kept as
    /// zones marked so, and the footprint of each solid `gate` says (by
    /// actor name) opens a way cut out as a zone of its own: a doorway,
    /// which the cracked wall over it fills.
    pub fn as_age(
        romfs: &Romfs,
        game: &Path,
        map: &str,
        child: Option<bool>,
        gate: impl Fn(&str) -> bool,
    ) -> Result<Self> {
        Self::build(romfs, game, map, child, Some(&gate))
    }

    fn build(
        romfs: &Romfs,
        game: &Path,
        map: &str,
        child: Option<bool>,
        gate: Option<&dyn Fn(&str) -> bool>,
    ) -> Result<Self> {
        let rooms = Lookup::of(romfs, game, map)?;
        let mut level = Level::of(romfs, game, map)?;
        if let Some(child) = child {
            level.child = child;
        }
        // The clean slate (the maintainer, 2026-12-18): his age's row, the
        // age read from the map's name when none is given.
        if child.is_some() || gate.is_some() {
            let limits = crate::nav::limits::limits();
            level.step_up = Some(limits.reach(level.child).step_up.value * limits.margin);
        }
        // A gate's body is no wall: a way past it takes its word, as a walk
        // through its doorway does (the clean slate).
        if let Some(gate) = gate {
            let kept: Vec<_> = (level.placed.iter())
                .filter(|p| !gate(&p.name))
                .cloned()
                .collect();
            level.walls = crate::nav::mesh::walls(romfs, game, map, &kept)?;
        }
        let level = level.with_floors(romfs, &[])?;
        let surfaces = Surfaces::of(romfs, game, &level, rooms.as_ref())?;
        let swum = swum(&level, &surfaces, rooms.as_ref());
        let clean = gate.is_some();
        let doorways: Vec<Solid> = (level.solids.iter())
            .filter(|s| gate.is_some_and(|gate| gate(&s.name)))
            .cloned()
            .collect();
        let doorway = |p: [f32; 3]| {
            (doorways.iter())
                .find(|s| (s.low - UNDER_GATE..=s.high).contains(&p[1]) && s.holds([p[0], p[2]]))
                .map(|s| s.hash.unwrap_or_default())
        };
        let holes = level.holes.clone();
        let pit = |p: [f32; 3]| clean && lens::beside_hole(&holes, p);
        let kind = |p: [f32; 3]| {
            let (surface, shown) = surfaces.read(p)?;
            (shown || clean).then_some((surface, shown, doorway(p), pit(p)))
        };
        // A face across a surface's edge is cut, as a lens hole's is, so
        // the zones end where the surface does rather than a whole face on,
        // and so is one across the art's edge or a doorway's.
        let level = (level.with_faces(swum)).refined(|c| across_by(c, kind), lens::FINE);
        let navmesh = level.floors.unwrap_or(level.mesh.faces.len());
        let graph = level.graph();
        let room = match &rooms {
            Some(r) => face_rooms(&graph, |p| r.near(p, WIDEN)),
            None => vec![None; graph.centers.len()],
        };
        let mut groups: Vec<Option<Group>> = (graph.centers.iter().zip(&room).enumerate())
            .map(|(f, (&c, &room))| {
                let (surface, shown, doorway, pit) = kind(c)?;
                // Water he floats on, though the art's edge paints the
                // wall's foot it runs to (the Well's moat).
                let surface = match surface {
                    Surface::Water | Surface::PoisonWater => surface,
                    _ if level.on_sheet(f) => Surface::Water,
                    _ => surface,
                };
                Some(Group {
                    room,
                    surface,
                    bare: !shown,
                    doorway,
                    pit,
                })
            })
            .collect();
        let names = match &rooms {
            Some(_) => zootr::map::rooms::names()?,
            None => HashMap::new(),
        };
        let name = |room: Option<u32>| {
            let dungeon = rooms.as_ref()?.area.pictures[0].clone();
            names.get(&(dungeon, room?)).cloned()
        };
        let floor = |room: Option<u32>, y: f32| {
            let heights = &rooms.as_ref()?.heights;
            Some(match room {
                Some(r) => heights.shown(r as i32, y),
                None => heights.at(y),
            })
        };
        let next = match clean {
            true => walked_both_ways(&graph),
            false => with_edges(&level.mesh, walks(&graph, false)),
        };
        let parts = joined(&groups, &next);
        let between = between_zones(&groups, &next, &which(groups.len(), &parts));
        let open = |g: &Group| g.doorway.is_some_and(|d| !between.contains(&d));
        let parts = match groups.iter().flatten().any(open) {
            true => {
                for g in groups.iter_mut().flatten().filter(|g| open(g)) {
                    g.doorway = None;
                }
                joined(&groups, &next)
            }
            false => parts,
        };
        let part = which(groups.len(), &parts);
        let mut out: Vec<(Zone, Vec<usize>)> = (parts.into_iter())
            .map(|faces| {
                (
                    faces.iter().map(|&f| flat_area(&level.mesh, f)).sum(),
                    faces,
                )
            })
            .filter(|(area, faces)| faces[0] < navmesh || *area >= SMALL)
            .map(|(area, faces)| {
                let Group {
                    room,
                    surface,
                    bare,
                    doorway,
                    pit,
                } = groups[faces[0]].expect("a zone's faces are floor");
                let label = central(&graph.centers, &faces);
                let zone = Zone {
                    room,
                    name: name(room),
                    surface,
                    area,
                    heights: heights(&level.mesh, &faces),
                    floor: floor(room, label[1]),
                    rings: rings(&level.mesh, &part, &faces),
                    label,
                    small: area < SMALL,
                    bare,
                    doorway,
                    pit,
                };
                (zone, faces)
            })
            .collect();
        out.sort_by(|(a, _), (b, _)| {
            (a.room, a.surface)
                .cmp(&(b.room, b.surface))
                .then(b.area.total_cmp(&a.area))
        });
        let zone = which(level.mesh.faces.len(), out.iter().map(|(_, faces)| faces));
        let zones = out.into_iter().map(|(z, _)| z).collect();
        Ok(Floor {
            level,
            zone,
            zones,
            rooms,
        })
    }

    /// Keeps the zones `keep` says (by number and zone), numbered anew in
    /// their order, and gives each old zone's new number: none for one
    /// dropped, whose faces are then off every zone.
    pub fn keep(&mut self, keep: impl Fn(usize, &Zone) -> bool) -> Vec<Option<usize>> {
        let kept: Vec<bool> = (self.zones.iter().enumerate())
            .map(|(i, z)| keep(i, z))
            .collect();
        let mut next = 0;
        let new: Vec<Option<usize>> = (kept.iter())
            .map(|&k| {
                next += usize::from(k);
                k.then(|| next - 1)
            })
            .collect();
        let mut i = 0;
        self.zones.retain(|_| {
            i += 1;
            kept[i - 1]
        });
        for z in &mut self.zone {
            *z = z.and_then(|z| new[z]);
        }
        new
    }
}

/// What the zone builder reads at one point: whether the map's art
/// paints it, whether a room plan draws it, whether a lens hole takes it,
/// and its surface (none in a lens hole). [`Floor::of`] leaves out the
/// floor the art leaves bare, outside room plans; the clean slate's
/// floor keeps it.
#[derive(Debug)]
pub struct Asked {
    pub art: Option<bool>,
    pub planned: bool,
    pub hole: bool,
    pub surface: Option<Surface>,
}

/// What the zone builder reads at `p` on `map` ([`Asked`]).
pub fn ask(romfs: &Romfs, game: &Path, map: &str, p: [f32; 3]) -> Result<Asked> {
    let rooms = Lookup::of(romfs, game, map)?;
    let level = Level::of(romfs, game, map)?.with_floors(romfs, &[])?;
    let surfaces = Surfaces::of(romfs, game, &level, rooms.as_ref())?;
    Ok(Asked {
        art: surfaces.paints.as_ref().map(|paints| paints.painted(p)),
        planned: surfaces.planned.holds(p),
        hole: on_lava(&surfaces.holes, p),
        surface: surfaces.read(p).map(|(surface, _)| surface),
    })
}

/// What says each face's surface: the level's lava, lens holes, waters
/// and bog, and which of its waters the game marks as poison. Lava and
/// bog planes carry their models' triangles, so each reaches only as far
/// as its model does, not its whole box: the crater's lava boxes span its
/// walkways.
struct Surfaces {
    holes: Vec<Water>,
    lava: Vec<Water>,
    /// The placed pieces whose shape is bog (a height field's).
    bog: Vec<Water>,
    /// The collision triangles of bog.
    bog_walls: Vec<Wall>,
    /// The floors Link sees, in a tree: a face standing on one is on
    /// rock, even over a lava plane. Scanning every wall was most of a
    /// map's build once the room plans were gridded.
    rock: Near,
    waters: Vec<Water>,
    /// Of `waters`, which are poison.
    poison: Vec<bool>,
    /// The pause map's paint, which says the surface where it has a say.
    paints: Option<Paintings>,
    /// The room plans' floors on this map: drawn from the navmesh, off its
    /// art, so the art's bare canvas doesn't drop them.
    planned: Planned,
}

/// The faces of a map's room plans, by where they lie: a point asks the
/// faces over its cell alone. Asking each face was most of a map's build
/// (Hyrule Field's).
struct Planned {
    faces: Vec<Vec<[f32; 3]>>,
    grid: Grid,
}

impl Planned {
    fn of(faces: Vec<Vec<[f32; 3]>>) -> Self {
        let grid = Grid::of(CELL, faces.iter().map(|f| f.iter()));
        Self { faces, grid }
    }

    /// Whether a room plan's floor holds `p` ([`sketch::on_face`]).
    fn holds(&self, p: [f32; 3]) -> bool {
        (self.grid.at(p[0], p[2]).iter()).any(|&f| sketch::on_face(&self.faces[f], p))
    }
}

impl Surfaces {
    fn of(romfs: &Romfs, game: &Path, level: &Level, rooms: Option<&Lookup>) -> Result<Self> {
        let names: BTreeSet<&str> = level.placed.iter().map(|p| p.name.as_str()).collect();
        let mut held: HashMap<&str, BTreeSet<String>> = HashMap::new();
        for name in names {
            held.insert(name, materials(romfs, name)?);
        }
        let has = |name: &str, material: &str| held.get(name).is_some_and(|m| m.contains(material));
        let shaped = |a: &str| model_shape(romfs, game, a);
        let bog = |name: &str| has(name, field::MATERIAL_POISON_BOG.get());
        Ok(Self {
            holes: level.holes.clone(),
            lava: planes(&level.placed, kinds::lava, shaped, |_| false)?,
            bog: planes(&level.placed, bog, shaped, |_| false)?,
            bog_walls: level.walls.bog.clone(),
            rock: Near::of(
                (level.walls.solid.iter())
                    .flat_map(|w| w.triangles.iter().copied())
                    .filter(|t| floor_normal(t) && facing_up(t)),
            ),
            poison: (level.waters.iter())
                .map(|w| has(&w.name, field::MATERIAL_WATER_POISON.get()))
                .collect(),
            waters: level.waters.clone(),
            paints: match rooms {
                Some(r) => Paintings::dungeon(romfs, game, r)?,
                None => Paintings::area(romfs, game, &level.map)?,
            },
            planned: Planned::of(
                (room_floors(romfs, game)?.into_iter())
                    .filter(|f| f.map == level.map)
                    .flat_map(|f| f.faces)
                    .collect(),
            ),
        })
    }

    /// The surface of floor at `p`, or none where a lens hole leaves no
    /// floor or the map's art leaves it bare (no room plan drawing it
    /// either): bog by its material (the map paints none), else as the map
    /// paints it, else by the materials ([`Surfaces::material`]).
    fn at(&self, p: [f32; 3]) -> Option<Surface> {
        self.read(p).filter(|&(_, shown)| shown).map(|(s, _)| s)
    }

    /// [`Surfaces::at`] for floor the art leaves bare too, with whether
    /// the map shows it: none only where a lens hole leaves no floor.
    fn read(&self, p: [f32; 3]) -> Option<(Surface, bool)> {
        if on_lava(&self.holes, p) {
            return None;
        }
        let shown = self.shown(p);
        if on_lava(&self.bog, p) || on_triangles(&self.bog_walls, p) {
            return Some((Surface::PoisonBog, shown));
        }
        let painted = self.paints.as_ref().and_then(|paints| paints.at(p));
        let surface = match painted {
            Some(Paint::Ground) => Surface::Ground,
            Some(Paint::Water) => Surface::Water,
            Some(Paint::Poison) => Surface::PoisonWater,
            // The paint's shore runs a texel or two past the rock's edge.
            Some(Paint::Lava) if self.on_rock(p) => Surface::Ground,
            Some(Paint::Lava) => Surface::Lava,
            None => self.material(p),
        };
        Some((surface, shown))
    }

    /// Whether the map shows the floor at `p`: its art paints it, a room
    /// plan draws it, or the map has no art at all.
    fn shown(&self, p: [f32; 3]) -> bool {
        let Some(paints) = &self.paints else {
            return true;
        };
        paints.painted(p) || self.planned.holds(p)
    }

    /// The surface of floor at `p` by what covers or carries it, where
    /// the map has no say: off its art, or on a paint no surface uses.
    fn material(&self, p: [f32; 3]) -> Surface {
        if on_lava(&self.lava, p) && !self.on_rock(p) {
            return Surface::Lava;
        }
        match self.waters.iter().position(|w| w.floors(p)) {
            Some(i) if self.poison[i] => Surface::PoisonWater,
            Some(_) => Surface::Water,
            None => Surface::Ground,
        }
    }

    /// Whether `p` stands on a floor Link sees, within [`ON_ROCK`]. A
    /// face over a lava pool has none there: the navmesh lays it on the
    /// lava's visible top, its floor 0.7 m under (every pool face of the
    /// Fire Temple and Gerudo Training Ground). The crater's one lava plane
    /// spans the whole crater, so its walkways stand over it on rock.
    fn on_rock(&self, [x, y, z]: [f32; 3]) -> bool {
        let (under, over) = ([x, y - ON_ROCK, z], [x, y + ON_ROCK, z]);
        (self.rock).any(under, over, |_, t| {
            height_in(t, x, z).is_some_and(|h| (h - y).abs() < ON_ROCK)
        })
    }
}

/// Whether a face with `corners` lies across an edge of what `key` says:
/// the points [`over`] it don't all get one answer. Corners alone miss a
/// face from a moat into a channel, whose corners are all in water and
/// whose middle covers the bank's corner between.
fn across_by<K: PartialEq>(corners: &[[f32; 3]], key: impl Fn([f32; 3]) -> K) -> bool {
    let mut points = over(corners, lens::FINE);
    let first = points.next().map(&key);
    points.any(|p| Some(key(p)) != first)
}

/// The water Link swims where nothing of `level` floors it (the Well's
/// west pool, a channel's far side): the top of each water he floats in,
/// cut to where the map paints water. A face floors a water when it lies
/// in it within [`ROUND`], at most [`ABOVE`] over its surface, on the map
/// floor its surface draws on: the Well's west pool runs down to its
/// lower floor, whose face under it the upper floor's map doesn't draw.
fn swum(level: &Level, surfaces: &Surfaces, rooms: Option<&Lookup>) -> Vec<Tri> {
    let float = water::float(level.child);
    let grid = Grid::faces(&level.mesh, CELL);
    let drawn = |y: f32| rooms.map(|r| r.heights.at(y));
    let floored = |w: &Water, [x, _, z]: [f32; 3]| {
        let surface = w.surface_at(x, z).unwrap_or(w.surface);
        let top = drawn(surface);
        let within = |h: f32| (surface - w.depth - ROUND..=surface + ABOVE).contains(&h);
        let round = [
            [0.0, 0.0],
            [ROUND, 0.0],
            [-ROUND, 0.0],
            [0.0, ROUND],
            [0.0, -ROUND],
        ];
        round.iter().map(|[dx, dz]| (x + dx, z + dz)).any(|(x, z)| {
            (grid.at(x, z).iter())
                .filter_map(|&f| level.mesh.height_on(f, x, z))
                .any(|h| within(h) && drawn(h) == top)
        })
    };
    let wet = |p| matches!(surfaces.at(p), Some(Surface::Water | Surface::PoisonWater));
    let mut out = vec![];
    for (i, w) in level
        .waters
        .iter()
        .enumerate()
        .filter(|(_, w)| w.depth >= float)
    {
        // Two waters at one height over one spot are one water: the
        // first's top is the one kept.
        let before = &level.waters[..i];
        let shared = |[x, _, z]: [f32; 3]| {
            let at = |v: &Water| v.surface_at(x, z);
            (before.iter()).any(|v| at(v).zip(at(w)).is_some_and(|(a, b)| (a - b).abs() < ROUND))
        };
        let open = |p| wet(p) && !floored(w, p) && !shared(p);
        let top = floors::joined(&NavMesh::default(), &[sheet(w)]);
        let (cut, _) = refine::refined(&top, |c| across_by(c, open), lens::FINE);
        for f in 0..cut.faces.len() {
            let corners: Vec<[f32; 3]> = cut.ring(f).iter().map(|e| cut.vertices[e.a]).collect();
            let Ok(t) = Tri::try_from(corners) else {
                continue;
            };
            if !floors::whole(&t) {
                continue;
            }
            let middle = std::array::from_fn(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
            if open(middle) {
                out.push(t);
            }
        }
    }
    out
}

/// Water `w`'s top, in triangles facing up: its model's, or its box's at
/// its surface where it has none.
fn sheet(w: &Water) -> Vec<Tri> {
    let [a, b, c, d] = w.corners.map(|[x, z]| [x, w.surface, z]);
    let tops = match w.cover.is_empty() {
        true => vec![[a, b, c], [a, c, d]],
        false => w.cover.clone(),
    };
    (tops.into_iter())
        .filter(floors::whole)
        .map(|[p, q, r]| match facing_up(&[p, q, r]) {
            true => [p, q, r],
            false => [p, r, q],
        })
        .collect()
}

/// The faces each face of `graph` walks to: across a navmesh edge, or by
/// a link, like a collision floor's edge to the floor past it
/// ([`Graph::with_floors`]). Only the walks `edge` says, of each kind.
fn walks(graph: &Graph, edge: bool) -> Vec<Vec<usize>> {
    (graph.arcs.iter())
        .map(|arcs| {
            (arcs.iter())
                .filter(|a| match a.cross {
                    Cross::Edge(_) => edge,
                    Cross::Link { via, .. } => via == Via::Walk,
                })
                .map(|a| a.to)
                .collect()
        })
        .collect()
}

/// `next`, the faces each face of `mesh` joins, with the faces it shares
/// an edge with: through an invisible wall the navmesh runs through.
fn with_edges(mesh: &NavMesh, mut next: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    next.resize(mesh.faces.len(), vec![]);
    for (f, next) in next.iter_mut().enumerate() {
        next.extend(mesh.ring(f).iter().filter_map(|e| e.across));
    }
    next
}

/// The faces each face of `graph` walks to and back from: where no wall,
/// invisible or solid, stops Link either way.
fn walked_both_ways(graph: &Graph) -> Vec<Vec<usize>> {
    let walks = walks(graph, true);
    let back: BTreeSet<(usize, usize)> = (walks.iter().enumerate())
        .flat_map(|(f, to)| to.iter().map(move |&t| (t, f)))
        .collect();
    (walks.iter().enumerate())
        .map(|(f, to)| {
            to.iter()
                .copied()
                .filter(|&t| back.contains(&(f, t)))
                .collect()
        })
        .collect()
}

/// Points over a face with `corners`, no point of it further than `step`
/// from one: its corners, then a lattice over each triangle of its fan.
fn over(corners: &[[f32; 3]], step: f32) -> impl Iterator<Item = [f32; 3]> + '_ {
    let fan =
        (1..corners.len().saturating_sub(1)).map(|i| [corners[0], corners[i], corners[i + 1]]);
    corners
        .iter()
        .copied()
        .chain(fan.flat_map(move |[a, b, c]| {
            let long = [dist(a, b), dist(b, c), dist(c, a)]
                .into_iter()
                .fold(0.0, f32::max);
            let n = (long / step).ceil().max(1.0) as usize;
            let at = move |i: usize, j: usize| {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v)
            };
            (0..=n).flat_map(move |i| (0..=n - i).map(move |j| at(i, j)))
        }))
}

/// Whether `p` lies on one of `walls`' triangles: over it, within
/// [`ON_BOG`] of its height there.
fn on_triangles(walls: &[Wall], p: [f32; 3]) -> bool {
    let near = |w: &&Wall| {
        (w.lo[0] <= p[0] && p[0] <= w.hi[0])
            && (w.lo[2] <= p[2] && p[2] <= w.hi[2])
            && (w.lo[1] - ON_BOG <= p[1] && p[1] <= w.hi[1] + ON_BOG)
    };
    (walls.iter().filter(near))
        .flat_map(|w| &w.triangles)
        .any(|t| height_on(t, p).is_some_and(|h| (p[1] - h).abs() <= ON_BOG))
}

/// The height of triangle `t` over `p`'s x and z, or none off it.
fn height_on(t: &[[f32; 3]; 3], p: [f32; 3]) -> Option<f32> {
    let [a, b, c] = *t;
    let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if d.abs() < 1e-6 {
        return None;
    }
    let u = ((b[2] - c[2]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[2] - c[2])) / d;
    let v = ((c[2] - a[2]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[2] - c[2])) / d;
    let w = 1.0 - u - v;
    (u >= 0.0 && v >= 0.0 && w >= 0.0).then(|| u * a[1] + v * b[1] + w * c[1])
}

/// The doorways (by gate) with two zones or more round them, of faces
/// `ways` joins to faces in other groups (`zone` says each face's zone):
/// a gate in the open, a rock the floor runs round, is no doorway.
fn between_zones(
    groups: &[Option<Group>],
    ways: &[Vec<usize>],
    zone: &[Option<usize>],
) -> BTreeSet<u64> {
    let mut round: HashMap<u64, BTreeSet<usize>> = HashMap::new();
    for (f, group) in groups.iter().enumerate() {
        let Some(Group {
            doorway: Some(d), ..
        }) = *group
        else {
            continue;
        };
        let outside = |&n: &usize| groups[n].is_some_and(|g| g.doorway != Some(d));
        for n in ways[f].iter().filter(|n| outside(n)) {
            round.entry(d).or_default().extend(zone[*n]);
        }
    }
    (round.into_iter())
        .filter(|(_, zones)| zones.len() > 1)
        .map(|(d, _)| d)
        .collect()
}

/// The faces of each zone: faces of one group that `ways` joins, which
/// lists the faces each face joins (none past its end).
fn joined<G: PartialEq>(groups: &[Option<G>], ways: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; groups.len()];
    let mut out = vec![];
    for start in 0..groups.len() {
        if seen[start] || groups[start].is_none() {
            continue;
        }
        seen[start] = true;
        let mut faces = vec![];
        let mut next = VecDeque::from([start]);
        while let Some(f) = next.pop_front() {
            faces.push(f);
            for &g in ways.get(f).into_iter().flatten() {
                if !seen[g] && groups[g] == groups[f] {
                    seen[g] = true;
                    next.push_back(g);
                }
            }
        }
        faces.sort_unstable();
        out.push(faces);
    }
    out
}

/// Each of `n` faces' part among `parts`, none in no part.
pub(super) fn which<P: AsRef<[usize]>>(
    n: usize,
    parts: impl IntoIterator<Item = P>,
) -> Vec<Option<usize>> {
    let mut out = vec![None; n];
    for (i, faces) in parts.into_iter().enumerate() {
        for &f in faces.as_ref() {
            out[f] = Some(i);
        }
    }
    out
}

/// Face `f`'s area seen from above, in m².
fn flat_area(mesh: &NavMesh, f: usize) -> f32 {
    let ring = mesh.ring(f);
    let twice: f32 = (ring.iter())
        .map(|e| {
            let (a, b) = (mesh.vertices[e.a], mesh.vertices[e.b]);
            a[0] * b[2] - b[0] * a[2]
        })
        .sum();
    twice.abs() / 2.0
}

/// The lowest and highest corner of `faces`.
fn heights(mesh: &NavMesh, faces: &[usize]) -> [f32; 2] {
    let ys = (faces.iter())
        .flat_map(|&f| mesh.ring(f))
        .map(|e| mesh.vertices[e.a][1]);
    ys.fold([f32::MAX, f32::MIN], |[lo, hi], y| [lo.min(y), hi.max(y)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::{Edge, Face};

    /// A row of unit squares along x, square `i` spanning x `i..i+1`,
    /// each joined to its neighbours unless `cut` names the seam's left
    /// square.
    fn row(n: usize, cut: &[usize]) -> NavMesh {
        let mut mesh = NavMesh::default();
        for i in 0..=n {
            mesh.vertices.push([i as f32, 0.0, 0.0]);
            mesh.vertices.push([i as f32, 0.0, 1.0]);
        }
        for i in 0..n {
            let (a, b, c, d) = (2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1);
            let left = (i > 0 && !cut.contains(&(i - 1))).then(|| i - 1);
            let right = (i + 1 < n && !cut.contains(&i)).then_some(i + 1);
            mesh.faces.push(Face {
                start_edge: mesh.edges.len(),
                edges: 4,
            });
            for (a, b, across) in [(a, b, None), (b, c, right), (c, d, None), (d, a, left)] {
                mesh.edges.push(Edge { a, b, across });
            }
        }
        mesh
    }

    #[test]
    fn faces_of_one_group_the_mesh_joins_are_one_zone() {
        let mesh = row(3, &[]);
        let groups = vec![Some(Surface::Ground); 3];
        assert_eq!(
            joined(&groups, &with_edges(&mesh, vec![])),
            vec![vec![0, 1, 2]]
        );
    }

    #[test]
    fn a_face_is_tested_all_over_not_at_its_corners_alone() {
        // Corners in a moat and a channel, a bank's corner inside.
        let face = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 1.0, 4.0]];
        let points: Vec<[f32; 3]> = over(&face, 0.5).collect();
        assert!(face.iter().all(|c| points.contains(c)), "corners first");
        for (x, z) in [(1.0, 1.0), (2.0, 1.9), (0.1, 3.8), (3.8, 0.1)] {
            let near = points.iter().any(|q| (q[0] - x).hypot(q[2] - z) <= 0.5);
            assert!(near, "nothing tested near {x}, {z}");
        }
        // The heights follow the face.
        let mid = points.iter().find(|q| q[0] == 0.0 && q[2] == 2.0).unwrap();
        assert!((mid[1] - 0.5).abs() < 1e-5, "{mid:?}");
    }

    #[test]
    fn two_stretches_the_mesh_doesnt_join_stay_two_zones() {
        // A ledge beside the floor at one height, no edge between them.
        let mesh = row(4, &[1]);
        let groups = vec![Some(Surface::Ground); 4];
        assert_eq!(
            joined(&groups, &with_edges(&mesh, vec![])),
            vec![vec![0, 1], vec![2, 3]]
        );
    }

    #[test]
    fn a_gate_is_a_doorway_only_between_two_zones() {
        let floor = |doorway| Group {
            room: None,
            surface: Surface::Ground,
            bare: false,
            doorway,
            pit: false,
        };
        // A cracked wall (7) between the trail (0) and a bare room (2),
        // and a rock (9) the trail runs round.
        let groups = [
            Some(floor(None)),
            Some(floor(Some(7))),
            Some(Group {
                bare: true,
                ..floor(None)
            }),
            Some(floor(Some(9))),
        ];
        let ways = [vec![1, 3], vec![0, 2], vec![1], vec![0]];
        let zone = [Some(0), Some(1), Some(2), Some(3)];
        assert_eq!(between_zones(&groups, &ways, &zone), BTreeSet::from([7]));
    }

    #[test]
    fn a_walk_joins_what_no_edge_does_within_one_group() {
        // A collision floor beside the navmesh, a walk across the gap.
        let mesh = row(4, &[1]);
        let walks = vec![vec![], vec![2], vec![1]];
        let groups = vec![Some(Surface::Ground); 4];
        assert_eq!(
            joined(&groups, &with_edges(&mesh, walks.clone())),
            vec![vec![0, 1, 2, 3]]
        );
        let groups = [
            Surface::Ground,
            Surface::Ground,
            Surface::Water,
            Surface::Water,
        ];
        let groups = groups.map(Some);
        assert_eq!(
            joined(&groups, &with_edges(&mesh, walks.clone())),
            vec![vec![0, 1], vec![2, 3]]
        );
    }

    #[test]
    fn a_waters_top_faces_up_from_its_box_or_its_model() {
        let water = |cover| Water {
            name: "FakeWater".into(),
            hash: None,
            // Round the box clockwise seen from above.
            corners: [[0.0, 0.0], [0.0, 2.0], [2.0, 2.0], [2.0, 0.0]],
            cover,
            surface: 3.0,
            depth: 2.0,
            presence: None,
        };
        let boxed = sheet(&water(vec![]));
        assert_eq!(boxed.len(), 2);
        let modelled = sheet(&water(vec![[
            [0.0, 3.0, 0.0],
            [0.0, 3.0, 1.0],
            [1.0, 3.0, 0.0],
        ]]));
        assert_eq!(modelled.len(), 1);
        for t in boxed.iter().chain(&modelled) {
            assert!(facing_up(t), "{t:?}");
            assert!(t.iter().all(|c| c[1] == 3.0), "{t:?}");
        }
    }

    #[test]
    fn a_surface_change_cuts_a_zone() {
        let mesh = row(3, &[]);
        let groups = vec![
            Some(Surface::Ground),
            Some(Surface::Water),
            Some(Surface::Ground),
        ];
        assert_eq!(
            joined(&groups, &with_edges(&mesh, vec![])),
            vec![vec![0], vec![1], vec![2]]
        );
    }

    #[test]
    fn a_room_change_cuts_a_zone() {
        let mesh = row(2, &[]);
        let groups = vec![
            Some((Some(1), Surface::Ground)),
            Some((Some(2), Surface::Ground)),
        ];
        assert_eq!(
            joined(&groups, &with_edges(&mesh, vec![])),
            vec![vec![0], vec![1]]
        );
    }

    #[test]
    fn a_face_with_no_floor_is_in_no_zone() {
        // A lens hole between two stretches of floor.
        let mesh = row(3, &[]);
        let groups = vec![Some(Surface::Ground), None, Some(Surface::Ground)];
        assert_eq!(
            joined(&groups, &with_edges(&mesh, vec![])),
            vec![vec![0], vec![2]]
        );
    }

    #[test]
    fn a_zones_area_is_its_faces_seen_from_above() {
        let mesh = row(3, &[]);
        let area: f32 = (0..3).map(|f| flat_area(&mesh, f)).sum();
        assert!((area - 3.0).abs() < 1e-5, "{area}");
    }

    /// `map`'s zones from the dev dump, or none without one.
    fn dumped(map: &crate::known::Name) -> Option<Vec<Zone>> {
        let romfs = crate::game::dev_dump()?;
        Some(zones(&romfs, Path::new(crate::game::DEV_DUMP), map.get()).unwrap())
    }

    fn of(zones: &[Zone], surface: Surface) -> Vec<&Zone> {
        zones.iter().filter(|z| z.surface == surface).collect()
    }

    #[test]
    fn the_wells_lower_planes_are_poison_and_its_halls_water_plain() {
        let Some(zones) = dumped(crate::known::map::BOTTOM_OF_THE_WELL) else {
            return;
        };
        // The two poison planes' surface is at y 87.3, 3 m deep; the
        // hall's plain water at about y 100.
        let poison = of(&zones, Surface::PoisonWater);
        assert!(!poison.is_empty(), "no poison water");
        assert!(poison.iter().all(|z| z.heights[1] < 88.0), "{poison:?}");
        let water = of(&zones, Surface::Water);
        assert!(water.iter().any(|z| z.heights[0] > 95.0), "no hall water");
        assert!(of(&zones, Surface::Lava).is_empty());
        assert!(of(&zones, Surface::PoisonBog).is_empty());
    }

    #[test]
    fn the_wells_south_bank_is_ground_beside_its_channel() {
        let Some(zones) = dumped(crate::known::map::BOTTOM_OF_THE_WELL) else {
            return;
        };
        // Faces from the moat into the channel to the pool room had their
        // corners in water and crossed the bank's corners between: the
        // two sides of the hall's south bank, the north landing's corner.
        for p in [[-3.4, 100.0, 2.8], [2.4, 100.0, 2.4], [-2.4, 98.8, -64.2]] {
            let zone = super::super::objects::zone_of(&zones, p).expect("a zone");
            assert_eq!(zones[zone].surface, Surface::Ground, "{p:?}");
        }
    }

    #[test]
    fn the_wells_ledges_and_unmeshed_water_are_zones() {
        let Some(zones) = dumped(crate::known::map::BOTTOM_OF_THE_WELL) else {
            return;
        };
        // What the maintainer found bare on the upper floor's map: ledges
        // by the moat the navmesh skips, the west pool that runs down to
        // the lower floor, the north channel's east side.
        for (p, surface) in [
            ([-18.8, 100.3, -8.0], Surface::Ground),
            ([-11.0, 100.0, 2.5], Surface::Ground),
            ([17.8, 97.35, -15.0], Surface::Ground),
            ([-32.0, 99.9, -18.0], Surface::Water),
            ([4.5, 101.37, -50.0], Surface::Water),
        ] {
            let zone = super::super::objects::zone_of(&zones, p).expect("a zone");
            assert_eq!(zones[zone].surface, surface, "{p:?}");
        }
    }

    #[test]
    fn the_craters_pools_are_lava_for_both_ages() {
        use crate::known::map::{DEATH_MOUNTAIN_CRATER_ADULT, DEATH_MOUNTAIN_CRATER_CHILD};
        for map in [DEATH_MOUNTAIN_CRATER_CHILD, DEATH_MOUNTAIN_CRATER_ADULT] {
            let Some(zones) = dumped(map) else {
                return;
            };
            assert!(
                !of(&zones, Surface::Lava).is_empty(),
                "{}: no lava",
                map.get()
            );
            assert!(of(&zones, Surface::PoisonWater).is_empty());
            assert!(
                zones.iter().all(|z| z.room.is_none()),
                "an area has no rooms"
            );
        }
    }

    #[test]
    fn the_shadow_temples_bog_is_poison_bog() {
        let Some(zones) = dumped(crate::known::map::SHADOW_TEMPLE) else {
            return;
        };
        assert!(!of(&zones, Surface::PoisonBog).is_empty());
    }

    #[test]
    fn floor_on_a_bog_triangle_is_bog_and_floor_off_it_or_far_over_it_isnt() {
        let tri = [[0.0, 1.0, 0.0], [4.0, 1.0, 0.0], [0.0, 1.0, 4.0]];
        let bog = [Wall::new("FakeBog", vec![tri])];
        assert!(on_triangles(&bog, [1.0, 1.2, 1.0]));
        assert!(!on_triangles(&bog, [3.5, 1.0, 3.5]), "off its edge");
        assert!(!on_triangles(&bog, [1.0, 3.0, 1.0]), "a floor over it");
    }
}

//! A map's floor cut into zones (derive from rooms, step 3): each a
//! stretch of floor of one surface in one room, joined by a shared edge,
//! a seam between the navmesh's tiles or a walk derive links. Surfaces come from the
//! pause map's paint ([`zootr::map::paint`]), the game's materials only
//! where it has no say, and say nothing yet of what each does to Link:
//! that's step 5. Floor the map's art leaves bare, and no room plan draws,
//! is no zone: the map doesn't show it. The clean slate's floor
//! ([`Floor::as_age`]) keeps it as zones marked bare, for its links to
//! keep where Link reaches them, and gives each gate's footprint a zone of
//! its own, as it does the floor an enemy's block sweeps.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::Path;

use anyhow::Result;
use ounce_formats::{NavMesh, Romfs};
use serde::Serialize;
use zootr::map::rooms::Lookup;

use super::outlines::{central, rings};
use super::room_links::{WIDEN, face_rooms, spread};
use crate::checks::dist;
use crate::derive::ENEMY_COUNTER;
use crate::derive::rooms::buildings;
use crate::nav::Level;
use crate::nav::air::player_blocks;
use crate::nav::clear::grown;
use crate::nav::graph::{Cross, DROP_MIN, Graph, RADIUS, Via};
use crate::nav::lens;
use crate::nav::shape::{Solid, hull, parts_of};
use crate::nav::water::{self, Water};
use crate::tools::{self, Lock};
use crate::warp::Placement;

mod sheets;
use sheets::swum;
mod surfaces;
use surfaces::Surfaces;
pub use surfaces::{Asked, Surface, ask};

/// Under this, in m², a zone is small: most likely a navmesh sliver, kept
/// and listed rather than folded into a neighbour.
pub const SMALL: f32 = 1.0;

/// The size of the cells faces are looked up by, in m.
const CELL: f32 = 2.0;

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
    /// Floor only a flag's waters leave: what they leave dry
    /// ([`Level::flooded`]), and their own tops where they lie elsewhere.
    /// A zone of it is there only once the flag is set.
    flooded: bool,
}

/// How far under a gate's footprint floor still lies in it, in m.
const UNDER_GATE: f32 = 0.5;

/// The corners of the ring an enemy's block sweeps.
const SWEPT: usize = 16;
/// The spots round that ring where floor is looked for.
const ROUND: usize = 4 * SWEPT;

/// Which actors the clean slate's floor cuts a doorway for, by name.
#[derive(Clone, Copy)]
pub struct Gates<'a> {
    /// A solid that opens a way: its footprint, which the cracked wall
    /// over it fills.
    pub opens: &'a dyn Fn(&str) -> bool,
    /// An enemy beaten: the floor its block sweeps ([`blocks`]).
    pub beaten: &'a dyn Fn(&str) -> bool,
}

/// Each solid small-key locks hang on, by hash, with those locks: a
/// dungeon door's shutter. It's a gate as a rock is, with the floor under
/// it for a doorway, and its locks say which key opens it. The game's
/// floor runs under one such door and stops at another, so neither the
/// mesh nor the shutter's name tells a locked door from an open way.
pub fn locked(level: &Level) -> BTreeMap<u64, Vec<Placement>> {
    let small = |name: &str| tools::lock(name) == Some(Lock::Small);
    let on = |s: &Solid, lock: &Placement| {
        let [x, y, z] = lock.pose.at;
        (s.low - UNDER_GATE..=s.high).contains(&y) && s.holds([x, z])
    };
    let locks = |s: &Solid| -> Vec<Placement> {
        (level.placed.iter())
            .filter(|p| small(&p.name) && on(s, p))
            .cloned()
            .collect()
    };
    (level.solids.iter())
        .filter(|s| !small(&s.name))
        .filter_map(|s| Some((s.hash?, locks(s))))
        .filter(|(_, locks)| !locks.is_empty())
        .collect()
}

/// The enemy counters among `placed`: each a wall across a way that
/// stands until the enemies it names are beaten.
pub fn counters(placed: &[Placement]) -> impl Iterator<Item = &Placement> {
    placed.iter().filter(|p| p.name.contains(ENEMY_COUNTER))
}

/// Each enemy counter of `level` as the doorway it seals: its body, a
/// wall thinner than Link, out to where his middle stands beside it. It
/// cuts no mesh, so the level's solids hold none of them.
pub fn sealed(romfs: &Romfs, level: &Level) -> Result<Vec<Solid>> {
    let mut out = vec![];
    for p in counters(&level.placed) {
        let wall = |s: Solid| Solid {
            ring: grown(&s.ring, RADIUS),
            ..s
        };
        out.extend(parts_of(romfs, p)?.into_iter().map(wall));
    }
    Ok(out)
}

/// Whether a move from `leave` to `land` goes through `wall`: over its
/// footprint, both ends at its height. A doorway thinner than the faces
/// cut along it lets a step from one side land on the other.
pub fn through(wall: &Solid, leave: [f32; 3], land: [f32; 3]) -> bool {
    let level = |y: f32| (wall.low - UNDER_GATE..=wall.high).contains(&y);
    let flat = |p: [f32; 3]| [p[0], p[2]];
    level(leave[1]) && level(land[1]) && wall.over(flat(leave), flat(land)).is_some()
}

/// Where each enemy `beaten` says (by actor name) stops Link: the circle
/// its widest body that stops him alone ([`player_blocks`]) sweeps as it
/// turns, from the floor under it up to where it's placed. A Skulltula
/// hangs over its corridor and comes down its thread to meet him. One
/// with floor all the way round it stops nobody, he walks round: only a
/// circle that walls or a drop break the floor round in two counts.
fn blocks(romfs: &Romfs, level: &Level, beaten: &dyn Fn(&str) -> bool) -> Result<Vec<Solid>> {
    let foes: Vec<Placement> = (level.placed.iter())
        .filter(|p| beaten(&p.name))
        .cloned()
        .collect();
    let mut reach = vec![0.0f32; foes.len()];
    let blocks = player_blocks(romfs, &foes)?;
    for b in blocks.iter().filter(|b| b.touch.on_foot) {
        let at = foes[b.placed].pose.at;
        let far = |c: &[f32; 2]| (c[0] - at[0]).hypot(c[1] - at[2]);
        reach[b.placed] = b.solid.ring.iter().map(far).fold(reach[b.placed], f32::max);
    }
    let graph = level.graph();
    let swept = (foes.iter().zip(reach))
        .filter(|&(_, reach)| reach > 0.0)
        .filter_map(|(p, reach)| {
            let at = p.pose.at;
            let floor = graph.floor_under(at, f32::MAX, |_| true)?;
            let spot = |i: usize, of: usize, out: f32| {
                let turn = std::f32::consts::TAU * i as f32 / of as f32;
                [at[0] + out * turn.cos(), at[2] + out * turn.sin()]
            };
            let corner = |i: usize| spot(i, SWEPT, reach);
            // His middle passes his own half-width out from the block.
            let walked = |i: usize| {
                let [x, z] = spot(i % ROUND, ROUND, reach + RADIUS);
                graph.floor([x, floor.at[1], z], DROP_MIN).is_some()
            };
            let runs = (0..ROUND).filter(|&i| walked(i) && !walked(i + 1)).count();
            (runs > 1).then(|| Solid {
                name: p.name.clone(),
                hash: p.hash,
                ring: hull((0..SWEPT).map(corner).collect()),
                low: floor.at[1],
                high: at[1],
            })
        });
    Ok(swept.collect())
}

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
        Self::build(romfs, game, map, None, None, &[])
    }

    /// The clean slate's floor (the maintainer, 2026-12-18): [`Floor::of`]
    /// with Link a child or not where `child` says (else as [`Level::of`]
    /// reads the map's name), floor the map's art leaves bare kept as
    /// zones marked so, and what each of `gates` stands on cut out as a
    /// zone of its own: a doorway. Floor under water is kept where one
    /// of `drained` leaves it dry ([`Level::with_floors_in`]).
    pub fn as_age(
        romfs: &Romfs,
        game: &Path,
        map: &str,
        child: Option<bool>,
        gates: Gates,
        drained: &[&[Water]],
    ) -> Result<Self> {
        Self::build(romfs, game, map, child, Some(gates), drained)
    }

    fn build(
        romfs: &Romfs,
        game: &Path,
        map: &str,
        child: Option<bool>,
        gates: Option<Gates>,
        drained: &[&[Water]],
    ) -> Result<Self> {
        let rooms = Lookup::of(romfs, game, map)?;
        let mut level = Level::of(romfs, game, map)?;
        if let Some(child) = child {
            level.child = child;
        }
        // The clean slate (the maintainer, 2026-12-18): his age's row, the
        // age read from the map's name when none is given.
        if child.is_some() || gates.is_some() {
            let limits = crate::nav::limits::limits();
            level.step_up = Some(limits.reach(level.child).step_up.value * limits.margin);
        }
        // A gate's body is no wall: a way past it takes its word, as a walk
        // through its doorway does (the clean slate). A locked door's
        // shutter is one too, whatever its name, with the locks on it.
        let keyed = locked(&level);
        let chains: BTreeSet<u64> = (keyed.values().flatten())
            .filter_map(|lock| lock.hash)
            .collect();
        let gate = |opens: &dyn Fn(&str) -> bool, name: &str, hash: Option<u64>| {
            opens(name) || hash.is_some_and(|h| keyed.contains_key(&h))
        };
        if let Some(Gates { opens, .. }) = gates {
            let chain = |p: &Placement| p.hash.is_some_and(|h| chains.contains(&h));
            let kept: Vec<_> = (level.placed.iter())
                .filter(|p| !gate(opens, &p.name, p.hash) && !chain(p))
                .cloned()
                .collect();
            level.walls = crate::nav::mesh::walls(romfs, game, map, &kept)?;
        }
        let mut level = level.with_floors_in(romfs, &[], drained)?;
        // A lockable building's inside is floor of the street's: the clean
        // slate walls its doorway off, and links the two sides by its door.
        if gates.is_some() {
            level.doorways = buildings::doors(&level.placed);
        }
        let surfaces = Surfaces::of(romfs, game, &level, rooms.as_ref())?;
        let swum = swum(&level, &surfaces, rooms.as_ref(), drained);
        let clean = gates.is_some();
        let doorways: Vec<Solid> = match gates {
            Some(Gates { opens, beaten }) => (level.solids.iter())
                .filter(|s| gate(opens, &s.name, s.hash))
                .cloned()
                .chain(blocks(romfs, &level, beaten)?)
                .chain(sealed(romfs, &level)?)
                .collect(),
            None => vec![],
        };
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
        // The level as each flag's waters leave it, for the floor only
        // they leave dry.
        let dry: Vec<Graph> = drained.iter().map(|w| level.graph_in(w)).collect();
        let room = match &rooms {
            Some(r) => {
                let mut room = face_rooms(&graph, |p| r.near(p, WIDEN));
                dry.iter().for_each(|g| spread(g, &mut room));
                room
            }
            None => vec![None; graph.centers.len()],
        };
        // Floor only a flag's waters leave: what they leave dry, and their
        // own tops where they lie elsewhere.
        let sunk = |f: usize| level.on_sheet(f) && !water::on_top(&level.waters, graph.centers[f]);
        let stated = |f: usize| level.flooded(f) || sunk(f);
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
                    // A water's top is painted where it lies before a
                    // flag moves it.
                    bare: !shown && !sunk(f),
                    doorway,
                    pit,
                    flooded: stated(f),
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
        let mut next = match clean {
            true => walked_both_ways(&graph),
            false => with_edges(&level.mesh, walks(&graph, false)),
        };
        for (f, to) in dry
            .iter()
            .flat_map(|g| walked_both_ways(g).into_iter().enumerate())
        {
            if stated(f) {
                next[f].extend(to.into_iter().filter(|&t| stated(t)));
            }
        }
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
            // A locked door's doorway is as thin as the door, and kept
            // however small.
            .filter(|(area, faces)| {
                let door = groups[faces[0]].and_then(|g| g.doorway);
                faces[0] < navmesh || *area >= SMALL || door.is_some_and(|d| keyed.contains_key(&d))
            })
            .map(|(area, faces)| {
                let Group {
                    room,
                    surface,
                    bare,
                    doorway,
                    pit,
                    ..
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

/// Whether a face with `corners` lies across an edge of what `key` says:
/// the points [`over`] it don't all get one answer. Corners alone miss a
/// face from a moat into a channel, whose corners are all in water and
/// whose middle covers the bank's corner between.
fn across_by<K: PartialEq>(corners: &[[f32; 3]], key: impl Fn([f32; 3]) -> K) -> bool {
    let mut points = over(corners, lens::FINE);
    let first = points.next().map(&key);
    points.any(|p| Some(key(p)) != first)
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
            flooded: false,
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
    fn a_move_goes_through_a_wall_over_its_footprint_at_its_height() {
        // A wall 3 m wide and 0.8 m thick across z, standing 5 m.
        let wall = Solid {
            name: String::new(),
            hash: None,
            ring: vec![[-1.5, -0.4], [1.5, -0.4], [1.5, 0.4], [-1.5, 0.4]],
            low: 0.0,
            high: 5.0,
        };
        let step = |x: f32, y: f32| through(&wall, [x, y, -0.6], [x, y, -0.1]);
        assert!(step(0.0, 0.0), "a step from one side into it");
        assert!(!step(2.0, 0.0), "past its end");
        assert!(!step(0.0, 6.0), "over its top");
        assert!(!through(&wall, [0.0, 0.0, -2.0], [1.0, 0.0, -1.0]));
    }

    #[test]
    fn the_shadow_temples_bog_is_poison_bog() {
        let Some(zones) = dumped(crate::known::map::SHADOW_TEMPLE) else {
            return;
        };
        assert!(!of(&zones, Surface::PoisonBog).is_empty());
    }
}

//! The maintainer's confirmed entries that name a spot (puzzle links
//! spec): each found on the level's floor, checked, and turned into
//! what derive writes. A spot link replaces the derived arcs between the
//! same rooms (or parts of a room) by its `via`, or adds one; `needs =
//! "never"` only removes. A `[[floor]]` gives floor no room had to its
//! file's room. A flag with `at` replaces the derived flag of its hash.
//! A `[[part]]` cuts the floor Link walks both ways from its spot out of
//! its room (room parts spec, parts by hand): derive takes it for a room
//! of its own, numbered by [`node`], and writes it as that part.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use anyhow::{Result, bail, ensure};

use crate::nav::graph::{self, Cross, Graph, Snap, Via as NavVia};
use crate::rules::rooms::{Flag, FloorClaim, Key, MAIN, Part, Point, Room, SpotLink, Via, Wall};

use super::Segment;
use super::label::Labels;
use super::locks::Lock;

/// How far under a spot its floor may be, in m (room reach rule 8).
const BELOW: f32 = 0.3;
/// A spot written to a decimal may sit this far under its floor, in m.
const ROUNDING: f32 = 0.05;

/// The face under spot `p`.
fn floor_at(graph: &Graph, p: Point) -> Option<Snap> {
    let [x, y, z] = p.0;
    graph.nearest_floor([x, y + ROUNDING, z], BELOW + ROUNDING, |_| true)
}

/// Room `room`'s part `key` as derive numbers it: the room's number, with
/// the key over it. Part `a` is the room's own number.
pub(super) fn node(room: u32, key: Key) -> u32 {
    room | u32::from(key.0) << 16
}

/// A node's room and part key.
pub(super) fn split(node: u32) -> (u32, Key) {
    (node & 0xFFFF, Key((node >> 16) as u16))
}

/// Room `room`, or the part of it `floor` (the node of the floor under a
/// placement) is in.
pub(super) fn in_part(room: u32, floor: Option<u32>) -> u32 {
    floor.filter(|&n| split(n).0 == room).unwrap_or(room)
}

/// Whether a spot link costs nothing to take.
pub(super) fn free(link: &SpotLink) -> bool {
    link.needs.trim() == crate::derive::ALWAYS
}

fn warn(warnings: &mut Vec<String>, room: u32, hash: u32, setter: u32) {
    let w = format!("flag #{hash:08x}: confirmed in room {room}, but a setter is in room {setter}");
    if !warnings.contains(&w) {
        warnings.push(w);
    }
}

fn never(link: &SpotLink) -> bool {
    link.needs.trim() == "never"
}

/// A confirmed entry of room `room`, and whether any map found its spot
/// on the floor and, for a removal, a derived arc it removed.
struct Entry<'b, T> {
    room: u32,
    it: &'b T,
    found: AtomicBool,
    /// Set by `Here::takes_room_arc` and `takes_parts_arc` when the
    /// entry's link stands in for a derived arc: `finish` needs it for a
    /// removal.
    hit: AtomicBool,
    /// For a flag: the node its spot's floor is in, its room or a part.
    node: AtomicU32,
}

impl<'b, T> Entry<'b, T> {
    fn of(room: u32, it: &'b T) -> Self {
        Self {
            room,
            it,
            found: AtomicBool::new(false),
            hit: AtomicBool::new(false),
            node: AtomicU32::new(room),
        }
    }
}

impl Entry<'_, SpotLink> {
    /// The link as an error names it.
    fn what(&self) -> String {
        let l = self.it;
        format!(
            "confirmed room {}: link from {} to {}",
            self.room, l.from, l.to
        )
    }
}

/// One dungeon's confirmed spot entries.
pub(super) struct Confirmed<'b> {
    links: Vec<Entry<'b, SpotLink>>,
    flags: Vec<Entry<'b, Flag>>,
    floors: Vec<Entry<'b, FloorClaim>>,
    parts: Vec<Entry<'b, Part>>,
    walls: Vec<Entry<'b, Wall>>,
}

/// A spot link as one map has it: its two ends' (room, part), and the
/// path between them.
pub(super) struct Placed<'b> {
    pub link: &'b SpotLink,
    pub from: (u32, usize),
    pub to: (u32, usize),
    pub at: Segment,
}

/// One map's spot links, and the derived arcs they replace.
pub(super) struct Here<'c, 'b> {
    of: &'c Confirmed<'b>,
    pub links: Vec<Placed<'b>>,
    rooms: HashMap<(u32, u32, Via), usize>,
    parts: HashMap<(usize, usize, Via), usize>,
}

impl Here<'_, '_> {
    fn replaced(&self, i: Option<&usize>) -> bool {
        i.inspect(|&&i| self.of.links[i].hit.store(true, Relaxed))
            .is_some()
    }

    /// Whether a confirmed link stands in for a derived arc from room `a`
    /// to room `b` by `via`, recording on the link that it took one.
    pub fn takes_room_arc(&self, a: u32, b: u32, via: Via) -> bool {
        self.replaced(self.rooms.get(&(a, b, via)))
    }

    /// Whether a confirmed link stands in for a derived arc from part `a`
    /// of a room to its part `b` by `via`, recording on the link that it
    /// took one.
    pub fn takes_parts_arc(&self, a: usize, b: usize, via: Via) -> bool {
        self.replaced(self.parts.get(&(a, b, via)))
    }
}

impl<'b> Confirmed<'b> {
    /// The spot entries of the rooms of the dungeon at `node`, each flag's
    /// hash one GameData has (`in_game`).
    pub fn of(rooms: &'b [Room], folder: &str, in_game: impl Fn(u32) -> bool) -> Result<Self> {
        let mut out = Confirmed {
            links: vec![],
            flags: vec![],
            floors: vec![],
            parts: vec![],
            walls: vec![],
        };
        for r in rooms.iter().filter(|r| r.folder == folder) {
            let room = r.file.room;
            out.links
                .extend(r.spots.link.iter().map(|l| Entry::of(room, l)));
            out.floors
                .extend(r.spots.floor.iter().map(|f| Entry::of(room, f)));
            out.walls
                .extend(r.spots.wall.iter().map(|w| Entry::of(room, w)));
            for p in &r.spots.part {
                ensure!(
                    p.key != MAIN,
                    "confirmed room {room}: part `a` is the rest of the room: name no part for it"
                );
                out.parts.push(Entry::of(room, p));
            }
            for f in &r.spots.flag {
                ensure!(
                    in_game(f.hash),
                    "confirmed room {room}: flag #{:08x} isn't in GameData",
                    f.hash
                );
                out.flags.push(Entry::of(room, f));
            }
        }
        Ok(out)
    }

    /// Gives each `[[floor]]`'s floor to its room: the faces in no room
    /// walk-joined to its spot, across shared edges and the seams between
    /// two navmesh pieces, never past what `blocked` says stands on a path.
    pub fn claim(
        &self,
        graph: &Graph,
        labels: &mut Labels,
        blocked: impl Fn([f32; 3], [f32; 3]) -> bool,
    ) -> Result<()> {
        for e in &self.floors {
            let Some(snap) = floor_at(graph, e.it.at) else {
                continue;
            };
            e.found.store(true, Relaxed);
            if let Some(r) = labels.room[snap.face] {
                bail!(
                    "confirmed room {}: floor at {} is room {r}'s already: [[floor]] claims floor in no room",
                    e.room,
                    e.it.at
                );
            }
            let mut queue = VecDeque::from([snap.face]);
            labels.room[snap.face] = Some(e.room);
            while let Some(f) = queue.pop_front() {
                for arc in &graph.arcs[f] {
                    let walk = match arc.cross {
                        Cross::Edge(_) => true,
                        Cross::Link { via, .. } => via == crate::nav::graph::Via::Walk,
                    };
                    let (a, b) = super::label::path_of(graph, f, arc);
                    if walk && labels.room[arc.to].is_none() && !blocked(a, b) {
                        labels.room[arc.to] = Some(e.room);
                        queue.push_back(arc.to);
                    }
                }
            }
        }
        Ok(())
    }

    /// Cuts every walk and step whose way crosses a `[[wall]]`, so the
    /// floors on its two sides count as two walk floors. A face is one
    /// node, so the way runs through each end face's centre, as an edge's
    /// does: one wide triangle under the wall can't carry Link across it.
    pub fn wall(&self, graph: &mut Graph) {
        wall_off(graph, |way| self.cuts(way));
    }

    /// Whether the way through `way`'s points crosses any `[[wall]]`.
    /// Every wall on it is found, so two on one line both are.
    pub fn cuts(&self, way: &[[f32; 3]]) -> bool {
        let mut cut = false;
        for e in &self.walls {
            if walls_off_way(way, e.it.from.0, e.it.to.0, e.it.tall) {
                e.found.store(true, Relaxed);
                cut = true;
            }
        }
        cut
    }

    /// Cuts each `[[part]]`'s walk floor out of its room: its faces take
    /// the part's [`node`].
    pub fn cut(&self, graph: &Graph, labels: &mut Labels) -> Result<()> {
        let mut keys: HashMap<(u32, usize), Key> = HashMap::new();
        let on_map: HashSet<u32> = labels.room.iter().flatten().map(|&n| split(n).0).collect();
        for e in self.parts.iter().filter(|e| on_map.contains(&e.room)) {
            let Some(snap) = floor_at(graph, e.it.at) else {
                continue;
            };
            let r = labels.room[snap.face];
            ensure!(
                r == Some(e.room),
                "confirmed room {}: part {} at {} is in room {r:?}, not this file's",
                e.room,
                e.it.key,
                e.it.at
            );
            e.found.store(true, Relaxed);
            keys.insert((e.room, labels.walk[snap.face]), e.it.key);
        }
        labels.room = cut(&labels.room, &labels.walk, &keys);
        Ok(())
    }

    /// Each part's node, with its first entry's spot and why.
    pub fn parts(&self) -> super::Parts {
        let mut out = BTreeMap::new();
        for e in &self.parts {
            let why = format!("confirmed: {}", e.it.why);
            let region = e.it.region.clone();
            out.entry(node(e.room, e.it.key))
                .or_insert((e.it.at, why, region));
        }
        out
    }

    /// The spot links whose `from` stands on this map's floor, checked.
    pub fn locate<'c>(&'c self, graph: &Graph, labels: &Labels) -> Result<Here<'c, 'b>> {
        let mut here = Here {
            of: self,
            links: vec![],
            rooms: HashMap::new(),
            parts: HashMap::new(),
        };
        let on_map: HashSet<u32> = labels.room.iter().flatten().map(|&n| split(n).0).collect();
        for (i, e) in self.links.iter().enumerate() {
            let l = e.it;
            if !on_map.contains(&e.room) {
                continue;
            }
            let Some(from) = floor_at(graph, l.from) else {
                continue;
            };
            let Some(to) = floor_at(graph, l.to) else {
                bail!("{}: `to` has no floor within {BELOW} m under it", e.what());
            };
            let (ra, rb) = (labels.room[from.face], labels.room[to.face]);
            let Some(na) = ra.filter(|&n| split(n).0 == e.room) else {
                bail!("{}: `from` is in room {ra:?}, not this file's", e.what());
            };
            let Some(rb) = rb else {
                bail!(
                    "{}: `to` is in no room: claim its floor with a [[floor]]",
                    e.what()
                );
            };
            let (pa, pb) = (labels.part[from.face], labels.part[to.face]);
            let twice = match na == rb {
                true => {
                    ensure!(
                        pa != pb,
                        "{}: both spots are one part of the room",
                        e.what()
                    );
                    here.parts.insert((pa, pb, l.via), i).is_some()
                }
                false => here.rooms.insert((na, rb, l.via), i).is_some(),
            };
            ensure!(
                !twice,
                "{}: a second link for those ends by {}",
                e.what(),
                l.via.word()
            );
            e.found.store(true, Relaxed);
            if !never(l) {
                here.links.push(Placed {
                    link: l,
                    from: (na, pa),
                    to: (rb, pb),
                    at: (from.at, to.at),
                });
            }
        }
        Ok(here)
    }

    /// Checks each flag with `at` whose spot is on this map's floor, and
    /// sets it in the part of its room the spot is in.
    pub fn place_flags(&self, graph: &Graph, labels: &Labels) -> Result<()> {
        for e in &self.flags {
            let Some(at) = e.it.at else { continue };
            let Some(snap) = floor_at(graph, at) else {
                continue;
            };
            let n = labels.room[snap.face];
            let r = n.map(|n| split(n).0);
            ensure!(
                r == Some(e.room),
                "confirmed room {}: flag {} at {at} is in room {r:?}, not this file's",
                e.room,
                e.it.word()
            );
            let (n, key) = n.map(|n| (n, split(n).1)).expect("in this file's room");
            ensure!(
                e.it.part.is_none_or(|k| k == key),
                "confirmed room {}: flag {} at {at} is in part {key}, not {}",
                e.room,
                e.it.word(),
                e.it.part.map_or(String::new(), |k| k.to_string())
            );
            e.node.store(n, Relaxed);
            e.found.store(true, Relaxed);
        }
        Ok(())
    }

    /// Each flag with `at`, by hash, with the node it's set in.
    pub fn flags(&self) -> HashMap<u32, (u32, &'b Flag)> {
        (self.flags.iter())
            .map(|e| (e.it.hash, (e.node.load(Relaxed), e.it)))
            .collect()
    }

    /// Warns of each flag with `at` that a placement in another room sets:
    /// `setter_rooms` gives the rooms of a flag's known setters.
    pub fn writers(&self, setter_rooms: impl Fn(u32) -> Vec<u32>, warnings: &mut Vec<String>) {
        for e in &self.flags {
            for r in setter_rooms(e.it.hash).into_iter().filter(|&r| r != e.room) {
                warn(warnings, e.room, e.it.hash, r);
            }
        }
    }

    /// Each lock derive traced on a flag with `at` takes the entry's room.
    pub fn place_locks<'l>(
        &self,
        locks: impl Iterator<Item = &'l mut Lock>,
        warnings: &mut Vec<String>,
    ) {
        let placed = self.flags();
        for lock in locks {
            let Some(&(r, _)) = placed.get(&lock.hash()) else {
                continue;
            };
            if let Some(was) = lock.room.filter(|&was| split(was).0 != split(r).0) {
                warn(warnings, split(r).0, lock.hash(), split(was).0);
            }
            lock.room = Some(r);
        }
    }

    /// After every map: each spot found on some floor, and each removal
    /// removed a derived arc.
    pub fn finish(&self) -> Result<()> {
        for e in &self.links {
            let l = e.it;
            ensure!(
                e.found.load(Relaxed),
                "{}: `from` has no floor within {BELOW} m under it in any map",
                e.what()
            );
            ensure!(
                !never(l) || e.hit.load(Relaxed),
                "{}: needs \"never\", but derive has no arc there by {} to remove",
                e.what(),
                l.via.word()
            );
        }
        for e in &self.flags {
            ensure!(
                e.found.load(Relaxed),
                "confirmed room {}: flag {}: `at` has no floor within {BELOW} m under it in any map",
                e.room,
                e.it.word()
            );
        }
        for e in &self.parts {
            ensure!(
                e.found.load(Relaxed),
                "confirmed room {}: part {} at {} has no floor within {BELOW} m under it in any map",
                e.room,
                e.it.key,
                e.it.at
            );
        }
        for e in &self.floors {
            ensure!(
                e.found.load(Relaxed),
                "confirmed room {}: [[floor]] at {} has no floor within {BELOW} m under it in any map",
                e.room,
                e.it.at
            );
        }
        for e in &self.walls {
            ensure!(
                e.found.load(Relaxed),
                "confirmed room {}: [[wall]] from {} to {} ({}) cuts no walk in any map",
                e.room,
                e.it.from,
                e.it.to,
                e.it.why
            );
        }
        Ok(())
    }
}

/// Whether the way from `a` to `b` crosses the wall from `p` to `q`,
/// seen from above, at a height the wall stands at: from [`graph::RISE`]
/// under its foot to `tall` over it. A way that climbs to that height as
/// it crosses (a step up onto the wall's floor, as high as the adult's)
/// crosses it too; one passing lower, under the wall, doesn't.
fn walls_off(a: [f32; 3], b: [f32; 3], p: [f32; 3], q: [f32; 3], tall: f32) -> bool {
    let cross = |o: [f32; 3], u: [f32; 3], v: [f32; 3]| {
        (u[0] - o[0]) * (v[2] - o[2]) - (u[2] - o[2]) * (v[0] - o[0])
    };
    let (d1, d2) = (cross(p, q, a), cross(p, q, b));
    let (d3, d4) = (cross(a, b, p), cross(a, b, q));
    if d1 * d2 >= 0.0 || d3 * d4 >= 0.0 {
        return false;
    }
    let t = d1 / (d1 - d2);
    let y = a[1] + t * (b[1] - a[1]);
    let base = p[1].min(q[1]);
    let stands = base - graph::RISE..base + tall;
    stands.contains(&y) || stands.contains(&a[1].max(b[1]))
}

/// Cuts every walk and step in `graph` whose way `cuts` says crosses a
/// wall, the way through each end face's centre.
pub(super) fn wall_off(graph: &mut Graph, cuts: impl Fn(&[[f32; 3]]) -> bool) {
    for f in 0..graph.arcs.len() {
        let start = graph.centers[f];
        let centers = &graph.centers;
        graph.arcs[f].retain(|arc| {
            let (a, b) = match arc.cross {
                Cross::Edge(_) => (start, centers[arc.to]),
                Cross::Link {
                    via: NavVia::Walk | NavVia::Step,
                    from,
                    to,
                } => (from, to),
                Cross::Link { .. } => return true,
            };
            !cuts(&[start, a, b, centers[arc.to]])
        });
    }
}

/// [`walls_off`] along each leg of `way`.
pub(super) fn walls_off_way(way: &[[f32; 3]], p: [f32; 3], q: [f32; 3], tall: f32) -> bool {
    way.windows(2).any(|w| walls_off(w[0], w[1], p, q, tall))
}

/// Each face's node: a walk floor `keys` names takes its part's.
pub(super) fn cut(
    room: &[Option<u32>],
    walk: &[usize],
    keys: &HashMap<(u32, usize), Key>,
) -> Vec<Option<u32>> {
    (room.iter().zip(walk))
        .map(|(&r, w)| r.map(|r| keys.get(&(r, *w)).map_or(r, |&k| node(r, k))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::label::InWay;
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph;
    use crate::rules::rooms::{RoomFile, Spots};

    /// Five floors in a row along x, 2 m each: rooms 1 and 2, then one
    /// in no room. Room 1 is two parts (a web between them).
    fn row() -> (ounce_formats::NavMesh, Labels) {
        let m = mesh(&[
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(4.0, 0.0, 6.0, 2.0, 0.0),
            quad(6.0, 0.0, 8.0, 2.0, 0.0),
            quad(8.0, 0.0, 10.0, 2.0, 0.0),
        ]);
        let labels = Labels {
            room: vec![Some(1), Some(1), Some(2), Some(2), None],
            part: vec![0, 1, 2, 2, 3],
            walk: vec![0, 1, 2, 2, 3],
            near: vec![],
        };
        (m, labels)
    }

    /// Room `n` of a fake temple, its spot entries split out as the
    /// loader does.
    fn room(n: u32, entries: &str) -> Room {
        let text = format!("room = {n}\nname = \"Fake Room\"\n{entries}");
        let mut file: RoomFile = toml::from_str(&text).unwrap();
        let (flag, rest) = std::mem::take(&mut file.flag)
            .into_iter()
            .partition(|f| f.at.is_some());
        file.flag = rest;
        let spots = Spots {
            link: std::mem::take(&mut file.spot_link),
            flag,
            floor: std::mem::take(&mut file.floor),
            part: std::mem::take(&mut file.part),
            wall: std::mem::take(&mut file.wall),
        };
        Room {
            node: "FakeTemple".into(),
            folder: "fake-temple".into(),
            leaf: String::new(),
            file,
            live: false,
            spots,
            overruled: vec![],
        }
    }

    /// Parts by hand: a confirmed part's walk floor leaves its room for
    /// the part's node, and each spot's part is found.
    #[test]
    fn a_confirmed_part_cuts_its_walk_floor_from_the_room() {
        let keys = HashMap::from([((1, 1), Key(1))]);
        let cut = cut(&[Some(1), Some(1), Some(2), None], &[0, 1, 2, 3], &keys);
        assert_eq!(cut, [Some(1), Some(node(1, Key(1))), Some(2), None]);
        assert_eq!(split(node(17, Key(2))), (17, Key(2)));
        assert_eq!(in_part(1, cut[1]), node(1, Key(1)));
        assert_eq!(in_part(2, cut[1]), 2, "another room's part");

        let (m, mut labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let rooms = [room(
            1,
            "[[part]]\nkey = \"b\"\nat = \"3,0,1\"\nwhy = \"fake\"\nevidence = [\"fake\"]\n",
        )];
        let confirmed = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        confirmed.cut(&g, &mut labels).unwrap();
        assert_eq!(labels.room[..2], [Some(1), Some(node(1, Key(1)))]);
        confirmed.finish().unwrap();
        assert_eq!(
            confirmed.parts().keys().collect::<Vec<_>>(),
            [&node(1, Key(1))]
        );
    }

    fn link(from: &str, to: &str, needs: &str, via: &str) -> String {
        format!(
            "[[link]]\nfrom = \"{from}\"\nto = \"{to}\"\nneeds = \"{needs}\"\nvia = \"{via}\"\nwhy = \"fake\"\n"
        )
    }

    fn err(r: Result<impl Sized>) -> String {
        match r {
            Ok(_) => panic!("no error"),
            Err(e) => format!("{e:#}"),
        }
    }

    #[test]
    fn a_spot_link_replaces_the_arcs_between_its_rooms_or_parts_by_its_via() {
        let (m, labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let rooms = [room(
            1,
            &[
                link("1,0,1", "7,0,1", "always", "fall"),
                link("1,0,1", "3,0.2,1", "flag:#1a2b3c4d", "climb"),
            ]
            .concat(),
        )];
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        let here = c.locate(&g, &labels).unwrap();
        assert_eq!(here.links.len(), 2);
        assert_eq!((here.links[0].from, here.links[0].to), ((1, 0), (2, 2)));
        assert!(here.takes_room_arc(1, 2, Via::Fall));
        assert!(!here.takes_room_arc(1, 2, Via::Walk), "another via stays");
        assert!(here.takes_parts_arc(0, 1, Via::Climb));
        assert!(!here.takes_parts_arc(1, 0, Via::Climb), "one way");
        c.finish().unwrap();
    }

    #[test]
    fn never_removes_an_arc_and_must_find_one() {
        let (m, labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let rooms = [room(1, &link("1,0,1", "5,0,1", "never", "jump"))];
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        let here = c.locate(&g, &labels).unwrap();
        assert!(here.links.is_empty(), "a removal adds nothing");
        assert!(err(c.finish()).contains("no arc there by jump"));
        assert!(here.takes_room_arc(1, 2, Via::Jump));
        c.finish().unwrap();
    }

    #[test]
    fn each_spot_stands_on_floor_in_its_files_room() {
        let (m, labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let locate = |r: Room| {
            let rooms = [r];
            let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
            c.locate(&g, &labels).map(|_| ()).and_then(|_| c.finish())
        };
        let wrong = locate(room(2, &link("1,0,1", "5,0,1", "always", "walk")));
        assert!(err(wrong).contains("not this file's"));
        let roomless = locate(room(1, &link("1,0,1", "9,0,1", "always", "walk")));
        assert!(err(roomless).contains("claim its floor"));
        let high = locate(room(1, &link("1,0,1", "5,1,1", "always", "walk")));
        assert!(err(high).contains("no floor within 0.3 m"));
        let nowhere = locate(room(1, &link("1,5,1", "5,0,1", "always", "walk")));
        assert!(err(nowhere).contains("in any map"));
        let one_part = locate(room(2, &link("5,0,1", "7,0,1", "always", "walk")));
        assert!(err(one_part).contains("one part"));
    }

    /// An area's maps share their ground: a link stands only on the map
    /// that holds its file's room.
    #[test]
    fn a_link_skips_a_map_without_its_room() {
        let (m, labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let rooms = [room(3, &link("1,0,1", "5,0,1", "always", "walk"))];
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        assert!(c.locate(&g, &labels).unwrap().links.is_empty());
        assert!(err(c.finish()).contains("in any map"));
    }

    /// A part, like a link, stands only on the map that holds its room.
    #[test]
    fn a_part_skips_a_map_without_its_room() {
        let (m, mut labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let part = "[[part]]\nkey = \"b\"\nat = \"3,0,1\"\nwhy = \"fake\"\nevidence = [\"fake\"]\n";
        let rooms = [room(3, part)];
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        let before = labels.room.clone();
        c.cut(&g, &mut labels).unwrap();
        assert_eq!(labels.room, before);
    }

    #[test]
    fn a_floor_claim_takes_only_floor_in_no_room() {
        let (m, mut labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let claim = "[[floor]]\nat = \"9,0,1\"\nwhy = \"fake\"\n";
        let rooms = [room(2, claim)];
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        c.claim(&g, &mut labels, |_, _| false).unwrap();
        assert_eq!(labels.room, [Some(1), Some(1), Some(2), Some(2), Some(2)]);
        c.finish().unwrap();
        let (_, mut labels) = row();
        let taken = [room(2, &claim.replace("9,0,1", "1,0,1"))];
        let c = Confirmed::of(&taken, "fake-temple", |_| true).unwrap();
        assert!(err(c.claim(&g, &mut labels, |_, _| false)).contains("room 1's already"));
    }

    #[test]
    fn a_wall_cuts_the_walks_across_it_and_must_cut_one() {
        let (m, _) = row();
        let mut g = Graph::build(&m, &[], graph::step_up(true));
        let crosses = |g: &Graph| {
            (0..g.arcs.len())
                .flat_map(|f| g.arcs[f].iter().map(move |a| (f, a.to)))
                .any(|(f, to)| (f < 3) != (to < 3))
        };
        assert!(crosses(&g));
        let wall =
            "[[wall]]\nfrom = \"6,0,-1\"\nto = \"6,0,3\"\nwhy = \"fake\"\nevidence = [\"fake\"]\n";
        let rooms = [room(2, wall)];
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        c.wall(&mut g);
        assert!(!crosses(&g), "a walk across the wall stays");
        assert!(g.arcs[0].iter().any(|a| a.to == 1), "a walk beside it goes");
        c.finish().unwrap();
        // Two files' walls on one line each cut it: neither cuts nothing.
        let mut g = Graph::build(&m, &[], graph::step_up(true));
        let twice = [room(2, wall), room(3, wall)];
        let c = Confirmed::of(&twice, "fake-temple", |_| true).unwrap();
        c.wall(&mut g);
        c.finish().unwrap();
        let away = [room(2, &wall.replace("6,0,", "20,0,"))];
        let c = Confirmed::of(&away, "fake-temple", |_| true).unwrap();
        c.wall(&mut g);
        assert!(err(c.finish()).contains("cuts no walk"));
        let high = [room(2, &wall.replace("6,0,", "6,5,"))];
        let mut g = Graph::build(&m, &[], graph::step_up(true));
        let c = Confirmed::of(&high, "fake-temple", |_| true).unwrap();
        c.wall(&mut g);
        assert!(crosses(&g), "a wall well above the floor stops nothing");
    }

    /// A jump across a wall's line joins no parts either: the labels'
    /// level gaps stop at it as a walk does, and a wall that stops only a
    /// jump is found.
    #[test]
    fn a_wall_stops_a_climb_onto_its_floor_and_not_a_walk_under_it() {
        let (p, q) = ([1.0, 3.0, -1.0], [1.0, 3.0, 1.0]);
        let climb = walls_off([0.0, 0.5, 0.0], [2.0, 3.0, 0.0], p, q, 2.0);
        assert!(climb, "a step 2.5 m up onto the wall's floor");
        let under = walls_off([0.0, 0.5, 0.0], [2.0, 0.5, 0.0], p, q, 2.0);
        assert!(!under, "a walk 2.5 m under its foot");
    }

    #[test]
    fn a_wall_parts_floor_a_jump_across_it_would_join() {
        let m = mesh(&[quad(0.0, 0.0, 2.0, 2.0, 0.0), quad(3.0, 0.0, 5.0, 2.0, 0.0)]);
        let g = Graph::build(&m, &[], graph::step_up(true));
        let part = |blocked: &(dyn Fn(&[[f32; 3]]) -> InWay + Sync)| {
            super::super::label::label(&g, &[], &HashMap::new(), usize::MAX, blocked).part
        };
        let open = part(&|_| InWay::Clear);
        assert_eq!(open[0], open[1], "a jump joins them");
        let wall = "[[wall]]\nfrom = \"2.5,0,-1\"\nto = \"2.5,0,3\"\nwhy = \"fake\"\nevidence = [\"fake\"]\n";
        let rooms = [room(2, wall)];
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        let walled = part(&|w| if c.cuts(w) { InWay::Shut } else { InWay::Clear });
        assert_ne!(walled[0], walled[1]);
        c.finish().unwrap();
    }

    #[test]
    fn a_placed_flag_is_in_game_data_and_its_files_room() {
        let (m, labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let flag = "[[flag]]\nhash = 0x1a2b3c4d\nname = \"Fake Room Cleared\"\nat = \"5,0,1\"\nneeds = \"always\"\nwhy = \"fake fight\"\n";
        let rooms = [room(2, flag)];
        assert!(err(Confirmed::of(&rooms, "fake-temple", |_| false)).contains("isn't in GameData"));
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        c.place_flags(&g, &labels).unwrap();
        c.finish().unwrap();
        assert_eq!(c.flags()[&0x1a2b3c4d].0, 2);
        let mut warnings = vec![];
        c.writers(|_| vec![2], &mut warnings);
        assert!(warnings.is_empty(), "set in its own room");
        c.writers(|_| vec![1, 1], &mut warnings);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("a setter is in room 1"));
        let wrong = [room(1, flag)];
        let c = Confirmed::of(&wrong, "fake-temple", |_| true).unwrap();
        assert!(err(c.place_flags(&g, &labels)).contains("not this file's"));
    }

    /// A flag set up on a part of its room (a ledge, a walkway) waits for
    /// that part, not the room's floor.
    #[test]
    fn a_placed_flag_is_set_in_its_spots_part() {
        let (m, mut labels) = row();
        let g = Graph::build(&m, &[], graph::step_up(true));
        let part = "[[part]]\nkey = \"b\"\nat = \"3,0,1\"\nwhy = \"fake\"\nevidence = [\"fake\"]\n";
        let flag = |at: &str, extra: &str| {
            format!(
                "{part}[[flag]]\nhash = 0x1a2b3c4d\nname = \"Fake Ledge Lit\"\nat = \"{at}\"\nneeds = \"always\"\nwhy = \"fake\"\n{extra}"
            )
        };
        let rooms = [room(1, &flag("3,0,1", ""))];
        let c = Confirmed::of(&rooms, "fake-temple", |_| true).unwrap();
        c.cut(&g, &mut labels).unwrap();
        c.place_flags(&g, &labels).unwrap();
        c.finish().unwrap();
        assert_eq!(c.flags()[&0x1a2b3c4d].0, node(1, Key(1)));
        let wrong = [room(1, &flag("1,0,1", "part = \"b\"\n"))];
        let c = Confirmed::of(&wrong, "fake-temple", |_| true).unwrap();
        assert!(err(c.place_flags(&g, &labels)).contains("in part a, not b"));
    }
}

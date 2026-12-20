//! The links between a dungeon's rooms as the game draws them: each way
//! the nav graph finds from floor in one room of the floors' masks to
//! floor in another, and each exit from the room its door stands in.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;
use zootr::map::rooms::Lookup;

use crate::derive::rooms::{exit_markers, key_doors, via_of};
use crate::nav::Level;
use crate::nav::climb::Climb;
use crate::nav::graph::{Cross, DROP_MIN, Graph, Hop};
use crate::nav::limits::limits;
use crate::rules::Book;
use crate::rules::rooms::{Via, folder};

/// How far a link's end may stand off its room's painted floor, in m: a
/// doorway, a ladder's top or a crawl's mouth lies on the edge between two
/// rooms, which the masks leave unpainted.
pub const WIDEN: f32 = 1.5;

/// One way from a room to another, at one place: where it leaves and
/// lands, and what it passes by ([`places`]).
#[derive(Clone, Debug, PartialEq)]
pub struct RoomLink {
    pub from: u32,
    pub to: u32,
    pub via: Via,
    /// Where it leaves: on a walk, the edge between the two rooms.
    pub at: [f32; 3],
    /// The floor it leaves from, by its label.
    pub floor: String,
    /// Where it lands.
    pub land: [f32; 3],
    /// The floor it lands on, by its label.
    pub lands: String,
    /// The door, climb, crawl or water it goes by, by hash.
    pub by: Option<u64>,
    /// The way between floors it takes, numbered across the map: one pit,
    /// whichever room around it Link falls from, or one ladder both ways
    /// ([`gates`]). None on one floor.
    pub gate: Option<usize>,
}

impl RoomLink {
    pub fn key(&self) -> Key {
        (self.from, self.to, self.via)
    }
}

/// A link's rooms and kind: what the score compares.
pub type Key = (u32, u32, Via);

/// A map's links between rooms and its exits by room, from the child's
/// level: a dungeon map is read as a child, as derive reads it.
pub struct Links {
    pub links: Vec<RoomLink>,
    /// Each exit's room and where it leads, by map.
    pub exits: Vec<(u32, String)>,
}

/// `map`'s [`Links`], or none for a map with no drawn floors.
pub fn links(romfs: &Romfs, game: &Path, map: &str) -> Result<Option<Links>> {
    let Some(rooms) = Lookup::of(romfs, game, map)? else {
        return Ok(None);
    };
    let mut level = Level::of(romfs, game, map)?;
    level.child = true;
    let level = level.with_floors(romfs, &[])?;
    let graph = level.graph().with_doors(&key_doors(&level.placed));
    let room = face_rooms(&graph, |p| rooms.near(p, WIDEN));
    let mut found: BTreeMap<Key, Vec<RoomLink>> = BTreeMap::new();
    // Jumps and swims are left out for now: without Link's limits and the
    // floor zones, most of them cross walls, bars and doors he can't. They
    // come back once links are redone after those steps (maintainer,
    // 2026-12-17).
    let shown = |c: &Crossing| !matches!(c.via, Via::Jump | Via::Hover | Via::Swim);
    let jump = limits().level_jump();
    for c in crossings(&graph, jump, jump).into_iter().filter(shown) {
        let (Some(from), Some(to)) = (room[c.from], room[c.to]) else {
            continue;
        };
        let link = RoomLink {
            from,
            to,
            via: c.via,
            at: c.leave,
            floor: rooms.heights.at(c.leave[1]),
            land: c.land,
            lands: rooms.heights.at(c.land[1]),
            by: c.by,
            gate: None,
        };
        if from != to {
            found.entry(link.key()).or_default().push(link);
        }
    }
    let placed: Vec<_> = level.placed.iter().collect();
    let exits = (crate::world::exits(romfs)?.into_iter())
        .filter(|e| e.from == map)
        .filter_map(|e| {
            let markers = exit_markers(&placed, e.name.as_deref()?);
            let at = markers
                .into_iter()
                .find_map(|p| rooms.near(p.pose.at, WIDEN))?;
            Some((at, e.to))
        })
        .collect::<BTreeSet<_>>();
    let same = |a: &RoomLink, b: &RoomLink| same_place(&graph, a, b);
    let mut links: Vec<RoomLink> = (found.into_values())
        .flat_map(|ways| places(ways, same))
        .collect();
    gates(&mut links, same);
    let mut links = places(links, |a, b| {
        a.key() == b.key() && a.gate.is_some() && a.gate == b.gate
    });
    links.sort_by_key(RoomLink::key);
    Ok(Some(Links {
        links,
        exits: exits.into_iter().collect(),
    }))
}

/// How far apart, in m, two crossings may lie and still be one place: the
/// edges along one opening, or round one pit's rim.
const PLACE: f32 = 2.0;

/// How far apart, in m, two falls are looked at for one pit.
const PIT: f32 = 15.0;

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// Whether `a` and `b` cross at one place: within [`PLACE`] of each other
/// (or of each other's ends, the same way back), through the same door,
/// climb or crawl, or two drops open air joins over one pit.
fn same_place(graph: &Graph, a: &RoomLink, b: &RoomLink) -> bool {
    let near = |p, q| far(p, q) <= PLACE;
    (a.by.is_some() && a.by == b.by)
        || (near(a.at, b.at) && near(a.land, b.land))
        || (near(a.at, b.land) && near(a.land, b.at))
        || (a.via == Via::Drop
            && b.via == Via::Drop
            && far(a.land, b.land) <= PIT
            && graph.open_between(a.land, b.land, a.at[1].min(b.at[1])))
}

/// `items` in the groups `same` chains: each item joins every group one of
/// its members is the same as.
fn chained<T>(items: Vec<T>, same: impl Fn(&T, &T) -> bool) -> Vec<Vec<T>> {
    let mut left = items;
    let mut out = Vec::new();
    while let Some(first) = left.pop() {
        let mut group = vec![first];
        let mut i = 0;
        while i < group.len() {
            let (join, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|w| same(&group[i], w));
            group.extend(join);
            left = rest;
            i += 1;
        }
        out.push(group);
    }
    out
}

/// `ways` as one link a place they cross, which `same` chains. A drop is
/// placed at its rim's middle, over the pit; any other at its crossing
/// nearest the middle, on the edge between the rooms.
fn places(ways: Vec<RoomLink>, same: impl Fn(&RoomLink, &RoomLink) -> bool) -> Vec<RoomLink> {
    (chained(ways, same).into_iter())
        .map(|place| {
            let mean = |f: fn(&RoomLink) -> [f32; 3]| {
                let n = place.len() as f32;
                (place.iter().map(f)).fold([0.0; 3], |m, p| {
                    [m[0] + p[0] / n, m[1] + p[1] / n, m[2] + p[2] / n]
                })
            };
            let (mid, land) = (mean(|w| w.at), mean(|w| w.land));
            let drop = place[0].via == Via::Drop;
            let mut link = (place.into_iter())
                .min_by(|a, b| far(a.at, mid).total_cmp(&far(b.at, mid)))
                .expect("a place holds a crossing");
            if drop {
                (link.at, link.land) = (mid, land);
            }
            link
        })
        .collect()
}

/// Numbers each way between floors in `links`, as [`RoomLink::gate`]: the
/// links `same` chains share one, numbered from the map's north.
fn gates(links: &mut [RoomLink], same: impl Fn(&RoomLink, &RoomLink) -> bool) {
    let between: Vec<usize> = (0..links.len())
        .filter(|&i| links[i].floor != links[i].lands)
        .collect();
    let mut groups = chained(between, |&a, &b| same(&links[a], &links[b]));
    let north = |g: &Vec<usize>| {
        let z = g
            .iter()
            .map(|&i| links[i].at[2])
            .fold(f32::INFINITY, f32::min);
        (z * 10.0) as i32
    };
    groups.sort_by_key(north);
    for (n, group) in groups.into_iter().enumerate() {
        for i in group {
            links[i].gate = Some(n);
        }
    }
}

/// Each face's room: the one under its middle, else the nearest a walk
/// from it reaches first, in faces crossed. The masks paint only floor the
/// pause map shows: a corridor between two rooms, or a ladder's foot, is
/// floor of the room it walks into.
pub(crate) fn face_rooms(
    graph: &Graph,
    room: impl Fn([f32; 3]) -> Option<u32>,
) -> Vec<Option<u32>> {
    let mut rooms: Vec<Option<u32>> = graph.centers.iter().map(|&c| room(c)).collect();
    spread(graph, &mut rooms);
    rooms
}

/// Gives each face of `graph` with no room in `rooms` the nearest one a
/// walk from it reaches first, in faces crossed.
pub(crate) fn spread(graph: &Graph, rooms: &mut [Option<u32>]) {
    let mut next: VecDeque<usize> = (0..rooms.len()).filter(|&f| rooms[f].is_some()).collect();
    while let Some(f) = next.pop_front() {
        for arc in &graph.arcs[f] {
            if matches!(arc.cross, Cross::Edge(_)) && rooms[arc.to].is_none() {
                rooms[arc.to] = rooms[f];
                next.push_back(arc.to);
            }
        }
    }
}

/// One way across a graph: the faces it leaves and lands on, where it
/// leaves and lands, its kind and what it goes by.
pub(crate) struct Crossing {
    pub from: usize,
    pub to: usize,
    pub leave: [f32; 3],
    pub land: [f32; 3],
    pub via: Via,
    pub by: Option<u64>,
}

impl Crossing {
    /// The face at its higher end: a climb's top.
    pub fn top(&self) -> usize {
        match self.leave[1] <= self.land[1] {
            true => self.to,
            false => self.from,
        }
    }

    /// Whether it's the way ashore at the top of one of `climbs` that
    /// goes down into water: the nav graph joins the top to the shore he
    /// swims to it from, both ends above the climb's middle.
    pub fn ashore(&self, climbs: &[Climb]) -> bool {
        let by = |k: &&Climb| self.by.is_some() && k.hash == self.by;
        let over = |k: &Climb| self.leave[1].min(self.land[1]) > (k.foot[1] + k.top[1]) / 2.0;
        self.via == Via::Climb && climbs.iter().find(by).is_some_and(over)
    }
}

/// Each arc of `graph`, as a way across it.
fn arcs<'a>(graph: &'a Graph) -> impl Iterator<Item = Crossing> + 'a {
    (graph.arcs.iter().enumerate()).flat_map(|(from, arcs)| {
        arcs.iter().map(move |arc| {
            let (leave, land, via, by) = match arc.cross {
                Cross::Edge([a, b]) => {
                    let mid = [
                        (a[0] + b[0]) / 2.0,
                        (a[1] + b[1]) / 2.0,
                        (a[2] + b[2]) / 2.0,
                    ];
                    (mid, mid, Via::Walk, None)
                }
                Cross::Link { via, from: at, to } => {
                    let (via, by) = via_of(via);
                    (at, to, via, by)
                }
            };
            Crossing {
                from,
                to: arc.to,
                leave,
                land,
                via,
                by,
            }
        })
    })
}

/// The climb tops of `graph` a wall stands over, each as its climb's
/// placement and the face at its top: where the walls refuse one of the
/// climb's links ([`Graph::climb_walled`]). A climb has a link from each
/// floor at its foot, the bed and the water's top over it. Its way
/// ashore ([`Crossing::ashore`]) says nothing of its top: that one starts
/// wherever the shore lies.
pub(crate) fn walled_tops(graph: &Graph, climbs: &[Climb]) -> BTreeSet<(u64, usize)> {
    let up = |c: &Crossing| c.via == Via::Climb && !c.ashore(climbs);
    let walled = |c: &Crossing| up(c) && graph.climb_walled(c.leave, c.land);
    let tops = arcs(graph).filter(walled);
    tops.filter_map(|c| Some((c.by?, c.top()))).collect()
}

/// Each way across `graph`: its arcs, each fall deeper than a drop, and
/// each gap and leap by its band ([`band`]): a level gap no wider than
/// `jump` is a jump, and a gap wider or lower, no wider than `hover`, is
/// a hover. Gaps are looked for out to `hover` too.
pub(crate) fn crossings(graph: &Graph, jump: f32, hover: f32) -> Vec<Crossing> {
    let hop = |via: Via| {
        move |h: Hop| Crossing {
            from: h.from,
            to: h.to,
            leave: h.leave,
            land: h.land,
            via,
            by: None,
        }
    };
    // A climb whose top a wall stands over leads nowhere: the blocks in
    // the Well's moat wall rise under the rooms' walls as under its banks.
    let topped = |c: &Crossing| c.via != Via::Climb || !graph.climb_walled(c.leave, c.land);
    let arcs = arcs(graph).filter(topped);
    let open = |h: &Hop| !graph.risen(h.leave, h.land) && !graph.jump_walled(h.leave, h.land);
    let near: Vec<Hop> = graph.gaps_to(jump).into_iter().filter(open).collect();
    // Floor under the whole of a gap is floor the mesh left out, and he
    // walks it: the seam under a fake wall, a low ledge's foot. A jump
    // has air under it, through a fake wall or not.
    let stepped = |h: &Hop| graph.stepped(h.leave, h.land);
    // The gaps past a jump's reach, each between faces no nearer gap
    // joins: no walk, since a seam that wide is no floor left out.
    let joined: HashSet<(usize, usize)> = near.iter().map(|h| (h.from, h.to)).collect();
    let far = (hover > jump)
        .then(|| graph.gaps_to(hover))
        .unwrap_or_default();
    let far =
        (far.into_iter()).filter(|h| !joined.contains(&(h.from, h.to)) && open(h) && !stepped(h));
    let level = (near.into_iter()).filter_map(|h| match stepped(&h) {
        true => Some(hop(Via::Walk)(h)),
        false => band(&h, jump, hover).map(|via| hop(via)(h)),
    });
    let far = far.filter_map(|h| band(&h, jump, hover).map(|via| hop(via)(h)));
    // Every leap lands lower than level: a hover, as wide as one goes.
    let leaps = (graph.leaps().into_iter()).filter(|h| width(h) <= hover);
    arcs.chain(graph.falls().into_iter().map(hop(Via::Drop)))
        .chain(level)
        .chain(far)
        .chain(leaps.map(hop(Via::Hover)))
        .collect()
}

/// A gap's band (shippable logic spec, "The moves the engine trusts"): a
/// jump where it lands level, within [`DROP_MIN`] over or under its edge,
/// and is no wider than `jump`; a hover where it lands level or lower and
/// is no wider than `hover`; none where it lands higher, or is wider.
fn band(h: &Hop, jump: f32, hover: f32) -> Option<Via> {
    let rise = h.land[1] - h.leave[1];
    let wide = width(h);
    match () {
        _ if rise > DROP_MIN || wide > hover => None,
        _ if rise >= -DROP_MIN && wide <= jump => Some(Via::Jump),
        _ => Some(Via::Hover),
    }
}

/// How wide a hop is: flat, from where it leaves to where it lands.
fn width(h: &Hop) -> f32 {
    (h.land[0] - h.leave[0]).hypot(h.land[2] - h.leave[2])
}

/// The links of yours (each room's `links.toml`) between two rooms of
/// `map`'s place, but those that say `never`: what derive must find. A
/// link between two spots takes each spot's room from `room`.
pub fn settled(book: &Book, map: &str, room: impl Fn([f32; 3]) -> Option<u32>) -> BTreeSet<Key> {
    let place = folder(map);
    let mine = |path: &str, needs: &str| path.ends_with("/links.toml") && needs != "never";
    let rooms = || book.rooms.iter().filter(|r| r.folder == place);
    let links = rooms().flat_map(|r| {
        (r.file.link.iter())
            .filter(|l| mine(&l.origin.path, &l.needs))
            .map(|l| (r.file.room, l.to, l.via))
    });
    let spots = rooms().flat_map(|r| {
        (r.spots.link.iter())
            .filter(|l| mine(&l.origin.path, &l.needs))
            .filter_map(|l| Some((room(l.from.0)?, room(l.to.0)?, l.via)))
    });
    links
        .chain(spots)
        .filter(|(from, to, _)| from != to)
        .collect()
}

/// How a map's links compare with the settled ones.
#[derive(Debug, Default, PartialEq)]
pub struct Score {
    /// Settled links found.
    pub found: Vec<Key>,
    /// Settled links not found.
    pub missing: Vec<Key>,
    /// Links found that nothing settles.
    pub extra: Vec<Key>,
}

/// `links` against `settled`.
pub fn score(links: &[RoomLink], settled: &BTreeSet<Key>) -> Score {
    let keys: BTreeSet<Key> = links.iter().map(RoomLink::key).collect();
    Score {
        found: settled.intersection(&keys).copied().collect(),
        missing: settled.difference(&keys).copied().collect(),
        extra: keys.difference(settled).copied().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(from: u32, to: u32, via: Via) -> RoomLink {
        RoomLink {
            from,
            to,
            via,
            at: [0.0; 3],
            floor: "1F".into(),
            land: [0.0; 3],
            lands: "1F".into(),
            by: None,
            gate: None,
        }
    }

    #[test]
    fn the_score_splits_found_missing_and_extra() {
        let settled = BTreeSet::from([(1, 2, Via::Crawl), (1, 9, Via::Drop)]);
        let links = [link(1, 2, Via::Crawl), link(2, 1, Via::Crawl)];
        assert_eq!(
            score(&links, &settled),
            Score {
                found: vec![(1, 2, Via::Crawl)],
                missing: vec![(1, 9, Via::Drop)],
                extra: vec![(2, 1, Via::Crawl)],
            }
        );
    }

    /// The well's links against its settled ones. One stays missing: the
    /// climb its file takes into the west inner room tops out in the hall
    /// on the game's mask (the walk on from it, over the invisible path,
    /// is found).
    #[test]
    fn the_wells_links_match_its_settled_ones() {
        use crate::known::map::BOTTOM_OF_THE_WELL;
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = BOTTOM_OF_THE_WELL.get();
        let found = links(&romfs, game, map).unwrap().unwrap();
        let rooms = Lookup::of(&romfs, game, map).unwrap().unwrap();
        let settled = settled(&Book::load().unwrap(), map, |p| rooms.near(p, WIDEN));
        let score = score(&found.links, &settled);
        assert_eq!(score.found.len(), 8, "{score:?}");
        assert_eq!(score.missing, [(1, 5, Via::Climb)]);
        let exits: BTreeSet<u32> = found.exits.iter().map(|(room, _)| *room).collect();
        assert_eq!(exits, BTreeSet::from([0]));
        // B1's pits into the basement, each one link a room around it (the
        // Fire Keese room's three lens floors and the funnel by the Compass
        // Chest among them), none a fall into a wall's inside, and the Dead
        // Hand's ladder and pit one way both ways.
        let gates = |pick: fn(&RoomLink) -> bool| -> BTreeMap<usize, Vec<Key>> {
            (found.links.iter().filter(|l| pick(l))).fold(BTreeMap::new(), |mut m, l| {
                m.entry(l.gate.unwrap())
                    .or_insert_with(Vec::new)
                    .push(l.key());
                m
            })
        };
        let pits = gates(|l| l.via == Via::Drop && l.to == 9);
        let leaves: BTreeMap<usize, Vec<(u32, String, [i32; 3])>> = (found.links.iter())
            .filter(|l| l.via == Via::Drop && l.to == 9)
            .fold(BTreeMap::new(), |mut m, l| {
                let at = l.at.map(|v| v.round() as i32);
                m.entry(l.gate.unwrap())
                    .or_default()
                    .push((l.from, l.floor.clone(), at));
                m
            });
        assert_eq!(pits.len(), 10, "{leaves:?}");
        assert!(
            pits.values()
                .all(|ks| ks.len() == BTreeSet::from_iter(ks).len())
        );
        let dead_hand = gates(|l| [l.from, l.to] == [2, 8] || [l.from, l.to] == [8, 2]);
        assert_eq!(dead_hand.len(), 1, "{dead_hand:?}");
    }
}

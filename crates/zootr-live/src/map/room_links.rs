//! The links between a dungeon's rooms as the game draws them: each way
//! the nav graph finds from floor in one room of the floors' masks to
//! floor in another, and each exit from the room its door stands in.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;
use zootr::map::rooms::Lookup;

use crate::derive::rooms::{exit_markers, key_doors, via_of};
use crate::nav::Level;
use crate::nav::graph::{Cross, Graph, Hop};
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
    for c in crossings(&graph) {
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
    Ok(Some(Links {
        links: found.into_values().flat_map(places).collect(),
        exits: exits.into_iter().collect(),
    }))
}

/// How far apart, in m, two crossings of one kind between the same two
/// rooms may lie and still be one place: the edges along one opening, or
/// round one pit's rim.
const PLACE: f32 = 2.0;

/// `ways`, one rooms and kind's crossings, as one link a place they
/// cross: crossings chained no further than [`PLACE`] apart. A drop is
/// placed at its rim's middle, over the pit; any other at its crossing
/// nearest the middle, on the edge between the rooms.
fn places(ways: Vec<RoomLink>) -> Vec<RoomLink> {
    let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>();
    let mut left = ways;
    let mut out = Vec::new();
    while let Some(first) = left.pop() {
        let mut place = vec![first];
        let mut i = 0;
        while i < place.len() {
            let at = place[i].at;
            let (near, rest): (Vec<_>, Vec<_>) = left
                .into_iter()
                .partition(|w| far(w.at, at) <= PLACE * PLACE);
            place.extend(near);
            left = rest;
            i += 1;
        }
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
        out.push(link);
    }
    out
}

/// Each face's room: the one under its middle, else the nearest a walk
/// from it reaches first, in faces crossed. The masks paint only floor the
/// pause map shows: a corridor between two rooms, or a ladder's foot, is
/// floor of the room it walks into.
fn face_rooms(graph: &Graph, room: impl Fn([f32; 3]) -> Option<u32>) -> Vec<Option<u32>> {
    let mut rooms: Vec<Option<u32>> = graph.centers.iter().map(|&c| room(c)).collect();
    let mut next: VecDeque<usize> = (0..rooms.len()).filter(|&f| rooms[f].is_some()).collect();
    while let Some(f) = next.pop_front() {
        for arc in &graph.arcs[f] {
            if matches!(arc.cross, Cross::Edge(_)) && rooms[arc.to].is_none() {
                rooms[arc.to] = rooms[f];
                next.push_back(arc.to);
            }
        }
    }
    rooms
}

/// One way across a graph: the faces it leaves and lands on, where it
/// leaves and lands, its kind and what it goes by.
struct Crossing {
    from: usize,
    to: usize,
    leave: [f32; 3],
    land: [f32; 3],
    via: Via,
    by: Option<u64>,
}

/// Each way across `graph`: its arcs, each fall deeper than a drop, and
/// each level jump and leap.
fn crossings(graph: &Graph) -> Vec<Crossing> {
    let arcs = (graph.arcs.iter().enumerate()).flat_map(|(from, arcs)| {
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
    });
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
    let open = |h: &Hop| !graph.risen(h.leave, h.land);
    let gaps = graph.gaps(limits().level_jump()).into_iter().filter(open);
    arcs.chain(graph.falls().into_iter().map(hop(Via::Drop)))
        .chain(gaps.chain(graph.leaps()).map(hop(Via::Jump)))
        .collect()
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

    /// The well's links against its settled ones. Two stay missing: the
    /// climb its file takes into the west inner room tops out in the hall
    /// on the game's mask (the walk on from it, over the invisible path,
    /// is found), and the drop off the scrub room's balcony, whose edges
    /// the collision walls in as it walls in today's derive.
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
        assert_eq!(score.missing, [(1, 5, Via::Climb), (11, 8, Via::Drop)]);
        let exits: BTreeSet<u32> = found.exits.iter().map(|(room, _)| *room).collect();
        assert_eq!(exits, BTreeSet::from([0]));
    }
}

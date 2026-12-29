//! The checks Link brings to him with the Boomerang or a hookshot, and the
//! zones he does it from: each pickup within a weapon's reach of a zone's
//! floor, in sight of his hand.

use std::collections::BTreeSet;

use anyhow::Result;
use oot_api::Ability;
use ounce_formats::par_map;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use zootr_edits::pickups::{FREESTANDING, Kind, LOOSE, LOOSE_KEYS, SILVER, SKULLTULAS};
use zootr_game::checks::ItemCheck;
use zootr_game::known::MapName;
use zootr_logic::damage::kills::fetches;
use zootr_logic::rules::Book;
use zootr_seed::map::shown::State;

use super::super::Ground;
use super::{Pieces, Place, faces_of, mains};
use crate::derive::rooms::area_floor;
use crate::derive::rooms::beans::checks_in;
use crate::derive::rooms::reach::REACH_MAX;
use crate::nav::graph::{Cross, Graph, HAND};
use crate::nav::limits::limits;

/// The pickups that come back on a hook or the Boomerang. A gold skulltula's
/// token does once it's beaten, by the same throw.
const COME_BACK: [&Kind; 5] = [&FREESTANDING, &LOOSE, &LOOSE_KEYS, &SILVER, &SKULLTULAS];

/// Whether check `c` lies in the open and comes back on a hook or the
/// Boomerang.
pub fn comes_back(c: &ItemCheck) -> bool {
    COME_BACK.iter().any(|k| k.holds(c))
}

/// What he aims at of a pickup whose root is at `root`.
pub fn aimed([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, y + MIDDLE, z]
}

/// How high over a pickup's root its middle is, in m: what he aims at.
const MIDDLE: f32 = 0.35;

/// How far apart the spots he's tried at are, in m.
const APART: f32 = 0.5;

/// A check brought to Link from a zone.
#[derive(Clone, Debug, PartialEq)]
pub struct Fetch {
    /// Its placement, and its name.
    pub hash: u64,
    pub name: String,
    pub at: [f32; 3],
    /// The zone he stands in, by its place among the ones searched.
    pub from: usize,
    /// The nearest spot there that does, and how far his hand is from it.
    pub stand: [f32; 3],
    pub far: f32,
    /// The weapons that get that far.
    pub with: Vec<Ability>,
}

impl Fetch {
    /// Its rule: either weapon that gets this far, or the Longshot alone.
    pub fn needs(&self) -> &'static str {
        match self.with.contains(&Ability::Hookshot) {
            true => Ability::Fetch.word(),
            false => Ability::Longshot.word(),
        }
    }
}

/// The weapons that bring back what's `d` m from Link's hand.
fn with(d: f32) -> Vec<Ability> {
    let mut all = limits().reaching(d);
    all.retain(|w| fetches(w.word()));
    all
}

impl Ground {
    /// The checks of `every` on `map` Link fetches, from each of `places` he
    /// can from.
    pub fn fetches(
        &self,
        romfs: &Romfs,
        map: &MapName,
        (book, places): (&Book, &[Place]),
        every: &[ItemCheck],
        state: &(impl State + Sync),
    ) -> Result<Vec<Fetch>> {
        let every: Vec<ItemCheck> = (every.iter()).filter(|c| comes_back(c)).cloned().collect();
        let floor = area_floor(romfs, map, book)?;
        let graph = floor.level.graph();
        let first = floor.level.floors.unwrap_or(usize::MAX);
        let (own, of) = faces_of(&graph, places, first);
        // The rim of another zone's rock lies under a river's outline as often
        // as not: he stands on the zone's own floor.
        let mut pieces = Pieces::new(of.len());
        for (f, arcs) in graph.arcs.iter().enumerate() {
            let walks = arcs.iter().filter(|a| matches!(a.cross, Cross::Edge(_)));
            (walks.filter(|a| of[a.to] == of[f])).for_each(|a| pieces.join(f, a.to));
        }
        let piece: Vec<usize> = (0..of.len()).map(|f| pieces.of(f)).collect();
        let mut deep = self.swum(&graph, &of, floor.level.child, state);
        (deep.iter_mut().zip(&graph.centers)).for_each(|(deep, &c)| *deep |= graph.deep(c));
        let on_top = (&deep[..], &vec![false; of.len()][..], false);
        let main: Vec<BTreeSet<usize>> = (places.iter().enumerate())
            .map(|(i, p)| mains(&graph, &own, &piece, on_top, i, p, first))
            .map(|faces| faces.into_iter().map(|f| piece[f]).collect())
            .collect();
        // Each zone's floor he may stand on, with how far round its middle it
        // runs.
        let mut floors: Vec<Vec<(usize, f32)>> = vec![vec![]; places.len()];
        for (f, &c) in graph.centers.iter().enumerate() {
            if let Some(p) = of[f].filter(|p| !deep[f] && main[*p].contains(&piece[f])) {
                floors[p].push((f, wide(&graph, f, c)));
            }
        }
        let checks = checks_in(&floor.map, &every);
        let found = par_map(&checks, |(hash, name, root)| {
            let at = aimed(*root);
            // A shot from above stops at the water.
            if graph.sunk(at) || !self.over(at, state).is_empty() {
                return vec![];
            }
            (floors.iter().enumerate())
                .filter_map(|(from, floor)| Some((from, nearest(&graph, floor, at)?)))
                .map(|(from, (stand, far))| Fetch {
                    hash: *hash,
                    name: name.clone(),
                    at: *root,
                    from,
                    stand,
                    far,
                    with: with(far),
                })
                .collect()
        });
        Ok(found.into_iter().flatten().collect())
    }
}

/// How far round its middle `c` face `f` of `graph` runs, in m.
fn wide(graph: &Graph, f: usize, c: [f32; 3]) -> f32 {
    let corners = graph.mesh.ring(f).iter().map(|e| graph.mesh.vertices[e.a]);
    corners.map(|q| dist(q, c)).fold(0.0, f32::max)
}

/// The nearest spot on `floor`, faces of `graph` with how wide each is, that
/// what's at `at` is brought back to, and how far his hand is from it.
fn nearest(graph: &Graph, floor: &[(usize, f32)], at: [f32; 3]) -> Option<([f32; 3], f32)> {
    let far = |[x, y, z]: [f32; 3]| dist([x, y + HAND, z], at);
    let near = (floor.iter()).filter(|(f, wide)| far(graph.centers[*f]) - wide <= REACH_MAX);
    let mut spots: Vec<([f32; 3], f32)> = (near.flat_map(|(f, _)| spots(graph, *f)))
        .map(|q| (q, far(q)))
        .filter(|(_, d)| !with(*d).is_empty())
        .collect();
    spots.sort_by(|a, b| a.1.total_cmp(&b.1));
    spots.into_iter().find(|(q, _)| graph.sees(*q, at))
}

/// The spots of face `f` of `graph` he's tried at: its middle, and one each
/// [`APART`] m over it.
fn spots(graph: &Graph, f: usize) -> Vec<[f32; 3]> {
    let corners: Vec<[f32; 3]> = (graph.mesh.ring(f).iter())
        .map(|e| graph.mesh.vertices[e.a])
        .collect();
    let span = |i: usize| {
        let all = corners.iter().map(|q| q[i]);
        let low = all.clone().fold(f32::MAX, f32::min);
        let steps = ((all.fold(f32::MIN, f32::max) - low) / APART) as usize;
        (0..=steps).map(move |n| low + n as f32 * APART)
    };
    let over = span(0).flat_map(|x| span(2).map(move |z| (x, z)));
    (over.filter_map(|(x, z)| Some([x, graph.mesh.height_on(f, x, z)?, z])))
        .chain([graph.centers[f]])
        .collect()
}

#[cfg(test)]
mod tests {
    use oot_api::Check;
    use zootr_game::known::map;
    use zootr_seed::map::shown::Shown;

    use super::*;
    use crate::derive::rooms::beans::every_check;
    use crate::nav::bounds::rooms_on;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;
    use crate::nav::mesh::{Wall, Walls};

    /// A floor 2 m wide, and what's `x` m along from its edge and as high as
    /// his hand: near enough for either weapon, for the Longshot alone, too
    /// far for both, and behind a wall.
    #[test]
    fn a_pickup_comes_back_from_the_nearest_spot_that_sees_it() {
        let m = mesh(&[quad(-2.0, 0.0, 0.0, 2.0, 0.0)]);
        let floor = |g: &Graph| vec![(0, wide(g, 0, g.centers[0]))];
        let open = Graph::build(&m, &[], step_up());
        let from = |g: &Graph, x: f32| nearest(g, &floor(g), [x, HAND, 1.0]);
        let (stand, far) = from(&open, 6.0).unwrap();
        assert!(stand[0].abs() < 0.01 && (far - 6.0).abs() < 0.01, "{far}");
        assert_eq!(with(far), [Ability::Boomerang, Ability::Hookshot]);
        assert_eq!(with(from(&open, 14.0).unwrap().1), [Ability::Longshot]);
        assert_eq!(from(&open, 18.0), None);
        let (p, q, r, t) = (
            [3.0, -1.0, -20.0],
            [3.0, 9.0, -20.0],
            [3.0, 9.0, 20.0],
            [3.0, -1.0, 20.0],
        );
        let wall = Walls::solid_only(vec![Wall::new("FakeWall", vec![[p, q, r], [p, r, t]])]);
        let shut = Graph::build(&m, &[], step_up()).with_walls(&wall);
        assert_eq!(from(&shut, 6.0), None);
    }

    /// The lone platform by Zora's Domain, played on 2026-12-28: the
    /// Longshot brings its Piece of Heart to Zora Loop, and nothing does to
    /// the river under it.
    #[test]
    fn the_near_domain_heart_comes_back_to_zora_loop() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let river = map::ZORA_RIVER_CHILD;
        let book = Book::load().unwrap();
        let (names, places): (Vec<_>, Vec<_>) = (rooms_on(&book, river).iter())
            .flat_map(|r| r.file.part.iter().map(move |p| (r, p)))
            .filter_map(|(r, p)| {
                let name = r.file.part_names().get(&p.key)?.to_string();
                Some((name, Place::of(&r.file, p)?))
            })
            .unzip();
        let mut every = every_check(&romfs).unwrap();
        every.retain(|c| c.hash == Check::ZRNearDomainFreestandingPoH.hash());
        let ground = Ground::of(&romfs, river, None).unwrap();
        let state = Shown::new_file(true);
        let found = ground
            .fetches(&romfs, river, (&book, &places), &every, &state)
            .unwrap();
        let from: Vec<(&str, &str)> = (found.iter())
            .map(|f| (&*names[f.from], f.needs()))
            .collect();
        assert!(from.contains(&("Zora Loop", "longshot")), "{from:?}");
        assert!(
            !from.iter().any(|(name, _)| name.contains("River")),
            "{from:?}"
        );
    }
}

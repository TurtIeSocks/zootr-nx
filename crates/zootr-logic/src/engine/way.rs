//! A check's way for the check panel: from the start, or inside the
//! check's area from its ways in, the fewest steps Link can't pass yet,
//! then the fewest steps.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use zootr_game::world::Era;

use super::*;

/// A step Link can't pass yet weighs this many he can.
const LACKING: u32 = 1000;

/// A way in Link doesn't reach yet weighs this many steps he can: more
/// than any way from one he does, whose steps then say what he lacks
/// (Dodongo's Cavern's way out lands past the trail's boulder).
const UNREACHED: u32 = LACKING * LACKING;

impl Graph {
    /// The way to the check `hash` for Link holding `have`: its location's
    /// index and the edges to it in order. The way with the fewest steps
    /// he can't pass yet wins, then the shortest. `None` when nothing could
    /// ever open one.
    pub fn way(&self, have: &Have, hash: u64) -> Option<(usize, Vec<usize>)> {
        self.to_check(have, hash, &[(self.start, 0)], &|_| true)
    }

    /// [`Graph::way`] inside the places `inside` keeps (the check's area),
    /// from each of its ways in: the places an edge from outside it or a
    /// warp lands at, and the start when it's inside. A way in Link
    /// doesn't reach (`seen`) weighs more than any way from one he does.
    /// Only edges with both ends inside count, so no warp is ever a step.
    /// It never starts at or crosses a place Link can't ever reach (`ever`).
    pub fn way_in(
        &self,
        have: &Have,
        hash: u64,
        inside: &dyn Fn(usize) -> bool,
        seen: &[bool],
        ever: &[bool],
    ) -> Option<(usize, Vec<usize>)> {
        let within = |e: &Edge| e.from.is_some_and(inside) && inside(e.to) && ever[e.to];
        self.to_check(have, hash, &self.doors(inside, seen, ever), &within)
    }

    /// [`Graph::way_in`] to the source `source` (a flag's, or an item's)
    /// instead of a check: the edges to whichever of its places is
    /// cheapest. `None` when nothing could ever open one.
    pub fn way_to_source(
        &self,
        have: &Have,
        source: usize,
        inside: &dyn Fn(usize) -> bool,
        seen: &[bool],
        ever: &[bool],
    ) -> Option<Vec<usize>> {
        let s = &self.sources[source];
        let targets: Vec<(usize, &Need)> = s.places.iter().map(|&p| (p, &s.need)).collect();
        let within = |e: &Edge| e.from.is_some_and(inside) && inside(e.to) && ever[e.to];
        (self.search(have, &targets, &self.doors(inside, seen, ever), &within))
            .map(|(_, edges)| edges)
    }

    /// The ways into the places `inside` keeps: the places an edge from
    /// outside or a warp lands at, and the start when it's inside, each
    /// with what starting there costs. A way in Link doesn't reach (`seen`)
    /// weighs more than any way from one he does.
    fn doors(
        &self,
        inside: &dyn Fn(usize) -> bool,
        seen: &[bool],
        ever: &[bool],
    ) -> Vec<(usize, u32)> {
        let mut doors: Vec<usize> = (self.edges.iter())
            .filter(|e| inside(e.to) && e.from.is_none_or(|f| !inside(f)))
            .map(|e| e.to)
            .chain(Some(self.start).filter(|&s| inside(s)))
            .filter(|&p| ever[p])
            .collect();
        doors.sort_unstable();
        doors.dedup();
        (doors.into_iter())
            .map(|p| (p, if seen[p] { 0 } else { UNREACHED }))
            .collect()
    }

    /// [`Graph::search`] for the check `hash`: its location's index and
    /// the edges to it.
    fn to_check(
        &self,
        have: &Have,
        hash: u64,
        from: &[(usize, u32)],
        takes: &dyn Fn(&Edge) -> bool,
    ) -> Option<(usize, Vec<usize>)> {
        let at: Vec<usize> = (self.locations.iter().enumerate())
            .filter(|(_, l)| l.hash == hash)
            .map(|(i, _)| i)
            .collect();
        let targets: Vec<(usize, &Need)> = (at.iter())
            .map(|&i| (self.locations[i].place, &self.locations[i].need))
            .collect();
        (self.search(have, &targets, from, takes)).map(|(t, edges)| (at[t], edges))
    }

    /// The cheapest way to one of `targets` (a place and what's asked
    /// there) from the places `from`, each with its cost to start at,
    /// taking only the edges `takes` keeps: the target's index and the
    /// edges to it.
    fn search(
        &self,
        have: &Have,
        targets: &[(usize, &Need)],
        from: &[(usize, u32)],
        takes: &dyn Fn(&Edge) -> bool,
    ) -> Option<(usize, Vec<usize>)> {
        let weight = |need: &Need, era: Era| match need.met(have, era) {
            true => Some(1),
            false => need.ever(era).then_some(LACKING),
        };
        let mut out: Vec<Vec<usize>> = vec![Vec::new(); self.places.len()];
        let mut warps: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        for (i, e) in self.edges.iter().enumerate().filter(|(_, e)| takes(e)) {
            match e.from {
                Some(from) => out[from].push(i),
                None => warps[self.places[e.to].1 as usize].push(i),
            }
        }
        let mut cost = vec![u32::MAX; self.places.len()];
        let mut via: Vec<Option<usize>> = vec![None; self.places.len()];
        let mut todo = BinaryHeap::new();
        for &(p, c) in from {
            if c < cost[p] {
                cost[p] = c;
                todo.push(Reverse((c, p)));
            }
        }
        while let Some(Reverse((c, p))) = todo.pop() {
            if c > cost[p] {
                continue;
            }
            let era = self.places[p].1 as usize;
            for &i in out[p].iter().chain(&warps[era]) {
                let e = &self.edges[i];
                let Some(w) = weight(&e.need, self.places[p].1) else {
                    continue;
                };
                if c + w < cost[e.to] {
                    cost[e.to] = c + w;
                    via[e.to] = Some(i);
                    todo.push(Reverse((c + w, e.to)));
                }
            }
        }
        let (target, _) = (targets.iter().enumerate())
            .filter(|(_, (p, _))| cost[*p] < u32::MAX)
            .filter_map(|(i, &(p, need))| Some((i, cost[p] + weight(need, self.places[p].1)?)))
            .min_by_key(|(_, c)| *c)?;
        let mut place = targets[target].0;
        let mut edges = Vec::new();
        while let Some(i) = via[place] {
            edges.push(i);
            // A warp leaves from wherever Link stood: the way before it is
            // the one to the place it was taken from, which it doesn't keep.
            match self.edges[i].from {
                Some(from) if from != place => place = from,
                _ => break,
            }
        }
        edges.reverse();
        Some((target, edges))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::fixture::*;

    /// Four places in a row, a check at the last, and a shortcut from the
    /// first to the last that needs an item.
    fn world() -> Graph {
        let places = (0..4)
            .map(|i| (format!("FakeMap#{i:02}"), Era::Child))
            .collect();
        Graph {
            places,
            edges: vec![
                edge(0, 1, Need::Always),
                edge(1, 2, Need::Always),
                edge(2, 3, Need::Always),
                edge(0, 3, item(A)),
            ],
            locations: vec![Location {
                hash: 1,
                place: 3,
                need: Need::Always,
                words: None,
                more: None,
                also: vec![],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_way_link_can_walk_beats_a_shorter_one_he_cant() {
        let world = world();
        assert_eq!(world.way(&Have::default(), 1), Some((0, vec![0, 1, 2])));
        let mut have = Have::default();
        have.add(A);
        assert_eq!(
            world.way(&have, 1),
            Some((0, vec![3])),
            "the shortcut, once open"
        );
    }

    /// The last two places as the check's area.
    fn area(p: usize) -> bool {
        p >= 2
    }

    #[test]
    fn a_way_in_an_area_starts_at_a_door_link_reaches_and_stays_inside() {
        let world = world();
        // The shortcut's door at 3 is one he doesn't reach yet.
        let seen = [true, true, true, false];
        assert_eq!(
            world.way_in(&Have::default(), 1, &area, &seen, &[true; 4]),
            Some((0, vec![2])),
            "from the door at 2, not the start"
        );
        assert_eq!(
            world.way_in(&Have::default(), 1, &area, &[true; 4], &[true; 4]),
            Some((0, vec![])),
            "the shortcut's door, once he reaches it"
        );
    }

    #[test]
    fn a_way_link_lacks_an_item_for_beats_a_door_he_doesnt_reach() {
        let mut world = world();
        world.edges[2].need = item(A);
        let seen = [true, true, true, false];
        assert_eq!(
            world.way_in(&Have::default(), 1, &area, &seen, &[true; 4]),
            Some((0, vec![2])),
            "the step that says what he lacks, not the door past it"
        );
    }

    #[test]
    fn a_warp_into_an_area_is_a_door_never_a_step() {
        let mut world = world();
        world.edges[2].need = item(A);
        world.edges.push(Edge {
            from: None,
            to: 3,
            need: Need::Always,
            words: None,
        });
        let way = world.way_in(&Have::default(), 1, &area, &[true; 4], &[true; 4]);
        assert_eq!(way, Some((0, vec![])), "it lands at the check");
    }

    /// The basement of the Forest Temple was once told by the child's copy
    /// of its rooms, past a door only the adult opens.
    #[test]
    fn a_way_in_an_area_keeps_to_places_link_can_reach() {
        let mut world = world();
        // The check's copy in the shut room, and a way on from there.
        world.places.push(("FakeShut".into(), Era::Child));
        world.edges[2].need = item(A);
        world.edges.push(edge(0, 4, Need::Flag(FLAG.into())));
        world.edges.push(edge(4, 3, Need::Always));
        world.locations.push(at(1, 4, Need::Always));
        let seen = [true, true, true, false, false];
        let way = |ever| world.way_in(&Have::default(), 1, &area, &seen, ever);
        assert_eq!(way(&[true, true, true, true, false]), Some((0, vec![2])));
        assert_eq!(way(&[true, true, false, false, true]), Some((1, vec![])));
    }

    /// An edge asks its need of Link as he stands where it starts.
    #[test]
    fn an_edge_across_eras_is_weighed_where_it_starts() {
        let mut world = world();
        world.places.push(("FakeMap_Adult".into(), Era::Adult));
        world.edges.push(edge(0, 4, Need::Era(Era::Child)));
        world.locations[0].place = 4;
        assert_eq!(world.way(&Have::default(), 1), Some((0, vec![4])));
    }

    #[test]
    fn a_check_nothing_opens_has_no_way() {
        let mut world = world();
        world.locations[0].need = Need::Never;
        assert_eq!(world.way(&Have::default(), 1), None);
    }
}

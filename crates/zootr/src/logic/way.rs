//! A check's way for the check panel: from the start, the fewest warps Link
//! can't play yet, then the fewest steps he can't pass yet, then the fewest
//! steps.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::*;

/// A step Link can't pass yet weighs this many he can.
const LACKING: u32 = 1000;

/// A warp Link can't play yet weighs this many he can: more than any
/// walking way's lacking steps, so it's the last resort.
const LACKING_WARP: u32 = LACKING * LACKING;

impl World {
    /// The way to the check `hash` for Link holding `have`: its location's
    /// index and the edges to it in order. The way with the fewest warps
    /// he can't play yet wins, then the fewest steps he can't pass yet,
    /// then the shortest. `None` when nothing could ever open one.
    pub fn way(&self, have: &Have, hash: u64) -> Option<(usize, Vec<usize>)> {
        let weight = |need: &Need, era: Era, lacking: u32| match need.met(have, era) {
            true => Some(1),
            false => need.ever(era).then_some(lacking),
        };
        let mut out: Vec<Vec<usize>> = vec![Vec::new(); self.places.len()];
        let mut warps: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        for (i, e) in self.edges.iter().enumerate() {
            match e.from {
                Some(from) => out[from].push(i),
                None => warps[self.places[e.to].1 as usize].push(i),
            }
        }
        let mut cost = vec![u32::MAX; self.places.len()];
        let mut via: Vec<Option<usize>> = vec![None; self.places.len()];
        let mut todo = BinaryHeap::from([Reverse((0, self.start))]);
        cost[self.start] = 0;
        while let Some(Reverse((c, p))) = todo.pop() {
            if c > cost[p] {
                continue;
            }
            let era = self.places[p].1 as usize;
            for &i in out[p].iter().chain(&warps[era]) {
                let e = &self.edges[i];
                let lacking = match e.from {
                    Some(_) => LACKING,
                    None => LACKING_WARP,
                };
                let Some(w) = weight(&e.need, self.places[e.to].1, lacking) else {
                    continue;
                };
                if c + w < cost[e.to] {
                    cost[e.to] = c + w;
                    via[e.to] = Some(i);
                    todo.push(Reverse((c + w, e.to)));
                }
            }
        }
        let (loc, _) = (self.locations.iter().enumerate())
            .filter(|(_, l)| l.hash == hash && cost[l.place] < u32::MAX)
            .filter_map(|(i, l)| {
                let era = self.places[l.place].1;
                Some((i, cost[l.place] + weight(&l.need, era, LACKING)?))
            })
            .min_by_key(|(_, c)| *c)?;
        let mut place = self.locations[loc].place;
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
        Some((loc, edges))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "Item_FakeA";

    fn item(a: &str) -> Need {
        Need::Items {
            actors: vec![a.into()],
            count: 1,
        }
    }

    fn edge(from: usize, to: usize, need: Need) -> Edge {
        Edge {
            from: Some(from),
            to,
            need,
            words: None,
        }
    }

    /// Four places in a row, a check at the last, and a shortcut from the
    /// first to the last that needs an item.
    fn world() -> World {
        let places = (0..4)
            .map(|i| (format!("FakeMap#{i:02}"), Era::Child))
            .collect();
        World {
            places,
            edges: vec![
                edge(0, 1, Need::Always),
                edge(1, 2, Need::Always),
                edge(2, 3, Need::Always),
                edge(0, 3, item(A)),
            ],
            vias: vec![],
            moved: HashSet::new(),
            starts: Default::default(),
            locations: vec![Location {
                hash: 1,
                place: 3,
                need: Need::Always,
            }],
            sources: vec![],
            obstacles: BTreeMap::new(),
            goal: vec![],
            start: 0,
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

    /// [`world`] with two steps on foot that need an item, and in place of
    /// the shortcut a warp to the check that needs one.
    fn warp_world() -> World {
        let mut world = world();
        world.edges[0].need = item("Item_FakeB");
        world.edges[2].need = item("Item_FakeC");
        world.edges[3] = Edge {
            from: None,
            to: 3,
            need: item(A),
            words: None,
        };
        world
    }

    #[test]
    fn a_warp_link_cant_play_is_the_last_resort() {
        let mut world = warp_world();
        assert_eq!(
            world.way(&Have::default(), 1),
            Some((0, vec![0, 1, 2])),
            "two lacking steps on foot over one lacking warp"
        );
        world.edges[2].need = Need::Never;
        assert_eq!(
            world.way(&Have::default(), 1),
            Some((0, vec![3])),
            "the warp, once no walking way is left"
        );
    }

    #[test]
    fn a_warp_link_can_play_is_one_step() {
        let mut have = Have::default();
        have.add(A);
        assert_eq!(warp_world().way(&have, 1), Some((0, vec![3])));
    }

    #[test]
    fn a_check_nothing_opens_has_no_way() {
        let mut world = world();
        world.locations[0].need = Need::Never;
        assert_eq!(world.way(&Have::default(), 1), None);
    }
}

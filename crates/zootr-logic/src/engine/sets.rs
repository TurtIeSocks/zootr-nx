//! The item sets that get Link to a check, cheapest first: the map's dev
//! mode's "Summed up".
//!
//! [`Fewest`]'s search, keeping alternatives instead of one count: each
//! place and source carries up to `keep` item sets that get Link there,
//! none holding another, smallest first. A node takes what an edge or a
//! rule brings it while its sets improve, until nothing changes. Each set
//! covers one whole way in, the area's, the room's and the check's needs
//! as the world joins them. Keeping `keep` a node bounds the search, so a
//! set may stand where a smaller one was cut along the way.

use std::collections::{HashMap, HashSet};

use zootr_game::world::Era;

use super::fewest::{Rule, Set, add, copies, merge, size};
use super::*;
use crate::lang::flag_hash;

/// Sets kept a node.
pub const KEEP: usize = 16;

/// `sets` smallest first, without repeats or any set that holds another,
/// at most `keep` of them.
fn minimal(mut sets: Vec<Set>, keep: usize) -> Vec<Set> {
    sets.sort_by(|a, b| (size(a), a).cmp(&(size(b), b)));
    sets.dedup();
    let mut out: Vec<Set> = Vec::new();
    for s in sets {
        if out.len() == keep {
            break;
        }
        // Smallest first, so any set `s` holds is already out.
        if !out.iter().any(|o| within(o, &s)) {
            out.push(s);
        }
    }
    out
}

/// Whether `b` holds every copy `a` asks.
fn within(a: &Set, b: &Set) -> bool {
    a.iter().all(|&(x, n)| copies(b, x) >= n)
}

/// The world's sets, searched once for what Link starts with.
pub struct Sets {
    fewest: Fewest,
    keep: usize,
    held: Vec<u32>,
    pool: Vec<u32>,
    flags: HashSet<u32>,
    places: Vec<Vec<Set>>,
    sources: Vec<Vec<Set>>,
}

impl Sets {
    /// Searches `world` holding `start`, plus every event and flag it
    /// reaches with that alone. `pool` counts the copies of each item a
    /// source gives too, as [`Fewest::count`]'s does.
    pub fn new(world: &Graph, start: &Have, pool: &HashMap<&str, u32>, keep: usize) -> Self {
        let have = world.play(start, &HashMap::new()).have;
        let fewest = Fewest::new(world);
        Self::search(world, fewest, &have, pool, keep, &[world.start], &|_| true)
    }

    /// [`Self::new`] from the places `from` instead of the world's start,
    /// never going where `inside` refuses: a dungeon's or an area's sets
    /// from its ways in. Each group of actors a rule counts between them
    /// is one item ([`Fewest::classed`]): a bomb bag, not each size.
    pub fn within(
        world: &Graph,
        start: &Have,
        pool: &HashMap<&str, u32>,
        keep: usize,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
    ) -> Self {
        let have = (world.play_in(from, inside, &|_| true, start, &HashMap::new())).have;
        Self::search(
            world,
            Fewest::new(world).classed(),
            &have,
            pool,
            keep,
            from,
            inside,
        )
    }

    fn search(
        world: &Graph,
        fewest: Fewest,
        have: &Have,
        pool: &HashMap<&str, u32>,
        keep: usize,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
    ) -> Self {
        let mut out = Self {
            held: fewest.held(have),
            pool: fewest.pool(pool),
            flags: have.flags().iter().filter_map(|f| flag_hash(f)).collect(),
            places: vec![vec![]; world.places.len()],
            sources: vec![vec![]; world.sources.len()],
            fewest,
            keep,
        };
        from.iter().for_each(|&p| out.places[p] = vec![Set::new()]);
        out.settle(world, inside);
        out
    }

    /// The sets that get check `hash`, smallest first, each item actor with
    /// its copies. Empty when none does.
    pub fn of(&self, world: &Graph, hash: u64) -> Vec<Vec<(String, u32)>> {
        let mut found = Vec::new();
        for (l, rule) in world.locations.iter().zip(&self.fewest.locations) {
            if l.hash != hash {
                continue;
            }
            let era = world.places[l.place].1;
            for base in &self.places[l.place] {
                found.extend(self.cost(rule, era, base));
            }
        }
        (minimal(found, self.keep).into_iter())
            .map(|set| {
                (set.into_iter())
                    .map(|(a, n)| (self.fewest.name(a), n))
                    .collect()
            })
            .collect()
    }

    /// What `old` becomes with `new` brought to it, if it changes.
    fn better(&self, old: &[Set], new: Vec<Set>) -> Option<Vec<Set>> {
        if new.is_empty() {
            return None;
        }
        let joined = minimal(old.iter().cloned().chain(new).collect(), self.keep);
        (joined != old).then_some(joined)
    }

    /// The sources `rule` asks, for a flag or an item they give.
    fn asks(&self, rule: &Rule, out: &mut Vec<usize>) {
        let f = &self.fewest;
        match rule {
            Rule::Flag(Some(h)) => out.extend(f.by_flag.get(h).into_iter().flatten()),
            Rule::Items(actors, _) => {
                out.extend(actors.iter().flat_map(|&a| &f.by_item[a as usize]));
            }
            Rule::All(rules) | Rule::Any(rules) => rules.iter().for_each(|r| self.asks(r, out)),
            _ => {}
        }
    }

    fn asked(&self, rules: &[Rule]) -> Vec<Vec<usize>> {
        (rules.iter())
            .map(|r| {
                let mut out = Vec::new();
                self.asks(r, &mut out);
                out.sort_unstable();
                out.dedup();
                out
            })
            .collect()
    }

    /// Passes sets along edges and into sources until none improves, into
    /// no place `inside` refuses. A pass asks again only what a node that
    /// changed in the last one feeds.
    fn settle(&mut self, world: &Graph, inside: &dyn Fn(usize) -> bool) {
        let f = &self.fewest;
        let (edge_asks, source_asks) = (self.asked(&f.edges), self.asked(&f.sources));
        let mut places_moved = vec![true; world.places.len()];
        let mut sources_moved = vec![true; world.sources.len()];
        let mut by_era: [Vec<Set>; 2] = [vec![], vec![]];
        loop {
            let mut era_moved = [false; 2];
            for (p, moved) in places_moved.iter().enumerate() {
                era_moved[world.places[p].1 as usize] |= moved;
            }
            for era in Era::BOTH {
                if era_moved[era as usize] {
                    let sets = (self.places.iter().enumerate())
                        .filter(|(p, _)| world.places[*p].1 == era)
                        .flat_map(|(_, s)| s.iter().cloned());
                    by_era[era as usize] = minimal(sets.collect(), self.keep);
                }
            }
            let asked = |asks: &[usize]| asks.iter().any(|&s| sources_moved[s]);
            let mut places_now = vec![false; world.places.len()];
            let mut sources_now = vec![false; world.sources.len()];
            for (e, (rule, asks)) in world.edges.iter().zip(f.edges.iter().zip(&edge_asks)) {
                if !inside(e.to) {
                    continue;
                }
                let (bases, era, moved) = match e.from {
                    Some(from) => (&self.places[from], world.places[from].1, places_moved[from]),
                    None => {
                        let era = world.places[e.to].1;
                        (&by_era[era as usize], era, era_moved[era as usize])
                    }
                };
                if !moved && !asked(asks) {
                    continue;
                }
                let new = (bases.iter())
                    .flat_map(|b| self.cost(rule, era, b))
                    .collect();
                if let Some(sets) = self.better(&self.places[e.to], new) {
                    self.places[e.to] = sets;
                    places_now[e.to] = true;
                }
            }
            for (i, s) in world.sources.iter().enumerate() {
                let moved = s.places.iter().any(|&p| places_moved[p] || places_now[p]);
                if !moved && !asked(&source_asks[i]) {
                    continue;
                }
                let mut new = Vec::new();
                for &p in &s.places {
                    let era = world.places[p].1;
                    for base in &self.places[p] {
                        new.extend(self.cost(&f.sources[i], era, base));
                    }
                }
                if let Some(sets) = self.better(&self.sources[i], new) {
                    self.sources[i] = sets;
                    sources_now[i] = true;
                }
            }
            if !places_now.contains(&true) && !sources_now.contains(&true) {
                break;
            }
            (places_moved, sources_moved) = (places_now, sources_now);
        }
    }

    /// Each way to meet `rule` in `era` from `base`: `base` plus what it
    /// still lacks. Empty when nothing meets it yet.
    fn cost(&self, rule: &Rule, era: Era, base: &Set) -> Vec<Set> {
        match rule {
            Rule::Always => vec![base.clone()],
            Rule::Never | Rule::Flag(None) => vec![],
            Rule::Era(e) if *e == era => vec![base.clone()],
            Rule::Era(_) => vec![],
            Rule::Flag(Some(h)) if self.flags.contains(h) => vec![base.clone()],
            Rule::Flag(Some(h)) => {
                let by = self.fewest.by_flag.get(h).map_or(&[][..], Vec::as_slice);
                let sets = (by.iter())
                    .flat_map(|&s| &self.sources[s])
                    .map(|s| merge(base, s));
                minimal(sets.collect(), self.keep)
            }
            Rule::Items(actors, count) => self.items(actors, *count, base),
            Rule::All(rules) => {
                let mut sets = vec![base.clone()];
                for r in rules {
                    let next = sets.iter().flat_map(|s| self.cost(r, era, s)).collect();
                    sets = minimal(next, self.keep);
                    if sets.is_empty() {
                        break;
                    }
                }
                sets
            }
            Rule::Any(rules) => {
                let sets = rules.iter().flat_map(|r| self.cost(r, era, base));
                minimal(sets.collect(), self.keep)
            }
        }
    }

    /// Each way to make `count` of `actors` from `base`: the copies it
    /// lacks found, spread over the actors each way there's room for, or
    /// from the sources that give them. One missing copy takes any one
    /// source's sets. More take the cheapest sources first, as
    /// [`Fewest`] does.
    fn items(&self, actors: &[u16], count: u32, base: &Set) -> Vec<Set> {
        let got: u32 = (actors.iter())
            .map(|&a| self.held[a as usize].saturating_add(copies(base, a)))
            .fold(0, u32::saturating_add);
        if got >= count {
            return vec![base.clone()];
        }
        let missing = count - got;
        let mut out = Vec::new();
        self.spread(base.clone(), actors, missing, &mut out);
        // A source already reached is in what Link holds.
        let mut given: Vec<&Set> = (actors.iter())
            .flat_map(|&a| &self.fewest.by_item[a as usize])
            .flat_map(|&s| &self.sources[s])
            .filter(|s| !s.is_empty())
            .collect();
        match missing {
            1 => out.extend(given.iter().map(|s| merge(base, s))),
            _ => {
                given.sort_by_key(|s| size(s));
                let mut set = base.clone();
                for (k, s) in given.into_iter().take(missing as usize).enumerate() {
                    set = merge(&set, s);
                    let mut found = Vec::new();
                    self.spread(set.clone(), actors, missing - k as u32 - 1, &mut found);
                    out.extend(found.into_iter().take(1));
                }
            }
        }
        minimal(out, self.keep)
    }

    /// Into `out`, `set` with `need` more copies spread over `actors`, each
    /// way the pool has room for, up to `keep` ways.
    fn spread(&self, set: Set, actors: &[u16], need: u32, out: &mut Vec<Set>) {
        if out.len() >= self.keep {
            return;
        }
        let Some((&a, rest)) = actors.split_first() else {
            if need == 0 {
                out.push(set);
            }
            return;
        };
        let room = self.pool[a as usize].saturating_sub(copies(&set, a));
        for take in (0..=room.min(need)).rev() {
            let mut with = set.clone();
            if take > 0 {
                add(&mut with, a, take);
            }
            self.spread(with, rest, need - take, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::fixture::*;

    fn all(needs: Vec<Need>) -> Need {
        Need::All(needs)
    }

    fn any(needs: Vec<Need>) -> Need {
        Need::Any(needs)
    }

    fn at(hash: u64, place: usize, need: Need) -> Location {
        Location { hash, place, need }
    }

    /// A child hill, and a cave off it past `cave`, with `locations` and
    /// `sources`.
    fn hill(cave: Need, locations: Vec<Location>, sources: Vec<Source>) -> Graph {
        Graph {
            places: vec![
                ("FakeHill_Child".into(), Era::Child),
                ("FakeCave_Child".into(), Era::Child),
            ],
            edges: vec![Edge {
                from: Some(0),
                to: 1,
                need: cave,
                words: None,
            }],
            locations,
            sources,
            ..Default::default()
        }
    }

    fn source(place: usize, item: &str, gives: Gives, need: Need) -> Source {
        Source {
            name: "Fake Source".into(),
            places: vec![place],
            item: item.into(),
            gives,
            need,
            words: None,
        }
    }

    fn sets(world: &Graph, have: &Have, pool: &[(&str, u32)], hash: u64) -> Vec<Vec<String>> {
        let pool = pool.iter().copied().collect();
        let found = Sets::new(world, have, &pool, KEEP).of(world, hash);
        (found.into_iter())
            .map(|set| {
                (set.into_iter())
                    .flat_map(|(a, n)| std::iter::repeat_n(a, n as usize))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn each_way_in_is_a_set_cheapest_first() {
        let world = hill(
            any(vec![all(vec![item(A), item(B)]), item(C)]),
            vec![at(1, 1, Need::Always)],
            vec![],
        );
        assert_eq!(
            sets(&world, &Have::default(), &[], 1),
            [vec![C], vec![A, B]]
        );
    }

    #[test]
    fn a_set_covers_the_way_in_and_the_check() {
        let world = hill(
            any(vec![item(A), item(B)]),
            vec![at(1, 1, any(vec![item(A), item(C)]))],
            vec![],
        );
        assert_eq!(
            sets(&world, &Have::default(), &[], 1),
            [vec![A], vec![B, C]],
            "A brings Link in and gets it too"
        );
    }

    /// Searched from the cave alone, a group of actors a rule counts
    /// between them is one item, its copies counted across the group.
    #[test]
    fn within_a_place_a_group_of_actors_is_one_item() {
        let either = || Need::Items {
            actors: vec![A.into(), B.into()],
            count: 1,
        };
        let both = Need::Items {
            actors: vec![A.into(), B.into()],
            count: 2,
        };
        let world = hill(
            Need::Never,
            vec![at(1, 1, either()), at(2, 1, all(vec![both, item(C)]))],
            vec![],
        );
        let pool = HashMap::new();
        let mut have = Have::default();
        let within = Sets::within(&world, &have, &pool, KEEP, &[1], &|p| p == 1);
        let ab = format!("{A}|{B}");
        assert_eq!(within.of(&world, 1), [vec![(ab.clone(), 1)]]);
        assert_eq!(within.of(&world, 2), [vec![(ab.clone(), 2), (C.into(), 1)]]);
        assert_eq!(
            Sets::new(&world, &have, &pool, KEEP).of(&world, 1),
            Vec::<Vec<(String, u32)>>::new(),
            "the hill's way in is never"
        );
        have.add(B);
        let within = Sets::within(&world, &have, &pool, KEEP, &[1], &|p| p == 1);
        assert_eq!(
            within.of(&world, 2),
            [vec![(ab, 1), (C.into(), 1)]],
            "B held is a copy"
        );
    }

    /// A rule asking one actor of a group keeps the group apart, else any
    /// of them would meet it.
    #[test]
    fn a_group_a_rule_asks_part_of_stays_apart() {
        let either = Need::Items {
            actors: vec![A.into(), B.into()],
            count: 1,
        };
        let world = hill(
            Need::Never,
            vec![at(1, 1, item(A)), at(2, 1, either)],
            vec![],
        );
        let pool = HashMap::new();
        let within = Sets::within(&world, &Have::default(), &pool, KEEP, &[1], &|p| p == 1);
        assert_eq!(within.of(&world, 1), [vec![(A.to_owned(), 1)]]);
        assert_eq!(
            within.of(&world, 2),
            [vec![(A.to_owned(), 1)], vec![(B.to_owned(), 1)]]
        );
    }

    #[test]
    fn a_set_holding_another_is_dropped() {
        let world = hill(
            Need::Always,
            vec![at(1, 1, any(vec![item(A), all(vec![item(A), item(B)])]))],
            vec![],
        );
        assert_eq!(sets(&world, &Have::default(), &[], 1), [vec![A]]);
    }

    #[test]
    fn what_link_holds_costs_nothing() {
        let world = hill(item(A), vec![at(1, 1, item(B))], vec![]);
        let mut have = Have::default();
        have.add(A);
        assert_eq!(sets(&world, &have, &[], 1), [vec![B]]);
    }

    #[test]
    fn a_flag_costs_each_way_to_its_source() {
        let world = hill(
            item(A),
            vec![at(1, 0, any(vec![Need::Flag(FLAG.into()), item(C)]))],
            vec![source(1, FLAG, Gives::Flag, Need::Always)],
        );
        assert_eq!(sets(&world, &Have::default(), &[], 1), [vec![A], vec![C]]);
    }

    #[test]
    fn an_item_only_a_source_gives_costs_its_way_there() {
        let world = hill(
            all(vec![item(A), item(B)]),
            vec![at(1, 0, item(E))],
            vec![source(1, E, Gives::Item, Need::Always)],
        );
        assert_eq!(sets(&world, &Have::default(), &[], 1), [vec![A, B]]);
        assert_eq!(
            sets(&world, &Have::default(), &[(E, 1)], 1),
            [vec![E], vec![A, B]],
            "a copy in the pool to find, or the source's"
        );
    }

    #[test]
    fn a_source_reached_with_nothing_is_held() {
        let world = hill(
            Need::Always,
            vec![at(1, 0, all(vec![item(E), item(A)]))],
            vec![source(1, E, Gives::Item, Need::Always)],
        );
        assert_eq!(sets(&world, &Have::default(), &[], 1), [vec![A]]);
    }

    #[test]
    fn a_count_asks_each_copy_and_spreads_over_its_actors() {
        let world = hill(Need::Never, vec![at(1, 0, items(K, 3))], vec![]);
        let mut have = Have::default();
        have.add(K);
        assert_eq!(sets(&world, &have, &[], 1), [vec![K, K]]);
        let either = Need::Items {
            actors: vec![A.into(), B.into()],
            count: 2,
        };
        let world = hill(Need::Never, vec![at(1, 0, either)], vec![]);
        assert_eq!(
            sets(&world, &Have::default(), &[], 1),
            [vec![A, B], vec![A, A], vec![B, B]]
        );
    }

    #[test]
    fn a_check_no_items_get_has_no_sets() {
        let world = hill(
            Need::Era(Era::Adult),
            vec![at(1, 1, Need::Always), at(2, 0, Need::Era(Era::Adult))],
            vec![],
        );
        assert!(sets(&world, &Have::default(), &[], 1).is_empty());
        assert!(sets(&world, &Have::default(), &[], 2).is_empty());
    }

    #[test]
    fn a_check_at_two_places_takes_either_way() {
        let mut world = hill(item(A), vec![at(1, 1, Need::Always)], vec![]);
        world.places.push(("FakeLedge_Child".into(), Era::Child));
        world.edges.push(Edge {
            from: None,
            to: 2,
            need: item(C),
            words: None,
        });
        world.locations.push(at(1, 2, Need::Always));
        assert_eq!(sets(&world, &Have::default(), &[], 1), [vec![A], vec![C]]);
    }

    #[test]
    fn the_list_keeps_at_most_keep() {
        let ways = (0..30)
            .map(|i| item(&format!("Item_FakeN{i:02}")))
            .collect();
        let world = hill(Need::Always, vec![at(1, 1, any(ways))], vec![]);
        let pool = HashMap::new();
        let found = Sets::new(&world, &Have::default(), &pool, 4).of(&world, 1);
        assert_eq!(found.len(), 4);
        assert_eq!(found[0], [("Item_FakeN00".to_string(), 1)]);
    }
}

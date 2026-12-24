//! The item sets that get Link to a check, cheapest first: the map's dev
//! mode's "Summed up".
//!
//! The shared search, keeping alternatives. Each set covers one whole way
//! in, the area's, the room's and the check's needs as the world joins
//! them.

use std::collections::HashMap;

use super::search::Search;
use super::*;

/// Sets kept a node.
pub const KEEP: usize = 16;

/// The world's sets, searched once for what Link starts with.
pub struct Sets {
    fewest: Fewest,
    search: Search,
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
        let mut search = Search::new(world, &fewest, have, pool, &|_| false, keep);
        search.settle(world, &fewest, from, inside);
        Self { fewest, search }
    }

    /// The sets that get check `hash`, smallest first, each item actor with
    /// its copies. Empty when none does.
    pub fn of(&self, world: &Graph, hash: u64) -> Vec<Vec<(String, u32)>> {
        let found = self.search.found(world, &self.fewest, |h| h == hash);
        (found.into_values().flatten())
            .map(|set| {
                (set.into_iter())
                    .map(|(a, n)| (self.fewest.name(a), n))
                    .collect()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Era;

    use super::*;
    use crate::engine::fixture::*;

    fn all(needs: Vec<Need>) -> Need {
        Need::All(needs)
    }

    fn any(needs: Vec<Need>) -> Need {
        Need::Any(needs)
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

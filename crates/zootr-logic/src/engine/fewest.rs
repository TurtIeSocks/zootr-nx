//! The fewest items Link must still find to get each check, from what he
//! holds: the Checks tab's "Needs N".
//!
//! The shared search, keeping one set a node. It's the fewest along the paths
//! found, not a proven minimum: two branches that each need their own
//! items may count a shared one once per branch.

use std::collections::{HashMap, HashSet};

use zootr_game::world::Era;

use super::search::Search;
use super::*;
use crate::lang::flag_hash;

/// A rule with its item actors and flags as numbers.
pub(super) enum Rule {
    Always,
    Never,
    Era(Era),
    /// A flag's hash. `None` when it has none.
    Flag(Option<u32>),
    /// At least this many of these actors between them.
    Items(Vec<u16>, u32),
    All(Vec<Rule>),
    Any(Vec<Rule>),
}

impl Rule {
    /// Into `out`, the actors each `Items` counts.
    fn groups(&self, out: &mut Vec<Vec<u16>>) {
        match self {
            Rule::Items(actors, _) if !actors.is_empty() => out.push(actors.clone()),
            Rule::All(rules) | Rule::Any(rules) => rules.iter().for_each(|r| r.groups(out)),
            _ => {}
        }
    }

    /// Into `out`, the sources it asks for a flag or an item they give.
    fn asks(
        &self,
        by_flag: &HashMap<u32, Vec<usize>>,
        by_item: &[Vec<usize>],
        out: &mut Vec<usize>,
    ) {
        match self {
            Rule::Flag(Some(h)) => out.extend(by_flag.get(h).into_iter().flatten()),
            Rule::Items(actors, _) => {
                out.extend(actors.iter().flat_map(|&a| &by_item[a as usize]));
            }
            Rule::All(rules) | Rule::Any(rules) => {
                rules.iter().for_each(|r| r.asks(by_flag, by_item, out));
            }
            _ => {}
        }
    }

    /// Each actor as `class` counts it.
    fn classed(&mut self, class: &[u16]) {
        match self {
            Rule::Items(actors, _) => {
                actors.iter_mut().for_each(|a| *a = class[*a as usize]);
                actors.sort_unstable();
                actors.dedup();
            }
            Rule::All(rules) | Rule::Any(rules) => rules.iter_mut().for_each(|r| r.classed(class)),
            _ => {}
        }
    }
}

/// The world's rules, read once for counting.
pub struct Fewest {
    /// Each item actor, then each flag a source sets, which only a source
    /// held back puts in a set.
    pub(super) names: Vec<String>,
    pub(super) edges: Vec<Rule>,
    pub(super) sources: Vec<Rule>,
    pub(super) locations: Vec<Rule>,
    /// The sources that set each flag, by its hash.
    pub(super) by_flag: HashMap<u32, Vec<usize>>,
    /// The sources that give each actor, by its number.
    pub(super) by_item: Vec<Vec<usize>>,
    /// The sources each edge's rule asks, for a flag or an item they give.
    pub(super) edge_asks: Vec<Vec<usize>>,
    /// The sources each source's rule asks, as [`Self::edge_asks`].
    pub(super) source_asks: Vec<Vec<usize>>,
    /// The actor each counts as: itself, or with [`Fewest::classed`] the
    /// first of the actors rules count between them.
    class: Vec<u16>,
}

impl Fewest {
    pub fn new(world: &Graph) -> Self {
        let mut flags: Vec<&str> = (world.sources.iter())
            .filter(|s| s.gives == Gives::Flag)
            .map(|s| s.item.as_str())
            .collect();
        flags.sort_unstable();
        flags.dedup();
        let names: Vec<String> = (world.items().into_iter().chain(flags))
            .map(str::to_owned)
            .collect();
        let index: HashMap<&str, u16> = (names.iter().enumerate())
            .map(|(i, n)| (n.as_str(), i as u16))
            .collect();
        let rule = |n: &Need| compile(n, &index);
        let mut by_flag: HashMap<u32, Vec<usize>> = HashMap::new();
        let mut by_item = vec![Vec::new(); names.len()];
        for (i, s) in world.sources.iter().enumerate() {
            match s.gives {
                Gives::Flag => {
                    if let Some(h) = flag_hash(&s.item) {
                        by_flag.entry(h).or_default().push(i);
                    }
                }
                Gives::Item => {
                    if let Some(&a) = index.get(s.item.as_str()) {
                        by_item[a as usize].push(i);
                    }
                }
            }
        }
        let edges: Vec<Rule> = world.edges.iter().map(|e| rule(&e.need)).collect();
        let sources: Vec<Rule> = world.sources.iter().map(|s| rule(&s.need)).collect();
        let asked = |rules: &[Rule]| {
            (rules.iter())
                .map(|r| {
                    let mut out = Vec::new();
                    r.asks(&by_flag, &by_item, &mut out);
                    out.sort_unstable();
                    out.dedup();
                    out
                })
                .collect()
        };
        Self {
            edge_asks: asked(&edges),
            source_asks: asked(&sources),
            edges,
            sources,
            locations: world.locations.iter().map(|l| rule(&l.need)).collect(),
            class: (0..names.len() as u16).collect(),
            names,
            by_flag,
            by_item,
        }
    }

    /// The same rules with each group of actors a rule counts between
    /// them (a bag's sizes, the bottles) as one, joined across rules that
    /// share one: a set then names the group once, where the actors alone
    /// make a set for each. A group some rule asks only part of (Hookshot
    /// and Longshot) stays apart.
    pub(super) fn classed(mut self) -> Self {
        fn root(class: &mut [u16], a: u16) -> u16 {
            let up = class[a as usize];
            if up == a {
                return a;
            }
            let r = root(class, up);
            class[a as usize] = r;
            r
        }
        let mut groups = vec![];
        for r in self
            .edges
            .iter()
            .chain(&self.sources)
            .chain(&self.locations)
        {
            r.groups(&mut groups);
        }
        for g in &groups {
            for &a in &g[1..] {
                let (x, y) = (root(&mut self.class, g[0]), root(&mut self.class, a));
                self.class[x.max(y) as usize] = x.min(y);
            }
        }
        let mut size = vec![0; self.class.len()];
        for a in 0..self.class.len() as u16 {
            size[usize::from(root(&mut self.class, a))] += 1;
        }
        // Joined, any actor of the group would meet the rule asking part.
        let split: HashSet<u16> = (groups.iter())
            .map(|g| (g.len(), self.class[usize::from(g[0])]))
            .filter(|&(asked, c)| asked < size[usize::from(c)])
            .map(|(_, c)| c)
            .collect();
        for (a, c) in self.class.iter_mut().enumerate() {
            if split.contains(c) {
                *c = a as u16;
            }
        }
        // The sources each rule asks stay the same: a rule asking a joined
        // group asks all of it.
        let class = &self.class;
        for r in self
            .edges
            .iter_mut()
            .chain(&mut self.sources)
            .chain(&mut self.locations)
        {
            r.classed(class);
        }
        for (a, &c) in class.iter().enumerate() {
            if c as usize != a {
                let moved = std::mem::take(&mut self.by_item[a]);
                self.by_item[c as usize].extend(moved);
            }
        }
        self
    }

    /// What a set calls actor `a`: its name, or its group's, its actors'
    /// names joined.
    pub(super) fn name(&self, a: u16) -> String {
        let members = (0..self.class.len()).filter(|&b| self.class[b] == a);
        let names: Vec<&str> = members.map(|b| self.names[b].as_str()).collect();
        match &names[..] {
            [] | [_] => self.names[a as usize].clone(),
            _ => names.join("|"),
        }
    }

    /// For each check some items get Link to, the fewest items found that
    /// get him there and get it, holding `have`: each item actor, once per
    /// copy. `pool` counts the copies still out there of each item a
    /// source gives too. Any other item is there to find.
    pub fn count(
        &self,
        world: &Graph,
        have: &Have,
        pool: &HashMap<&str, u32>,
    ) -> HashMap<u64, Vec<String>> {
        self.count_in(world, have, pool, &|_| false)
    }

    /// [`Fewest::count`], each source `withheld` picks counted as one
    /// thing more to do: the item it gives, as if Link had to find it, or
    /// the flag it sets. The tracker holds back an event Link can reach but
    /// hasn't done, so a check behind it needs that event.
    pub fn count_in(
        &self,
        world: &Graph,
        have: &Have,
        pool: &HashMap<&str, u32>,
        withheld: &dyn Fn(&Source) -> bool,
    ) -> HashMap<u64, Vec<String>> {
        let mut search = Search::new(world, self, have, pool, withheld, 1);
        search.settle(world, self, &[world.start], &|_| true);
        (search.found(world, self, |_| true).into_iter())
            .map(|(h, sets)| {
                let names = (sets.iter().flatten())
                    .flat_map(|&(a, n)| std::iter::repeat_n(self.name(a), n as usize));
                (h, names.collect())
            })
            .collect()
    }
}

impl Fewest {
    /// Copies held, by actor.
    pub(super) fn held(&self, have: &Have) -> Vec<u32> {
        let mut out = vec![0u32; self.names.len()];
        for (n, &c) in self.names.iter().zip(&self.class) {
            let held = have.items.get(n).copied().unwrap_or(0);
            out[c as usize] = out[c as usize].saturating_add(held);
        }
        out
    }

    /// Copies there are to find, by actor: `pool`'s for an item a source
    /// gives too, else any number.
    pub(super) fn pool(&self, pool: &HashMap<&str, u32>) -> Vec<u32> {
        let mut out = vec![0u32; self.names.len()];
        for (n, &c) in self.names.iter().zip(&self.class) {
            let copies = pool.get(n.as_str()).copied().unwrap_or(0);
            out[c as usize] = out[c as usize].saturating_add(copies);
        }
        for (a, out) in out.iter_mut().enumerate() {
            if self.by_item[a].is_empty() {
                *out = u32::MAX;
            }
        }
        out
    }
}

fn compile(need: &Need, index: &HashMap<&str, u16>) -> Rule {
    match need {
        Need::Always => Rule::Always,
        Need::Never | Need::Setting(_) => Rule::Never,
        Need::Era(e) => Rule::Era(*e),
        Need::Flag(f) => Rule::Flag(flag_hash(f)),
        Need::Items { actors, count } => Rule::Items(
            actors
                .iter()
                .filter_map(|a| index.get(a.as_str()).copied())
                .collect(),
            *count,
        ),
        Need::All(v) => Rule::All(v.iter().map(|n| compile(n, index)).collect()),
        Need::Any(v) => Rule::Any(v.iter().map(|n| compile(n, index)).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::fixture::*;

    fn count(world: &Graph, have: &Have, pool: &[(&str, u32)]) -> HashMap<u64, Vec<String>> {
        let pool = pool.iter().copied().collect();
        let mut out = Fewest::new(world).count(world, have, &pool);
        out.values_mut().for_each(|v| v.sort());
        out
    }

    #[test]
    fn a_check_counts_the_items_on_the_way_and_its_own() {
        let world = hill(
            item(A),
            vec![at(1, 1, item(B)), at(2, 0, Need::Always), at(3, 1, item(A))],
            vec![],
        );
        let n = count(&world, &Have::default(), &[]);
        assert_eq!(n[&1], [A, B]);
        assert_eq!(n[&2], Vec::<String>::new());
        assert_eq!(n[&3], [A], "the way in already brings it");
    }

    #[test]
    fn the_cheaper_way_wins_and_held_items_cost_nothing() {
        let both = Need::All(vec![item(A), item(B)]);
        let world = hill(
            Need::Any(vec![both, item(C)]),
            vec![at(1, 1, Need::Always)],
            vec![],
        );
        assert_eq!(count(&world, &Have::default(), &[])[&1], [C]);
        let mut have = Have::default();
        have.add(A);
        assert_eq!(count(&world, &have, &[])[&1], [B]);
    }

    /// Which way a tie names is the rules' order, on the way in too.
    #[test]
    fn a_tie_names_the_way_listed_first() {
        let world = hill(
            Need::Any(vec![item(C), item(A)]),
            vec![at(1, 1, Need::Any(vec![item(B), item(A)]))],
            vec![],
        );
        assert_eq!(count(&world, &Have::default(), &[])[&1], [B, C]);
    }

    #[test]
    fn a_flag_costs_what_its_source_does() {
        let world = hill(
            item(A),
            vec![at(1, 0, Need::Flag(FLAG.into()))],
            vec![source(1, FLAG, Gives::Flag, Need::Always)],
        );
        assert_eq!(count(&world, &Have::default(), &[])[&1], [A]);
    }

    #[test]
    fn an_item_only_a_source_gives_costs_its_way_there() {
        let world = hill(
            Need::All(vec![item(A), item(B)]),
            vec![at(1, 0, item(E))],
            vec![source(1, E, Gives::Item, Need::Always)],
        );
        assert_eq!(count(&world, &Have::default(), &[])[&1], [A, B]);
        assert_eq!(
            count(&world, &Have::default(), &[(E, 1)])[&1],
            [E],
            "a copy in the pool to find"
        );
    }

    /// The cave's own key would cost nothing more, but the hill's is the
    /// cheaper way to a key. The number stays what the tracker has shown.
    #[test]
    fn a_missing_item_comes_from_its_cheapest_source() {
        let world = hill(
            Need::All(vec![item(A), item(B)]),
            vec![at(1, 1, item(K))],
            vec![
                source(1, K, Gives::Item, Need::Always),
                source(0, K, Gives::Item, item(C)),
            ],
        );
        let found = count(&world, &Have::default(), &[(K, 0)]);
        assert_eq!(found[&1], [A, B, C]);
    }

    /// The loft is as cheap by the warp, once an adult is anywhere, but the
    /// way by the cave has B on it, which the check asks too. That way
    /// wins the tie only by crossing both its edges in one pass.
    #[test]
    fn a_way_found_in_a_pass_goes_on_in_the_same_pass() {
        let world = Graph {
            places: vec![
                ("FakeHill_Child".into(), Era::Child),
                ("FakeCave_Child".into(), Era::Child),
                ("FakeHill_Adult".into(), Era::Adult),
                ("FakeLoft_Adult".into(), Era::Adult),
            ],
            edges: vec![
                edge(2, 1, item(B)),
                edge(1, 3, Need::Always),
                edge(0, 2, Need::Always),
                Edge {
                    from: None,
                    ..edge(0, 3, item(C))
                },
            ],
            locations: vec![at(1, 3, item(B))],
            ..Default::default()
        };
        assert_eq!(count(&world, &Have::default(), &[])[&1], [B]);
    }

    /// An event Link reaches but hasn't done: the tracker holds its source
    /// back, and a check behind it needs the event, plus the way there.
    #[test]
    fn a_withheld_source_counts_as_its_item_to_find() {
        let world = hill(
            item(A),
            vec![at(1, 0, item(E)), at(2, 0, Need::Always)],
            vec![source(1, E, Gives::Item, Need::Always)],
        );
        let fewest = Fewest::new(&world);
        let pool = HashMap::new();
        let mut held = Have::default();
        held.add(A);
        let n = fewest.count_in(&world, &held, &pool, &|s| s.item == E);
        assert_eq!(n[&1], [E], "the event, the way there held");
        assert_eq!(n[&2], Vec::<String>::new());
        let mut n = fewest.count_in(&world, &Have::default(), &pool, &|s| s.item == E);
        n.values_mut().for_each(|v| v.sort());
        assert_eq!(n[&1], [A, E]);
        let done = fewest.count_in(&world, &held, &pool, &|_| false);
        assert_eq!(done.get(&1), None, "reached: nothing to count");
    }

    /// A soil Link can plant but hasn't: the flag is the thing to do, on
    /// top of the bean its source needs.
    #[test]
    fn a_withheld_flag_counts_as_a_thing_to_do() {
        let world = hill(
            Need::Always,
            vec![at(1, 0, Need::Flag(FLAG.into()))],
            vec![source(1, FLAG, Gives::Flag, item(A))],
        );
        let fewest = Fewest::new(&world);
        let count = |have: &Have| {
            let mut n = fewest.count_in(&world, have, &HashMap::new(), &|s| s.item == FLAG);
            n.remove(&1).map(|v| v.into_iter().collect::<HashSet<_>>())
        };
        let mut have = Have::default();
        assert_eq!(count(&have), Some([A.to_owned(), FLAG.to_owned()].into()));
        have.add(A);
        assert_eq!(count(&have), Some([FLAG.to_owned()].into()));
        have.set(FLAG);
        assert_eq!(count(&have), Some([].into()), "done: nothing left");
    }

    #[test]
    fn a_count_asks_for_each_copy_still_missing() {
        let world = hill(Need::Never, vec![at(1, 0, items(K, 3))], vec![]);
        let mut have = Have::default();
        have.add(K);
        assert_eq!(count(&world, &have, &[])[&1], [K, K]);
    }

    #[test]
    fn a_check_no_items_get_has_no_count() {
        let world = hill(
            Need::Era(Era::Adult),
            vec![at(1, 1, Need::Always), at(2, 0, Need::Era(Era::Adult))],
            vec![],
        );
        let n = count(&world, &Have::default(), &[]);
        assert!(!n.contains_key(&1) && !n.contains_key(&2), "{n:?}");
    }

    #[test]
    fn a_warp_lands_from_anywhere_in_its_era() {
        let mut world = hill(item(A), vec![at(1, 2, item(B))], vec![]);
        world.places.push(("FakeLedge_Child".into(), Era::Child));
        world.edges.push(Edge {
            from: None,
            ..edge(0, 2, item(C))
        });
        assert_eq!(count(&world, &Have::default(), &[])[&1], [B, C]);
    }
}

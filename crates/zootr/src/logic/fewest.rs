//! The fewest items Link must still find to get each check, from what he
//! holds: the Checks tab's "Needs N".
//!
//! Each place, source and check carries the smallest item set found so
//! far that gets Link there, the start's empty. Crossing an edge, or
//! meeting a source's or a check's rule, adds the cheapest alternative's
//! missing items to the set at its start. A node that gets a smaller set
//! takes it and passes it on, until nothing changes. It's the fewest along
//! the paths found, not a proven minimum: two branches that each need
//! their own items may count a shared one once per branch.

use std::collections::HashMap;

use super::*;
use crate::rules::flag_hash;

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
    /// Into `out`, each group of two or more actors an `Items` counts.
    fn groups(&self, out: &mut Vec<Vec<u16>>) {
        match self {
            Rule::Items(actors, _) if actors.len() > 1 => out.push(actors.clone()),
            Rule::All(rules) | Rule::Any(rules) => rules.iter().for_each(|r| r.groups(out)),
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

/// Items still to find, by actor, with how many copies, sorted by actor.
pub(super) type Set = Vec<(u16, u32)>;

pub(super) fn size(s: &Set) -> u32 {
    s.iter().map(|(_, n)| n).sum()
}

pub(super) fn copies(s: &Set, a: u16) -> u32 {
    s.binary_search_by_key(&a, |(b, _)| *b)
        .map_or(0, |i| s[i].1)
}

pub(super) fn add(s: &mut Set, a: u16, n: u32) {
    match s.binary_search_by_key(&a, |(b, _)| *b) {
        Ok(i) => s[i].1 += n,
        Err(i) => s.insert(i, (a, n)),
    }
}

/// Both sets at once: each actor's larger count.
pub(super) fn merge(a: &Set, b: &Set) -> Set {
    let mut out = a.clone();
    for &(x, n) in b {
        let have = copies(&out, x);
        if n > have {
            add(&mut out, x, n - have);
        }
    }
    out
}

/// Whether `new` beats what a node holds.
fn smaller(new: &Set, old: &Option<Set>) -> bool {
    old.as_ref().is_none_or(|o| size(new) < size(o))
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
    /// The actor each counts as: itself, or with [`Fewest::classed`] the
    /// first of the actors rules count between them.
    class: Vec<u16>,
}

impl Fewest {
    pub fn new(world: &World) -> Self {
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
        Self {
            edges: world.edges.iter().map(|e| rule(&e.need)).collect(),
            sources: world.sources.iter().map(|s| rule(&s.need)).collect(),
            locations: world.locations.iter().map(|l| rule(&l.need)).collect(),
            class: (0..names.len() as u16).collect(),
            names,
            by_flag,
            by_item,
        }
    }

    /// The same rules with each group of actors a rule counts between
    /// them (a bag's sizes, the scales, Hookshot and Longshot) as one,
    /// joined across rules that share one: a set then names the group
    /// once, where the actors alone make a set for each.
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
        for g in groups {
            for &a in &g[1..] {
                let (x, y) = (root(&mut self.class, g[0]), root(&mut self.class, a));
                self.class[x.max(y) as usize] = x.min(y);
            }
        }
        for a in 0..self.class.len() as u16 {
            root(&mut self.class, a);
        }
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
        world: &World,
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
        world: &World,
        have: &Have,
        pool: &HashMap<&str, u32>,
        withheld: &dyn Fn(&Source) -> bool,
    ) -> HashMap<u64, Vec<String>> {
        let number = |s: &Source| self.names.iter().position(|n| *n == s.item);
        let mut run = Run {
            fewest: self,
            held: self.held(have),
            pool: self.pool(pool),
            withheld: (world.sources.iter())
                .map(|s| withheld(s).then(|| number(s)).flatten().map(|a| a as u16))
                .collect(),
            flags: have.flags().iter().filter_map(|f| flag_hash(f)).collect(),
            places: vec![None; world.places.len()],
            sources: vec![None; world.sources.len()],
        };
        run.places[world.start()] = Some(Set::new());
        run.settle(world);
        let mut out: HashMap<u64, Set> = HashMap::new();
        for (l, rule) in world.locations.iter().zip(&self.locations) {
            let era = world.places[l.place].1;
            let Some(base) = &run.places[l.place] else {
                continue;
            };
            let Some(set) = run.cost(rule, era, base) else {
                continue;
            };
            if smaller(&set, &out.get(&l.hash).cloned()) {
                out.insert(l.hash, set);
            }
        }
        (out.into_iter())
            .map(|(h, set)| {
                let names = set
                    .iter()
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

/// One count: what Link holds, and each node's set so far.
struct Run<'a> {
    fewest: &'a Fewest,
    /// Copies held, by actor.
    held: Vec<u32>,
    /// Copies there are to find, by actor.
    pool: Vec<u32>,
    /// By source, what it gives when it's held back, by its number in
    /// [`Fewest::names`]: reaching it still leaves that to get or do.
    withheld: Vec<Option<u16>>,
    flags: HashSet<u32>,
    places: Vec<Option<Set>>,
    sources: Vec<Option<Set>>,
}

impl Run<'_> {
    /// Passes sets along edges and into sources until none gets smaller.
    fn settle(&mut self, world: &World) {
        let f = self.fewest;
        loop {
            let mut changed = false;
            let mut era_best: [Option<Set>; 2] = [None, None];
            for (p, set) in self.places.iter().enumerate() {
                let Some(set) = set else { continue };
                let best = &mut era_best[world.places[p].1 as usize];
                if smaller(set, best) {
                    *best = Some(set.clone());
                }
            }
            for (e, rule) in world.edges.iter().zip(&f.edges) {
                let (base, era) = match e.from {
                    Some(from) => (&self.places[from], world.places[from].1),
                    None => {
                        let era = world.places[e.to].1;
                        (&era_best[era as usize], era)
                    }
                };
                let Some(set) = base.as_ref().and_then(|b| self.cost(rule, era, b)) else {
                    continue;
                };
                if smaller(&set, &self.places[e.to]) {
                    self.places[e.to] = Some(set);
                    changed = true;
                }
            }
            for (i, s) in world.sources.iter().enumerate() {
                for &p in &s.places {
                    let era = world.places[p].1;
                    let Some(base) = &self.places[p] else {
                        continue;
                    };
                    let Some(mut set) = self.cost(&f.sources[i], era, base) else {
                        continue;
                    };
                    if let Some(a) = self.withheld[i] {
                        set = merge(&set, &vec![(a, 1)]);
                    }
                    if smaller(&set, &self.sources[i]) {
                        self.sources[i] = Some(set);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// `base` plus what `rule` still lacks in `era`, taking the cheapest
    /// way. `None` when nothing meets it yet.
    fn cost(&self, rule: &Rule, era: Era, base: &Set) -> Option<Set> {
        match rule {
            Rule::Always => Some(base.clone()),
            Rule::Never | Rule::Flag(None) => None,
            Rule::Era(e) => (*e == era).then(|| base.clone()),
            Rule::Flag(Some(h)) if self.flags.contains(h) => Some(base.clone()),
            Rule::Flag(Some(h)) => (self.fewest.by_flag.get(h)?.iter())
                .filter_map(|&s| self.sources[s].as_ref())
                .map(|s| merge(base, s))
                .min_by_key(size),
            Rule::Items(actors, count) => self.items(actors, *count, base),
            Rule::All(rules) => {
                let mut set = base.clone();
                for r in rules {
                    set = self.cost(r, era, &set)?;
                }
                Some(set)
            }
            Rule::Any(rules) => (rules.iter())
                .filter_map(|r| self.cost(r, era, base))
                .min_by_key(size),
        }
    }

    /// `base` plus the copies of `actors` it lacks to make `count`: found,
    /// or from the cheapest sources that give them.
    fn items(&self, actors: &[u16], count: u32, base: &Set) -> Option<Set> {
        let got: u32 = (actors.iter())
            .map(|&a| self.held[a as usize].saturating_add(copies(base, a)))
            .fold(0, u32::saturating_add);
        if got >= count {
            return Some(base.clone());
        }
        let missing = count - got;
        let found = |mut set: Set, mut need: u32| {
            for &a in actors {
                let room = self.pool[a as usize].saturating_sub(copies(&set, a));
                let take = room.min(need);
                if take > 0 {
                    add(&mut set, a, take);
                    need -= take;
                }
            }
            (need == 0).then_some(set)
        };
        let mut best = found(base.clone(), missing);
        // A source already reached is in what Link holds.
        let mut given: Vec<&Set> = (actors.iter())
            .flat_map(|&a| &self.fewest.by_item[a as usize])
            .filter_map(|&s| self.sources[s].as_ref())
            .filter(|s| !s.is_empty())
            .collect();
        given.sort_by_key(|s| size(s));
        let mut set = base.clone();
        for (k, s) in given.into_iter().take(missing as usize).enumerate() {
            set = merge(&set, s);
            let Some(with) = found(set.clone(), missing - k as u32 - 1) else {
                continue;
            };
            if smaller(&with, &best) {
                best = Some(with);
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "Item_FakeA";
    const B: &str = "Item_FakeB";
    const C: &str = "Item_FakeC";
    const E: &str = "Item_FakeEvent";
    const K: &str = "Item_FakeKey";
    const FLAG: &str = "#0f0f0f0f";

    fn item(a: &str) -> Need {
        items(a, 1)
    }

    fn items(a: &str, count: u32) -> Need {
        Need::Items {
            actors: vec![a.into()],
            count,
        }
    }

    fn at(hash: u64, place: usize, need: Need) -> Location {
        Location { hash, place, need }
    }

    /// A child hill, and a cave off it past `cave`, with `locations` and
    /// `sources`.
    fn hill(cave: Need, locations: Vec<Location>, sources: Vec<Source>) -> World {
        World {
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
            vias: vec![],
            moved: HashSet::new(),
            starts: Default::default(),
            locations,
            sources,
            obstacles: BTreeMap::new(),
            goal: vec![],
            start: 0,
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

    fn count(world: &World, have: &Have, pool: &[(&str, u32)]) -> HashMap<u64, Vec<String>> {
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
            to: 2,
            need: item(C),
            words: None,
        });
        assert_eq!(count(&world, &Have::default(), &[])[&1], [B, C]);
    }
}

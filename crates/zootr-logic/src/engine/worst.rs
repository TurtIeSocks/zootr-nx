//! The worst-order key calculator. Link may spend a dungeon's keys on
//! any door he stands at, so a part counts as reached with `k` keys only
//! when every order the worst player could spend them in leaves it in
//! reach. [`Graph::rules`] finds each part's fewest keys and words.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};

/// A set of a dungeon's words, one bit each.
pub type Words = u128;

/// The most words one dungeon's needs may name.
pub const MAX_WORDS: usize = Words::BITS as usize;

/// A set of a dungeon's locks, one bit each.
pub type Open = u64;

/// The most ways one node keeps. Past it the ways with the most words
/// go, which only makes its rule stricter.
const CAP: usize = 64;

/// A need over a dungeon's words, its locks and the flags its sources
/// set. There's no `not`: more of anything never shuts a way.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    True,
    False,
    Word(usize),
    Lock(usize),
    Flag(usize),
    All(Vec<Form>),
    Any(Vec<Form>),
}

/// A way from one node to another.
#[derive(Clone, Debug)]
pub struct Arc {
    pub from: usize,
    pub to: usize,
    pub need: Form,
}

/// A flag, set by reaching any node of `at` and meeting `need`.
#[derive(Clone, Debug)]
pub struct Source {
    pub at: Vec<usize>,
    pub need: Form,
    pub flag: usize,
}

/// A dungeon: its nodes (each part at each age), the ways between them,
/// and how many words, locks and flags their needs name.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub nodes: usize,
    pub starts: Vec<usize>,
    pub arcs: Vec<Arc>,
    pub sources: Vec<Source>,
    pub words: usize,
    pub locks: usize,
    pub flags: usize,
}

/// One way for a part to be safe: `keys` keys and every word of `words`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub keys: u32,
    pub words: Words,
}

/// What a part needs past its way in with every lock open: any one of
/// its pairs, or nothing safe at all when it has none. A pair's words
/// are those it asks past some way in, so none restates the way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    /// Whether any words reach it with every lock open. If not, it has no
    /// pairs and no keys are to blame.
    pub reached: bool,
    pub pairs: Vec<Pair>,
    /// With a key fewer than its pairs ask, the locks the worst player
    /// opens, in his order, before Link can't reach the part.
    pub worst: Option<Vec<usize>>,
}

impl Form {
    /// The locks it names.
    fn locks(&self) -> Open {
        match self {
            Form::Lock(l) => 1 << l,
            Form::All(fs) | Form::Any(fs) => fs.iter().fold(0, |o, f| o | f.locks()),
            _ => 0,
        }
    }

    /// Whether it names lock `l`.
    pub fn names(&self, l: usize) -> bool {
        self.locks() & 1 << l != 0
    }

    /// The flags it names.
    fn flags(&self, out: &mut Vec<usize>) {
        match self {
            Form::Flag(f) => out.push(*f),
            Form::All(fs) | Form::Any(fs) => fs.iter().for_each(|f| f.flags(out)),
            _ => {}
        }
    }

    fn met(&self, words: Words, open: Open, flags: &[bool]) -> bool {
        match self {
            Form::True => true,
            Form::False => false,
            Form::Word(w) => words & (1 << w) != 0,
            Form::Lock(l) => open & (1 << l) != 0,
            Form::Flag(f) => flags[*f],
            Form::All(fs) => fs.iter().all(|f| f.met(words, open, flags)),
            Form::Any(fs) => fs.iter().any(|f| f.met(words, open, flags)),
        }
    }

    /// The fewest-word sets that meet it, through `open` and holding the
    /// flags `flags` gives ways to.
    fn ways(&self, open: Open, flags: &[Vec<Words>]) -> Vec<Words> {
        match self {
            Form::True => vec![0],
            Form::False => vec![],
            Form::Word(w) => vec![1 << w],
            Form::Lock(l) => match open & (1 << l) {
                0 => vec![],
                _ => vec![0],
            },
            Form::Flag(f) => flags[*f].clone(),
            Form::All(fs) => (fs.iter()).fold(vec![0], |acc, f| both(&acc, &f.ways(open, flags))),
            Form::Any(fs) => minimal(fs.iter().flat_map(|f| f.ways(open, flags)).collect()),
        }
    }
}

/// The minimal sets of `sets`, fewest words first, at most [`CAP`].
fn minimal(mut sets: Vec<Words>) -> Vec<Words> {
    sets.sort_by_key(|s| (s.count_ones(), *s));
    sets.dedup();
    let mut out: Vec<Words> = Vec::new();
    for s in sets {
        if out.len() == CAP {
            break;
        }
        if out.iter().all(|o| o & s != *o) {
            out.push(s);
        }
    }
    out
}

/// The ways to meet both `a` and `b`.
fn both(a: &[Words], b: &[Words]) -> Vec<Words> {
    minimal(
        a.iter()
            .flat_map(|x| b.iter().map(move |y| x | y))
            .collect(),
    )
}

/// What updates what, so a node's or flag's new ways redo only the
/// arcs and sources that read it.
struct Index {
    /// Each node's arcs out, and the sources at it.
    out: Vec<(Vec<usize>, Vec<usize>)>,
    /// Each flag's readers: arcs, then sources.
    readers: Vec<(Vec<usize>, Vec<usize>)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Job {
    Arc(usize),
    Source(usize),
}

/// The arcs and sources to redo, each queued once.
struct Todo {
    jobs: VecDeque<Job>,
    queued: (Vec<bool>, Vec<bool>),
}

impl Todo {
    fn new(graph: &Graph) -> Self {
        let queued = (
            vec![false; graph.arcs.len()],
            vec![false; graph.sources.len()],
        );
        Self {
            jobs: VecDeque::new(),
            queued,
        }
    }

    fn push(&mut self, (arcs, sources): &(Vec<usize>, Vec<usize>)) {
        for &a in arcs {
            if !std::mem::replace(&mut self.queued.0[a], true) {
                self.jobs.push_back(Job::Arc(a));
            }
        }
        for &s in sources {
            if !std::mem::replace(&mut self.queued.1[s], true) {
                self.jobs.push_back(Job::Source(s));
            }
        }
    }

    fn pop(&mut self) -> Option<Job> {
        let job = self.jobs.pop_front()?;
        match job {
            Job::Arc(i) => self.queued.0[i] = false,
            Job::Source(i) => self.queued.1[i] = false,
        }
        Some(job)
    }
}

/// Adds `new` to `ways`, keeping the minimal: whether that changed it.
fn merge(ways: &mut Vec<Words>, new: Vec<Words>) -> bool {
    let merged = minimal([&ways[..], &new[..]].concat());
    let changed = merged != *ways;
    *ways = merged;
    changed
}

impl Graph {
    fn index(&self) -> Index {
        let mut out = vec![(Vec::new(), Vec::new()); self.nodes];
        let mut readers = vec![(Vec::new(), Vec::new()); self.flags];
        let mut named = Vec::new();
        for (i, a) in self.arcs.iter().enumerate() {
            out[a.from].0.push(i);
            named.clear();
            a.need.flags(&mut named);
            named.iter().for_each(|&f| readers[f].0.push(i));
        }
        for (i, s) in self.sources.iter().enumerate() {
            s.at.iter().for_each(|&n| out[n].1.push(i));
            named.clear();
            s.need.flags(&mut named);
            named.iter().for_each(|&f| readers[f].1.push(i));
        }
        Index { out, readers }
    }

    /// What Link reaches through `open`, holding `words`.
    pub fn reach(&self, words: Words, open: Open) -> Vec<bool> {
        let mut seen = vec![false; self.nodes];
        let mut flags = vec![false; self.flags];
        self.starts.iter().for_each(|&s| seen[s] = true);
        let mut grew = true;
        while grew {
            grew = false;
            for s in &self.sources {
                let at = s.at.iter().any(|&a| seen[a]);
                if !flags[s.flag] && at && s.need.met(words, open, &flags) {
                    flags[s.flag] = true;
                    grew = true;
                }
            }
            for a in &self.arcs {
                if seen[a.from] && !seen[a.to] && a.need.met(words, open, &flags) {
                    seen[a.to] = true;
                    grew = true;
                }
            }
        }
        seen
    }

    /// Each node's fewest keys when Link spends them well, holding
    /// `words`: the fewest locks any way to it opens. `None` where no
    /// keys reach it. Every set of locks is tried, smallest first: a
    /// dungeon has at most nine doors, and 16 is the most this takes.
    pub fn best(&self, words: Words) -> Vec<Option<u32>> {
        assert!(
            self.locks <= 16,
            "{} locks: too many sets to try",
            self.locks
        );
        let mut sets: Vec<Open> = (0..1 << self.locks).collect();
        sets.sort_by_key(|o| o.count_ones());
        let mut best = vec![None; self.nodes];
        for open in sets {
            if best.iter().all(Option::is_some) {
                break;
            }
            let seen = self.reach(words, open);
            for (b, _) in best.iter_mut().zip(seen).filter(|(b, s)| b.is_none() && *s) {
                *b = Some(open.count_ones());
            }
        }
        best
    }

    /// The locks on the arcs out of the nodes in `seen`.
    pub fn touched(&self, seen: &[bool]) -> Open {
        (self.arcs.iter())
            .filter(|a| seen[a.from])
            .fold(0, |o, a| o | a.need.locks())
    }

    /// Each node's fewest-word ways in through `open`.
    fn ways(&self, index: &Index, open: Open) -> Vec<Vec<Words>> {
        let mut node: Vec<Vec<Words>> = vec![Vec::new(); self.nodes];
        let mut flag: Vec<Vec<Words>> = vec![Vec::new(); self.flags];
        let mut todo = Todo::new(self);
        for &s in &self.starts {
            node[s] = vec![0];
            todo.push(&index.out[s]);
        }
        while let Some(job) = todo.pop() {
            match job {
                Job::Arc(i) => {
                    let a = &self.arcs[i];
                    let new = both(&node[a.from], &a.need.ways(open, &flag));
                    if merge(&mut node[a.to], new) {
                        todo.push(&index.out[a.to]);
                    }
                }
                Job::Source(i) => {
                    let s = &self.sources[i];
                    let at = minimal(s.at.iter().flat_map(|&n| node[n].clone()).collect());
                    let new = both(&at, &s.need.ways(open, &flag));
                    if merge(&mut flag[s.flag], new) {
                        todo.push(&index.readers[s.flag]);
                    }
                }
            }
        }
        node
    }

    /// Every set of locks the worst player holding `words` can have open
    /// with `keys` keys, each with the set before it and the lock he opened
    /// last.
    fn spends(&self, words: Words, keys: u32) -> HashMap<Open, Option<(Open, usize)>> {
        let mut seen = HashMap::from([(0, None)]);
        let mut todo: VecDeque<Open> = VecDeque::from([0]);
        while let Some(open) = todo.pop_front() {
            if open.count_ones() >= keys {
                continue;
            }
            let next = self.touched(&self.reach(words, open)) & !open;
            for l in (0..self.locks).filter(|l| next & (1 << l) != 0) {
                let child = open | 1 << l;
                if let Entry::Vacant(e) = seen.entry(child) {
                    e.insert(Some((open, l)));
                    todo.push_back(child);
                }
            }
        }
        seen
    }

    /// Whether Link holding `words` reaches no lock beyond those `open`.
    fn stuck(&self, words: Words, open: Open) -> bool {
        self.touched(&self.reach(words, open)) & !open == 0
    }

    /// Every set of locks the worst player holding `words` can end on with
    /// `keys` keys: each one spent, or no lock left in reach. He may hold a
    /// key until he holds more words, so a player holding `words` now could
    /// have spent his keys in any of these orders, and in no other.
    pub fn ends(&self, words: Words, keys: u32) -> Vec<Open> {
        self.ends_of(&self.spends(words, keys), words, keys)
    }

    /// [`Graph::ends`] among `spends`, fewest locks first.
    fn ends_of(
        &self,
        spends: &HashMap<Open, Option<(Open, usize)>>,
        words: Words,
        keys: u32,
    ) -> Vec<Open> {
        let mut ends: Vec<Open> = (spends.keys().copied())
            .filter(|&o| o.count_ones() == keys || self.stuck(words, o))
            .collect();
        ends.sort_unstable_by_key(|o| (o.count_ones(), *o));
        ends
    }

    /// The locks the worst player holding `words` opens with `keys` keys,
    /// in his order, to end with `node` out of Link's reach: `None` when
    /// every end leaves it in reach.
    pub fn worst(&self, words: Words, keys: u32, node: usize) -> Option<Vec<usize>> {
        let spends = self.spends(words, keys);
        let ends = self.ends_of(&spends, words, keys);
        let open = (ends.into_iter()).find(|&o| !self.reach(words, o)[node])?;
        Some(Self::order(&spends, open))
    }

    /// The nodes on each side of lock `l`'s door: the first way through it.
    pub fn door(&self, l: usize) -> Option<(usize, usize)> {
        let through = self.arcs.iter().find(|a| a.need.names(l))?;
        Some((through.from, through.to))
    }

    /// What Link reaches holding `words` whichever of `ends` the worst
    /// player left open.
    pub fn sure(&self, words: Words, ends: &[Open]) -> Vec<bool> {
        let mut sure = vec![true; self.nodes];
        for &open in ends {
            let reach = self.reach(words, open);
            sure.iter_mut().zip(reach).for_each(|(s, r)| *s &= r);
        }
        sure
    }

    /// The locks in `open`, in the order the worst player opened them.
    fn order(spends: &HashMap<Open, Option<(Open, usize)>>, mut open: Open) -> Vec<usize> {
        let mut out = Vec::new();
        while let Some(Some((before, l))) = spends.get(&open) {
            out.push(*l);
            open = *before;
        }
        out.reverse();
        out
    }

    /// Each node's rule with the dungeon's `keys` keys. The worst player
    /// holds every word at every age: he wastes keys wherever anyone could.
    pub fn rules(&self, keys: u32) -> Vec<Rule> {
        assert!(self.words <= MAX_WORDS, "{} words", self.words);
        let index = self.index();
        let spends = self.spends(Words::MAX, keys);
        let reached: HashMap<Open, Vec<bool>> = (spends.keys())
            .map(|&open| (open, self.reach(Words::MAX, open)))
            .collect();
        // The sets he can end on with each count of keys: out of keys, or
        // out of doors he can reach.
        let mut ends: Vec<Vec<Open>> = vec![Vec::new(); keys as usize + 1];
        for &open in spends.keys() {
            let spent = open.count_ones();
            match self.touched(&reached[&open]) & !open == 0 {
                true => (spent..=keys).for_each(|k| ends[k as usize].push(open)),
                false => ends[spent as usize].push(open),
            }
        }
        ends.iter_mut().for_each(|e| e.sort_unstable());
        let ways: HashMap<Open, Vec<Vec<Words>>> = (spends.keys())
            .map(|&open| (open, self.ways(&index, open)))
            .collect();
        let every = self.ways(
            &index,
            Open::MAX >> (Open::BITS as usize - self.locks.max(1)),
        );
        (0..self.nodes)
            .map(|p| {
                let ins = &every[p];
                let mut safe: Vec<Words> = Vec::new();
                let mut pairs: Vec<Pair> = Vec::new();
                for (k, ends) in ends.iter().enumerate() {
                    let now = (ends.iter()).fold(vec![0], |acc, open| match acc.is_empty() {
                        true => acc,
                        false => both(&acc, &ways[open][p]),
                    });
                    safe = minimal([safe, now].concat());
                    // What k keys ask past each way in, unless some ways
                    // were left out.
                    let past = match ins.len() < CAP {
                        true => (ins.iter()).fold(vec![0], |acc, way| {
                            both(&acc, &minimal(safe.iter().map(|s| s & !way).collect()))
                        }),
                        false => safe.clone(),
                    };
                    for words in past {
                        if pairs.iter().all(|q| q.words & words != q.words) {
                            let keys = k as u32;
                            pairs.push(Pair { keys, words });
                        }
                    }
                }
                let fewest = pairs.iter().map(|q| q.keys).min();
                let worst = fewest.filter(|&k| k > 0).and_then(|k| {
                    let lost = |o: &&Open| !reached[*o][p];
                    let open = ends[k as usize - 1].iter().find(lost)?;
                    Some(Self::order(&spends, *open))
                });
                Rule {
                    reached: !ins.is_empty(),
                    pairs,
                    worst,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Form::{All, Any, Lock, Word};

    fn arc(from: usize, to: usize, need: Form) -> Arc {
        Arc { from, to, need }
    }

    /// Both ways through each door.
    fn door(a: usize, b: usize, lock: usize) -> [Arc; 2] {
        [arc(a, b, Lock(lock)), arc(b, a, Lock(lock))]
    }

    fn graph(nodes: usize, locks: usize, words: usize, arcs: Vec<Arc>) -> Graph {
        let starts = vec![0];
        Graph {
            nodes,
            starts,
            arcs,
            words,
            locks,
            ..Graph::default()
        }
    }

    /// Each node's pairs, as (keys, words).
    fn pairs(rules: &[Rule]) -> Vec<Vec<(u32, Words)>> {
        let pair = |q: &Pair| (q.keys, q.words);
        rules
            .iter()
            .map(|r| r.pairs.iter().map(pair).collect())
            .collect()
    }

    #[test]
    fn a_chain_needs_a_key_a_door() {
        let g = graph(3, 2, 0, [door(0, 1, 0), door(1, 2, 1)].concat());
        assert_eq!(
            pairs(&g.rules(2)),
            [vec![(0, 0)], vec![(1, 0)], vec![(2, 0)]]
        );
    }

    #[test]
    fn a_room_needs_every_key_a_door_beside_it_could_take() {
        // Lock 1 is in reach without lock 0, so the worst player opens it
        // with the first key.
        let g = graph(3, 2, 0, [door(0, 1, 0), door(0, 2, 1)].concat());
        let rules = g.rules(2);
        assert_eq!(pairs(&rules), [vec![(0, 0)], vec![(2, 0)], vec![(2, 0)]]);
        assert_eq!(rules[1].worst, Some(vec![1]));
    }

    #[test]
    fn the_worst_order_for_a_room_ends_with_it_out_of_reach() {
        let g = graph(3, 2, 0, [door(0, 1, 0), door(0, 2, 1)].concat());
        // One key goes on either door, so each room is lost to the other's.
        assert_eq!(g.worst(0, 1, 1), Some(vec![1]));
        assert_eq!(g.worst(0, 1, 2), Some(vec![0]));
        assert_eq!(g.worst(0, 2, 1), None);
        assert_eq!(g.door(1), Some((0, 2)));
    }

    #[test]
    fn an_item_can_stand_in_for_a_key() {
        // Room 2, behind lock 1, has a Hookshot way into room 1.
        let arcs = [&door(0, 1, 0)[..], &door(0, 2, 1), &[arc(2, 1, Word(0))]].concat();
        let g = graph(3, 2, 1, arcs);
        assert_eq!(pairs(&g.rules(2))[1], [(1, 1), (2, 0)]);
    }

    #[test]
    fn a_door_only_its_far_side_reaches_takes_no_key_until_reached() {
        // A drop past lock 1's door, which opens from room 2 alone.
        let arcs = vec![
            arc(0, 1, Lock(0)),
            arc(0, 3, Form::True),
            arc(2, 3, Lock(1)),
        ];
        let g = graph(4, 2, 0, arcs);
        assert_eq!(pairs(&g.rules(2))[1], [(1, 0)]);
    }

    #[test]
    fn a_key_wasted_at_one_age_counts_against_the_other() {
        // Nodes 0 and 1 are the child's, 2 and 3 the adult's.
        let mut g = graph(4, 2, 0, vec![arc(0, 1, Lock(0)), arc(2, 3, Lock(1))]);
        g.starts = vec![0, 2];
        assert_eq!(pairs(&g.rules(1))[3], []);
        assert_eq!(pairs(&g.rules(2))[3], [(2, 0)]);
    }

    /// Spent well, keys go only on the doors the shortest way crosses:
    /// a room past one door of two asks one, where the worst player
    /// wastes a key on the other first.
    #[test]
    fn spent_well_a_room_asks_only_the_doors_on_its_way() {
        let arcs = [door(0, 1, 0), door(0, 2, 1), door(1, 3, 2)].concat();
        let g = graph(4, 3, 0, arcs);
        assert_eq!(g.best(0), [Some(0), Some(1), Some(1), Some(2)]);
        assert_eq!(pairs(&g.rules(3))[3], [(3, 0)]);
        let shut = graph(2, 0, 0, vec![arc(0, 1, Form::False)]);
        assert_eq!(shut.best(0), [Some(0), None]);
    }

    #[test]
    fn a_flag_set_past_a_door_opens_what_it_gates() {
        // Room 1's switch opens room 0's bars to room 2.
        let mut g = graph(3, 1, 0, vec![arc(0, 1, Lock(0)), arc(0, 2, Form::Flag(0))]);
        g.flags = 1;
        g.sources = vec![Source {
            at: vec![1],
            need: Form::True,
            flag: 0,
        }];
        assert_eq!(pairs(&g.rules(1))[2], [(1, 0)]);
    }

    /// Every set the worst player holding `words` can end on with `keys`,
    /// one spend order at a time.
    fn ends(g: &Graph, words: Words, keys: u32, open: Open, out: &mut Vec<Open>) {
        let next = g.touched(&g.reach(words, open)) & !open;
        if open.count_ones() == keys || next == 0 {
            return out.push(open);
        }
        for l in (0..g.locks).filter(|l| next & (1 << l) != 0) {
            ends(g, words, keys, open | 1 << l, out);
        }
    }

    fn random(rng: &mut zootr_game::rng::Rng) -> Graph {
        let mut below = |n: usize| rng.below(n as u64) as usize;
        let (nodes, locks, words) = (3 + below(4), 1 + below(3), below(3));
        let need = |below: &mut dyn FnMut(usize) -> usize| {
            let word = |b: &mut dyn FnMut(usize) -> usize| match words {
                0 => Form::True,
                n => Word(b(n)),
            };
            match below(7) {
                0 => Form::True,
                1 => word(below),
                2 | 3 => Lock(below(locks)),
                4 => All(vec![Lock(below(locks)), word(below)]),
                5 => Any(vec![Lock(below(locks)), word(below)]),
                _ => Form::Flag(0),
            }
        };
        let count = nodes + below(2 * nodes);
        let arcs = (0..count)
            .map(|_| {
                let (from, to) = (below(nodes), below(nodes));
                arc(from, to, need(&mut below))
            })
            .collect();
        let mut g = graph(nodes, locks, words, arcs);
        // One switch, somewhere: a flag no source sets is never held.
        g.flags = 1;
        let at = vec![below(nodes)];
        g.sources = vec![Source {
            at,
            need: need(&mut below),
            flag: 0,
        }];
        g
    }

    #[test]
    fn the_rules_agree_with_every_spend_order() {
        let mut rng = zootr_game::rng::Rng::new(7);
        for _ in 0..1000 {
            let g = random(&mut rng);
            let all = g.locks as u32;
            let rules = g.rules(all);
            for keys in 0..=all {
                // The rules' worst player holds every word, the sim's Link's.
                let every = |words: Words| {
                    let mut out = Vec::new();
                    ends(&g, words, keys, 0, &mut out);
                    out
                };
                let worst = every(Words::MAX);
                for words in 0..(1 << g.words) as Words {
                    let mut found = g.ends(words, keys);
                    let mut out = every(words);
                    found.sort_unstable();
                    out.sort_unstable();
                    out.dedup();
                    assert_eq!(found, out, "{g:?}\n{keys} keys, words {words:b}");
                    let reach = |ends: &[Open]| -> Vec<Vec<bool>> {
                        ends.iter().map(|&o| g.reach(words, o)).collect()
                    };
                    let (mine, reach) = (reach(&out), reach(&worst));
                    let open = g.reach(words, Open::MAX);
                    let sure = g.sure(words, &found);
                    for (p, rule) in rules.iter().enumerate() {
                        let mine = mine.iter().all(|r| r[p]);
                        assert_eq!(sure[p], mine, "{g:?}\nnode {p}, {keys} keys");
                        let safe = reach.iter().all(|r| r[p]);
                        let said = open[p]
                            && (rule.pairs.iter())
                                .any(|q| q.keys <= keys && q.words & words == q.words);
                        assert_eq!(said, safe, "{g:?}\nnode {p}, {keys} keys, words {words:b}");
                    }
                }
            }
        }
    }
}

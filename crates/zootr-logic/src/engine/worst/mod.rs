//! The worst-order key calculator. Link may spend a dungeon's keys on
//! any door he stands at, so a part counts as reached with `k` keys only
//! when every order the worst player could spend them in leaves it in
//! reach. [`Graph::rules`] finds each part's fewest keys and words.
//!
//! Where a dungeon's water has levels, the level lasts as an open lock
//! does ([`State`]): the worst player may leave it at any he can set, and
//! Link comes back in at the one it was left at.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};

mod spends;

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
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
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
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Arc {
    pub from: usize,
    pub to: usize,
    pub need: Form,
}

/// A flag, set by reaching any node of `at` and meeting `need`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Source {
    pub at: Vec<usize>,
    pub need: Form,
    pub flag: usize,
}

/// A dungeon: its nodes (each part at each age), the ways between them,
/// and how many words, locks and flags their needs name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Graph {
    pub nodes: usize,
    /// Where Link comes in, at each level.
    pub starts: Vec<usize>,
    /// The words coming in at each of `starts` asks: the age Link stands
    /// there at, where a rule may credit him only with what that age
    /// takes. Empty where coming in asks none.
    pub entry: Vec<Words>,
    pub arcs: Vec<Arc>,
    pub sources: Vec<Source>,
    pub words: usize,
    pub locks: usize,
    pub flags: usize,
    /// The level each node stands at, where the dungeon's water has
    /// levels: empty where it has one. A new game's is level 0. An arc
    /// between two levels sets the water to the level it lands at.
    pub level: Vec<usize>,
    /// The group each node is of, where several stand for one place (a
    /// part's copies at the levels that hold the same things): Link at
    /// any of them is at them all. Empty where each is its own.
    pub alike: Vec<usize>,
    /// The keys that lie inside, each by the flag its sources set: Link
    /// takes it where he sets that, with every other key of that flag (a
    /// ring's). No need reads such a flag. The keys Link brings in are a
    /// count apart.
    pub keys: Vec<usize>,
}

/// What lasts of a dungeon: its open locks, the level its water stands
/// at, and which of the keys lying inside were taken. Link comes in at
/// that level's starts whenever he likes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct State {
    pub open: Open,
    pub level: usize,
    pub found: Open,
}

impl State {
    /// `open` at the level a new game has, no key taken.
    pub fn of(open: Open) -> Self {
        Self {
            open,
            ..Self::default()
        }
    }

    /// How many of `brought` keys and those taken inside are still in
    /// hand.
    pub fn in_hand(self, brought: u32) -> u32 {
        (brought + self.found.count_ones()).saturating_sub(self.open.count_ones())
    }
}

/// How the worst player keeps Link from a part: the locks he opens, in
/// his order, and the level he leaves the water at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lost {
    pub locks: Vec<usize>,
    pub level: usize,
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
    /// With a key fewer than its pairs ask, how the worst player leaves
    /// the part out of Link's reach.
    pub worst: Option<Lost>,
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

    /// It, naming word `to` wherever it names word `from`.
    pub fn renamed(&self, from: usize, to: usize) -> Form {
        let each = |fs: &[Form]| fs.iter().map(|f| f.renamed(from, to)).collect();
        match self {
            Form::Word(w) if *w == from => Form::Word(to),
            Form::All(fs) => Form::All(each(fs)),
            Form::Any(fs) => Form::Any(each(fs)),
            f => f.clone(),
        }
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

/// The ways to meet at least `count` of `each`.
fn at_least(count: usize, each: &[Vec<Words>]) -> Vec<Words> {
    // The ways to meet each count of those so far.
    let mut met = vec![Vec::new(); count + 1];
    met[0] = vec![0];
    for ways in each {
        for j in (1..=count).rev() {
            let with = both(&met[j - 1], ways);
            met[j] = minimal([std::mem::take(&mut met[j]), with].concat());
        }
    }
    met.swap_remove(count)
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

/// `per`, a value for each node, with each node's joined to those of
/// the nodes of its group in `groups`: each its own where that's empty.
fn joined<T: Clone>(groups: &[usize], per: &mut [T], join: impl Fn(&mut T, &T)) {
    let mut of: HashMap<usize, T> = HashMap::new();
    for (v, &group) in per.iter().zip(groups) {
        match of.entry(group) {
            Entry::Occupied(mut e) => join(e.get_mut(), v),
            Entry::Vacant(e) => drop(e.insert(v.clone())),
        }
    }
    for (v, group) in per.iter_mut().zip(groups) {
        *v = of[group].clone();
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

    /// The level `node` stands at.
    fn level(&self, node: usize) -> usize {
        self.level.get(node).copied().unwrap_or(0)
    }

    /// Link comes in at `level`: its starts are in `seen`.
    fn enter(&self, level: usize, seen: &mut [bool]) {
        for &s in self.starts.iter().filter(|&&s| self.level(s) == level) {
            seen[s] = true;
        }
    }

    /// Grows `seen` and `flags` by what Link holding `words` reaches
    /// through `open`. With `across` he sets the water too, and comes in
    /// again at each level he sets it to.
    fn spread(
        &self,
        words: Words,
        open: Open,
        seen: &mut [bool],
        flags: &mut [bool],
        across: bool,
    ) {
        let mut grew = true;
        while grew {
            grew = false;
            for s in &self.sources {
                let at = s.at.iter().any(|&a| seen[a]);
                if !flags[s.flag] && at && s.need.met(words, open, flags) {
                    flags[s.flag] = true;
                    grew = true;
                }
            }
            for a in &self.arcs {
                let (from, to) = (self.level(a.from), self.level(a.to));
                let stays = across || from == to;
                if seen[a.from] && !seen[a.to] && stays && a.need.met(words, open, flags) {
                    seen[a.to] = true;
                    self.enter(to, seen);
                    grew = true;
                }
            }
        }
    }

    /// `per`, a value for each node, with each node's joined to those of
    /// the nodes it's alike.
    fn alike<T: Clone>(&self, per: &mut [T], join: impl Fn(&mut T, &T)) {
        joined(&self.alike, per, join);
    }

    /// Where Link can be from `at`, holding `words`: [`Graph::reach`],
    /// and each node alike one he reaches.
    fn stands(&self, words: Words, at: State) -> Vec<bool> {
        let mut seen = self.reach(words, at);
        self.alike(&mut seen, |a, b| *a |= *b);
        seen
    }

    /// What Link reaches from `at`, holding `words`: he sets no flag the
    /// worst player may have left unset, and the water to any level he
    /// can.
    pub fn reach(&self, words: Words, at: State) -> Vec<bool> {
        self.reached(words, at).0
    }

    /// [`Graph::reach`], and the flags Link sets on his way.
    fn reached(&self, words: Words, at: State) -> (Vec<bool>, Vec<bool>) {
        let mut seen = vec![false; self.nodes];
        self.enter(at.level, &mut seen);
        let mut flags = vec![false; self.flags];
        self.spread(words, at.open, &mut seen, &mut flags, true);
        (seen, flags)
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
            let seen = self.reach(words, State::of(open));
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

    /// Each node's fewest-word ways in from `at`, as [`Graph::reach`]
    /// reaches it.
    fn ways(&self, index: &Index, at: State) -> Vec<Vec<Words>> {
        self.ways_to(index, at).0
    }

    /// The words coming in at start `i` asks ([`Graph::entry`]).
    fn entry(&self, i: usize) -> Words {
        self.entry.get(i).copied().unwrap_or(0)
    }

    /// [`Graph::ways`], and each flag's fewest-word ways to set it.
    fn ways_to(&self, index: &Index, at: State) -> (Vec<Vec<Words>>, Vec<Vec<Words>>) {
        let mut node: Vec<Vec<Words>> = vec![Vec::new(); self.nodes];
        let mut flag: Vec<Vec<Words>> = vec![Vec::new(); self.flags];
        let mut todo = Todo::new(self);
        let starts = |level: usize| {
            let at = move |(_, s): &(usize, &usize)| self.level(**s) == level;
            self.starts.iter().enumerate().filter(at)
        };
        for (i, &s) in starts(at.level) {
            node[s] = vec![self.entry(i)];
            todo.push(&index.out[s]);
        }
        while let Some(job) = todo.pop() {
            match job {
                Job::Arc(i) => {
                    let a = &self.arcs[i];
                    let new = both(&node[a.from], &a.need.ways(at.open, &flag));
                    if !merge(&mut node[a.to], new) {
                        continue;
                    }
                    todo.push(&index.out[a.to]);
                    // At another level, he comes in again by any way to it.
                    let level = self.level(a.to);
                    let again = |(_, s): &(usize, &usize)| level != at.level && **s != a.to;
                    for (i, &s) in starts(level).filter(again) {
                        let back = both(&node[a.to], &[self.entry(i)]);
                        if merge(&mut node[s], back) {
                            todo.push(&index.out[s]);
                        }
                    }
                }
                Job::Source(i) => {
                    let s = &self.sources[i];
                    let at_any = minimal(s.at.iter().flat_map(|&n| node[n].clone()).collect());
                    let new = both(&at_any, &s.need.ways(at.open, &flag));
                    if merge(&mut flag[s.flag], new) {
                        todo.push(&index.readers[s.flag]);
                    }
                }
            }
        }
        (node, flag)
    }

    /// The nodes on each side of lock `l`'s door: the first way through it.
    pub fn door(&self, l: usize) -> Option<(usize, usize)> {
        let through = self.arcs.iter().find(|a| a.need.names(l))?;
        Some((through.from, through.to))
    }

    /// Each node's rule with `keys` of the dungeon's keys brought in,
    /// beside those that lie inside. The worst player holds every word at
    /// every age: he wastes keys wherever anyone could.
    pub fn rules(&self, keys: u32) -> Vec<Rule> {
        assert!(self.words <= MAX_WORDS, "{} words", self.words);
        let index = self.index();
        // What he can leave with each count of keys brought in.
        let spends: Vec<spends::Spends> = (0..=keys).map(|k| self.spends(Words::MAX, k)).collect();
        let lefts: Vec<Vec<State>> = spends.iter().map(Self::left_of).collect();
        let any = |a: &[Words], b: &[Words]| minimal([a, b].concat());
        // Each node's ways in from what he left, the ways to a door still
        // shut, and the ways to take each key that lies inside. The keys
        // he took change none of them.
        let place = |at: &State| (at.open, at.level);
        let (mut ways, mut stands) = (HashMap::new(), HashMap::new());
        for at in lefts.iter().flatten() {
            if let Entry::Vacant(e) = ways.entry(place(at)) {
                let (mut held, flags) = self.ways_to(&index, *at);
                let shut = |a: &&Arc| a.need.locks() & !at.open != 0;
                let doors = (self.arcs.iter().filter(shut)).flat_map(|a| held[a.from].clone());
                let doors = minimal(doors.collect());
                let takes: Vec<Vec<Words>> = self.keys.iter().map(|f| flags[*f].clone()).collect();
                self.alike(&mut held, |a, b| *a = any(a, b));
                e.insert((held, doors, takes));
                stands.insert(place(at), self.stands(Words::MAX, *at));
            }
        }
        // The words that go on from each, with `k` keys brought in: a
        // state is left with a key in hand only by whoever reaches no
        // door still shut from it, and with a key lying in reach by no
        // one. The worst player's own words may be more than Link's, and
        // where the water has levels the state he goes on to may not
        // hold what this one does.
        let on = |at: &State, k: u32| {
            let (_, doors, takes) = &ways[&place(at)];
            match self.level.is_empty() {
                // He took every key in reach, so Link holds those his own
                // words take: a key in hand is one more than the doors.
                true => {
                    let spent = at.open.count_ones() + 1;
                    both(doors, &at_least(spent.saturating_sub(k) as usize, takes))
                }
                false => {
                    let lying = (0..self.keys.len()).filter(|i| at.found & (1 << i) == 0);
                    let take = minimal(lying.flat_map(|i| takes[i].clone()).collect());
                    match at.in_hand(k) > 0 {
                        true => any(&take, doors),
                        false => take,
                    }
                }
            }
        };
        let mut ends: Vec<Vec<(State, Vec<Words>)>> = (lefts.iter().zip(0..))
            .map(|(left, k)| left.iter().map(|at| (*at, on(at, k))).collect())
            .collect();
        ends.iter_mut().for_each(|e| e.sort_unstable());
        let every = self.ways(
            &index,
            State::of(Open::MAX >> (Open::BITS as usize - self.locks.max(1))),
        );
        let entries = self.entry.iter().fold(0, |all, e| all | e);
        (0..self.nodes)
            .map(|p| {
                let ins = &every[p];
                // Coming in as every way to it does restates the way.
                let own = ins.iter().fold(entries, |own, way| own & way);
                // Safe with k keys is safe with every count from k up: a
                // key more shuts a way where it sets the water.
                let mut above = vec![0];
                let mut safe: Vec<Vec<Words>> = (ends.iter().rev())
                    .map(|ends| {
                        for (at, on) in ends {
                            if above.is_empty() {
                                break;
                            }
                            above = both(&above, &any(&ways[&place(at)].0[p], on));
                        }
                        above.clone()
                    })
                    .collect();
                safe.reverse();
                let mut pairs: Vec<Pair> = Vec::new();
                for (k, safe) in safe.iter().enumerate() {
                    // What k keys ask past each way in, unless some ways
                    // were left out.
                    let past = match ins.len() < CAP {
                        true => (ins.iter()).fold(vec![0], |acc, way| {
                            both(&acc, &minimal(safe.iter().map(|s| s & !way).collect()))
                        }),
                        false => safe.clone(),
                    };
                    for words in past.into_iter().map(|words| words & !own) {
                        if pairs.iter().all(|q| q.words & words != q.words) {
                            let keys = k as u32;
                            pairs.push(Pair { keys, words });
                        }
                    }
                }
                let fewest = pairs.iter().map(|q| q.keys).min();
                // The worst player's own ends: those he goes on from with
                // no words.
                let worst = fewest.filter(|&k| k > 0).and_then(|k| {
                    let k = k as usize - 1;
                    let lost =
                        |(at, on): &&(State, Vec<Words>)| on.is_empty() && !stands[&place(at)][p];
                    let (at, _) = ends[k].iter().find(lost)?;
                    Some(Self::lost(&spends[k], *at))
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

    pub(super) fn arc(from: usize, to: usize, need: Form) -> Arc {
        Arc { from, to, need }
    }

    /// Both ways through each door.
    pub(super) fn door(a: usize, b: usize, lock: usize) -> [Arc; 2] {
        [arc(a, b, Lock(lock)), arc(b, a, Lock(lock))]
    }

    pub(super) fn graph(nodes: usize, locks: usize, words: usize, arcs: Vec<Arc>) -> Graph {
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

    pub(super) fn lost(locks: &[usize], level: usize) -> Option<Lost> {
        let locks = locks.to_vec();
        Some(Lost { locks, level })
    }

    /// Each node's pairs, as (keys, words).
    pub(super) fn pairs(rules: &[Rule]) -> Vec<Vec<(u32, Words)>> {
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
        assert_eq!(rules[1].worst, lost(&[1], 0));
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
    /// one spend order at a time, and in `passed` each he comes by.
    fn ends(
        g: &Graph,
        (words, keys): (Words, u32),
        open: Open,
        out: &mut Vec<Open>,
        passed: &mut Vec<Open>,
    ) {
        passed.push(open);
        let next = g.touched(&g.reach(words, State::of(open))) & !open;
        if open.count_ones() == keys || next == 0 {
            return out.push(open);
        }
        for l in (0..g.locks).filter(|l| next & (1 << l) != 0) {
            ends(g, (words, keys), open | 1 << l, out, passed);
        }
    }

    pub(super) fn random(rng: &mut zootr_game::rng::Rng) -> Graph {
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
                    let (mut out, mut passed) = (Vec::new(), Vec::new());
                    ends(&g, (words, keys), 0, &mut out, &mut passed);
                    (out, passed)
                };
                let (_, passed) = every(Words::MAX);
                for words in 0..(1 << g.words) as Words {
                    // What the worst player leaves Link: each set he
                    // comes by is one, unless Link has a key to spend and
                    // a door in reach to spend it on.
                    let stuck = |o: Open| g.touched(&g.reach(words, State::of(o))) & !o == 0;
                    let left = |&&o: &&Open| o.count_ones() == keys || stuck(o);
                    let worst: Vec<Open> = passed.iter().filter(left).copied().collect();
                    let mut found = g.ends(words, keys, keys);
                    let (out, _) = every(words);
                    let mut out: Vec<State> = out.into_iter().map(State::of).collect();
                    found.sort_unstable();
                    out.sort_unstable();
                    out.dedup();
                    assert_eq!(found, out, "{g:?}\n{keys} keys, words {words:b}");
                    let reach = |ends: &mut dyn Iterator<Item = State>| -> Vec<Vec<bool>> {
                        ends.map(|at| g.reach(words, at)).collect()
                    };
                    let mine = reach(&mut out.iter().copied());
                    let reach = reach(&mut worst.iter().copied().map(State::of));
                    let open = g.reach(words, State::of(Open::MAX));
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

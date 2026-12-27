//! The worst player's play ([`super`]): every stand he comes to with his
//! keys, what each leaves behind, and what Link is sure of whichever he
//! left.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use super::{Graph, Lost, Open, State, Words, joined};

/// Where the worst player stands: what he has left so far, the flags he
/// set on his way, and the node a change of level put him at.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Stand {
    at: State,
    flags: Vec<bool>,
    from: Option<usize>,
}

/// Each stand the worst player comes to, in his order, with the one
/// before it by index and the lock he opened to get there, if any.
pub(super) type Spends = Vec<(Stand, Option<(usize, Option<usize>)>)>;

impl Graph {
    /// What the worst player holding `words` reaches where he stands,
    /// the water left as it is, and the flags he holds by then.
    pub(super) fn within(&self, words: Words, stand: &Stand) -> (Vec<bool>, Vec<bool>) {
        let mut seen = vec![false; self.nodes];
        self.enter(stand.at.level, &mut seen);
        stand.from.into_iter().for_each(|n| seen[n] = true);
        let mut flags = stand.flags.clone();
        self.spread(words, stand.at.open, &mut seen, &mut flags, false);
        (seen, flags)
    }

    /// The keys lying inside, beyond those taken by `at`, that the
    /// player who set `flags` takes.
    pub(super) fn lying(&self, at: State, flags: &[bool]) -> Open {
        let keys = self.keys.iter().enumerate();
        keys.filter(|(k, flag)| at.found & (1 << k) == 0 && flags[**flag])
            .fold(0, |found, (k, _)| found | 1 << k)
    }

    /// Every stand the worst player holding `words` comes to with `keys`
    /// keys brought in: at each he opens a lock he reaches, takes a key
    /// that lies in reach, or sets the water to another level. The flags
    /// he set come with him where the water has levels, since a level he
    /// left may be where he set them. With one level each is still
    /// Link's to set, so none does.
    pub(super) fn spends(&self, words: Words, keys: u32) -> Spends {
        let none = || vec![false; self.flags];
        let first = Stand {
            at: State::default(),
            flags: none(),
            from: None,
        };
        let mut known = HashMap::from([(first.clone(), 0)]);
        let mut stands: Spends = vec![(first, None)];
        let mut next = 0;
        while next < stands.len() {
            let stand = stands[next].0.clone();
            let (seen, flags) = self.within(words, &stand);
            let (at, held) = (stand.at, || match self.level.is_empty() {
                true => none(),
                false => flags.clone(),
            });
            let mut moves: Vec<(Stand, Option<usize>)> = Vec::new();
            let lying = self.lying(at, &flags);
            let took = |found: Open| {
                let at = State { found, ..at };
                (
                    Stand {
                        at,
                        flags: held(),
                        from: stand.from,
                    },
                    None,
                )
            };
            // With one level a key in reach stays in reach, so he takes
            // them all before his next move: whoever holds his words
            // would. Where the water has levels he may set it first, and
            // leave a key behind, but for those one flag gives with it:
            // a ring's come together.
            let with = |k: usize| {
                let ring = (0..self.keys.len()).filter(|&i| self.keys[i] == self.keys[k]);
                ring.fold(0, |keys, i| keys | 1 << i) & lying
            };
            let mut each: Vec<Open> = (0..self.keys.len()).map(with).collect();
            each.retain(|keys| *keys != 0);
            each.sort_unstable();
            each.dedup();
            let waits = self.level.is_empty() && lying != 0;
            match waits {
                true => moves.push(took(at.found | lying)),
                false => moves.extend(each.into_iter().map(|keys| took(at.found | keys))),
            }
            for a in (self.arcs.iter()).filter(|a| seen[a.from] && self.level(a.to) != at.level) {
                if a.need.met(words, at.open, &flags) {
                    let at = State {
                        level: self.level(a.to),
                        ..at
                    };
                    let from = Some(a.to);
                    let flags = held();
                    moves.push((Stand { at, flags, from }, None));
                }
            }
            let locks = match at.in_hand(keys) > 0 && !waits {
                true => self.touched(&seen) & !at.open,
                false => 0,
            };
            for l in (0..self.locks).filter(|l| locks & (1 << l) != 0) {
                let at = State {
                    open: at.open | 1 << l,
                    ..at
                };
                let (flags, from) = (held(), stand.from);
                moves.push((Stand { at, flags, from }, Some(l)));
            }
            for (child, lock) in moves {
                if let Entry::Vacant(e) = known.entry(child.clone()) {
                    e.insert(stands.len());
                    stands.push((child, Some((next, lock))));
                }
            }
            next += 1;
        }
        stands
    }

    /// What the worst player holding `words` can leave with `held` keys:
    /// each one spent, or no lock left in reach. He may hold a key until
    /// he holds more words, so a player holding `words` now could have
    /// spent his keys in any of these orders, and in no other.
    ///
    /// Where the water has levels a key more can shut a way, by setting
    /// the water where the next door stays shut. Link may come by more
    /// before he is back, so every count from `held` to the dungeon's
    /// `all` is the worst player's there.
    pub fn ends(&self, words: Words, held: u32, all: u32) -> Vec<State> {
        self.ends_of(&self.spends(words, self.most(held, all)), words, held)
    }

    /// The most keys the worst player spends where Link holds `held` of
    /// the dungeon's `all` ([`Graph::ends`]).
    pub(super) fn most(&self, held: u32, all: u32) -> u32 {
        match self.level.is_empty() {
            true => held,
            false => all.max(held),
        }
    }

    /// Every state the worst player holding `words` comes to with `keys`
    /// keys brought in.
    pub fn left(&self, words: Words, keys: u32) -> Vec<State> {
        Self::left_of(&self.spends(words, keys))
    }

    /// What `spends` leaves, each once, fewest locks first.
    pub(super) fn left_of(spends: &Spends) -> Vec<State> {
        let mut left: Vec<State> = spends.iter().map(|(s, _)| s.at).collect();
        left.sort_unstable_by_key(|s| (s.open.count_ones(), *s));
        left.dedup();
        left
    }

    /// [`Graph::ends`] among `spends`, fewest locks first.
    pub(super) fn ends_of(&self, spends: &Spends, words: Words, held: u32) -> Vec<State> {
        let mut ends = Self::left_of(spends);
        ends.retain(|&s| self.ended(words, s, held));
        ends
    }

    /// Whether Link holding `words`, with `held` keys brought in, is done
    /// at `at`: no key lying in his reach, and no key in hand or no lock
    /// in reach to spend one on.
    fn ended(&self, words: Words, at: State, held: u32) -> bool {
        let mut seen = vec![false; self.nodes];
        self.enter(at.level, &mut seen);
        let mut flags = vec![false; self.flags];
        self.spread(words, at.open, &mut seen, &mut flags, true);
        let stuck = self.touched(&seen) & !at.open == 0;
        self.lying(at, &flags) == 0 && (at.in_hand(held) == 0 || stuck)
    }

    /// How the worst player holding `words` comes to the first of his
    /// ends that `lost` names, with `held` of the dungeon's `all` keys:
    /// `None` when it names none.
    pub fn worst(
        &self,
        words: Words,
        held: u32,
        all: u32,
        lost: impl Fn(State) -> bool,
    ) -> Option<Lost> {
        let spends = self.spends(words, self.most(held, all));
        let ends = self.ends_of(&spends, words, held);
        Some(Self::lost(&spends, ends.into_iter().find(|&s| lost(s))?))
    }

    /// What Link reaches holding `words` whichever of `ends` the worst
    /// player left, a node alike one he reaches being as good.
    pub fn sure(&self, words: Words, ends: &[State]) -> Vec<bool> {
        self.sure_as(words, ends, &self.alike)
    }

    /// [`Graph::sure`] with each node as good as those of its group in
    /// `groups` instead: each its own where that's empty.
    pub fn sure_as(&self, words: Words, ends: &[State], groups: &[usize]) -> Vec<bool> {
        let mut sure = vec![true; self.nodes];
        for &at in ends {
            let mut reach = self.reach(words, at);
            joined(groups, &mut reach, |a, b| *a |= *b);
            sure.iter_mut().zip(reach).for_each(|(s, r)| *s &= r);
        }
        sure
    }

    /// How the worst player came to leave `at`, by his first way there.
    pub(super) fn lost(spends: &Spends, at: State) -> Lost {
        let mut locks = Vec::new();
        let mut stand = spends.iter().position(|(s, _)| s.at == at);
        while let Some((before, lock)) = stand.and_then(|i| spends[i].1) {
            locks.extend(lock);
            stand = Some(before);
        }
        locks.reverse();
        let level = at.level;
        Lost { locks, level }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Form::{self, Lock, Word};
    use super::super::tests::{arc, door, graph, lost, pairs, random};
    use super::super::{Open, Source};
    use super::*;

    #[test]
    fn the_worst_order_for_a_room_ends_with_it_out_of_reach() {
        let g = graph(3, 2, 0, [door(0, 1, 0), door(0, 2, 1)].concat());
        // One key goes on either door, so each room is lost to the other's.
        let worst = |keys, node: usize| g.worst(0, keys, 2, |at| !g.sure(0, &[at])[node]);
        assert_eq!(worst(1, 1), lost(&[1], 0));
        assert_eq!(worst(1, 2), lost(&[0], 0));
        assert_eq!(worst(2, 1), None);
        assert_eq!(g.door(1), Some((0, 2)));
    }

    /// A temple whose water a new game finds high (level 0). Anyone sets
    /// it low (1) from the start. Lock 0 at the low water is in the way
    /// to what sets it midway (2), and lock 1 there to what sets it high
    /// again. Lock 2 is a door off the high water. Nodes 0 to 2 are where
    /// Link comes in at each level.
    fn tide() -> Graph {
        let arcs = vec![
            arc(0, 1, Form::True),
            arc(1, 3, Lock(0)),
            arc(3, 2, Form::True),
            arc(2, 4, Lock(1)),
            arc(4, 0, Form::True),
            arc(0, 5, Lock(2)),
        ];
        let mut g = graph(6, 3, 0, arcs);
        g.starts = vec![0, 1, 2];
        g.level = vec![0, 1, 2, 1, 2, 0];
        g
    }

    #[test]
    fn a_key_more_can_leave_the_water_where_the_next_door_stays_shut() {
        let g = tide();
        // With no key the water is high or low, and Link sets it low.
        assert!(g.sure(0, &g.ends(0, 0, 0))[1]);
        // One key opens lock 0 and sets the water midway, for good.
        assert!(!g.sure(0, &g.ends(0, 1, 1))[1]);
        // So he's sure of it only once no count he may hold loses it.
        assert!(!g.sure(0, &g.ends(0, 0, 3))[1]);
        let rules = g.rules(3);
        let all = |n| vec![vec![(3, 0)]; n];
        // Two keys get Link to the middle water whichever doors they're on.
        assert_eq!(pairs(&rules), [all(2), vec![vec![(2, 0)]], all(3)].concat());
        assert_eq!(rules[1].worst, lost(&[2, 0], 2));
    }

    #[test]
    fn keys_in_hand_past_a_door_only_more_words_reach_count_for_nothing() {
        // The water is high at 0, low at 1 and midway at 2 and 3. Lock 0
        // sets it low, where only word 0 sets it midway.
        let arcs = vec![
            arc(0, 2, Form::True),
            arc(0, 1, Lock(0)),
            arc(1, 2, Word(0)),
            arc(2, 3, Lock(1)),
        ];
        let mut g = graph(4, 2, 1, arcs);
        (g.starts, g.level) = (vec![0, 1, 2], vec![0, 1, 2, 2]);
        // Without the word a key leaves Link at the low water for good,
        // however many more he holds: the worst player with every word
        // goes on to lock 1, and Link can't.
        assert!(!g.sure(0, &g.ends(0, 2, 2))[2]);
        assert_eq!(pairs(&g.rules(2))[2], [(0, 1)]);
    }

    #[test]
    fn the_nodes_alike_stand_for_each_other() {
        let mut g = tide();
        // Where Link comes in holds the same things at every level.
        g.alike = vec![0, 0, 0, 1, 2, 3];
        let rules = pairs(&g.rules(3));
        assert_eq!(rules[..3], vec![vec![(0, 0)]; 3]);
        assert_eq!(rules[3..], vec![vec![(3, 0)]; 3]);
        assert_eq!(
            g.sure(0, &g.ends(0, 1, 3)),
            [true, true, true, false, false, false]
        );
    }

    #[test]
    fn a_flag_set_at_a_level_he_left_still_holds() {
        // The switch at the start opens bars at the lower water, where
        // nothing sets the water back.
        let arcs = vec![
            arc(0, 1, Form::True),
            arc(1, 2, Form::Flag(0)),
            arc(2, 3, Lock(0)),
        ];
        let mut g = graph(4, 1, 0, arcs);
        (g.starts, g.level, g.flags) = (vec![0, 1], vec![0, 1, 1, 1], 1);
        g.sources = vec![Source {
            at: vec![0],
            need: Form::True,
            flag: 0,
        }];
        let ends = g.ends(0, 1, 1);
        let low = State {
            open: 1,
            level: 1,
            found: 0,
        };
        assert!(ends.contains(&low), "{ends:?}");
        // Link can't count on the switch once the water is down.
        assert!(!g.sure(0, &ends)[2]);
    }

    /// Exact play of a graph by one player holding `words` and `keys`
    /// keys brought in, a move at a time: he walks an arc, opens a lock
    /// on one, sets a flag (a key lying inside is one), or comes in again
    /// at his level. A state is the locks open, the flags set and the
    /// node he stands at, as one number.
    struct Exact<'g> {
        g: &'g Graph,
        words: Words,
        keys: u32,
    }

    impl Exact<'_> {
        fn id(&self, open: Open, flags: usize, at: usize) -> usize {
            ((open as usize) << self.g.flags | flags) * self.g.nodes + at
        }

        fn moves(&self, state: usize) -> Vec<usize> {
            let g = self.g;
            let (at, rest) = (state % g.nodes, state / g.nodes);
            let (flags, open) = (rest & ((1 << g.flags) - 1), (rest >> g.flags) as Open);
            let held: Vec<bool> = (0..g.flags).map(|f| flags & 1 << f != 0).collect();
            let mut out: Vec<usize> = (g.starts.iter())
                .filter(|&&s| g.level(s) == g.level(at))
                .map(|&s| self.id(open, flags, s))
                .collect();
            for a in g.arcs.iter().filter(|a| a.from == at) {
                if a.need.met(self.words, open, &held) {
                    out.push(self.id(open, flags, a.to));
                }
                let shut = (0..g.locks).filter(|&l| a.need.names(l) && open & 1 << l == 0);
                let found = g.keys.iter().filter(|&&f| held[f]).count() as u32;
                let spare = open.count_ones() < self.keys + found;
                out.extend(
                    shut.filter(|_| spare)
                        .map(|l| self.id(open | 1 << l, flags, at)),
                );
            }
            let set = (g.sources.iter())
                .filter(|s| s.at.contains(&at) && s.need.met(self.words, open, &held));
            out.extend(set.map(|s| self.id(open, flags | 1 << s.flag, at)));
            out
        }

        fn all(&self) -> Vec<Vec<usize>> {
            let count = (1 << (self.g.locks + self.g.flags)) * self.g.nodes;
            (0..count).map(|s| self.moves(s)).collect()
        }

        /// The states play comes to from a new game.
        fn states(&self) -> Vec<usize> {
            let moves = self.all();
            let mut seen = vec![false; moves.len()];
            let new = (self.g.starts.iter()).filter(|&&s| self.g.level(s) == 0);
            let mut todo: Vec<usize> = new.map(|&s| self.id(0, 0, s)).collect();
            while let Some(s) = todo.pop() {
                if !std::mem::replace(&mut seen[s], true) {
                    todo.extend(&moves[s]);
                }
            }
            (0..seen.len()).filter(|&s| seen[s]).collect()
        }

        /// The nodes play reaches from each state, a bit each.
        fn reach(&self) -> Vec<u64> {
            let moves = self.all();
            let mut reach: Vec<u64> = (0..moves.len()).map(|s| 1 << (s % self.g.nodes)).collect();
            let mut grew = true;
            while grew {
                grew = false;
                for (s, to) in moves.iter().enumerate() {
                    let new = to.iter().fold(reach[s], |r, &t| r | reach[t]);
                    grew |= new != reach[s];
                    reach[s] = new;
                }
            }
            reach
        }
    }

    /// [`random`] with its nodes over two or three levels, node 0 at a
    /// new game's, and a start at each level that has a node. Half of
    /// them group their nodes as alike.
    fn leveled(rng: &mut zootr_game::rng::Rng) -> Graph {
        let mut g = random(rng);
        let levels = 2 + rng.below(2) as usize;
        g.level = (0..g.nodes)
            .map(|n| n.min(1) * rng.below(levels as u64) as usize)
            .collect();
        g.starts = (0..levels)
            .filter_map(|l| g.level.iter().position(|&x| x == l))
            .collect();
        if rng.below(2) == 0 {
            g.alike = (0..g.nodes)
                .map(|_| rng.below(g.nodes as u64) as usize)
                .collect();
        }
        g
    }

    /// What the calculator calls sure in `g`, no order of exact play
    /// loses: it may ask more than exact play does, never less.
    fn no_play_loses(g: &Graph) {
        let all = g.locks as u32;
        let rules = g.rules(all);
        for keys in 0..=all {
            let player = |words| Exact { g, words, keys };
            let worst = player(Words::MAX).states();
            for words in 0..(1 << g.words) as Words {
                let reach = player(words).reach();
                // Link at any node alike `p` is as good as at `p`.
                let like = |p: usize| match g.alike.is_empty() {
                    true => 1 << p,
                    false => (0..g.nodes)
                        .filter(|&n| g.alike[n] == g.alike[p])
                        .fold(0u64, |m, n| m | 1 << n),
                };
                let kept =
                    |states: &[usize], p: usize| states.iter().all(|&s| reach[s] & like(p) != 0);
                let (mine, open) = (player(words).states(), g.reach(words, State::of(Open::MAX)));
                let sure = g.sure(words, &g.ends(words, keys, all));
                for (p, rule) in rules.iter().enumerate() {
                    let said = open[p]
                        && (rule.pairs.iter())
                            .any(|q| q.keys <= keys && q.words & words == q.words);
                    let at = format!("{g:?}\nnode {p}, {keys} keys, words {words:b}");
                    assert!(!sure[p] || kept(&mine, p), "the sim: {at}");
                    assert!(!said || kept(&worst, p), "the rules: {at}");
                }
            }
        }
    }

    #[test]
    fn what_is_sure_across_levels_no_play_loses() {
        let mut rng = zootr_game::rng::Rng::new(11);
        (0..1000).for_each(|_| no_play_loses(&leveled(&mut rng)));
    }

    /// A key lies at `node`, for whoever meets `need` there.
    fn lie(g: &mut Graph, node: usize, need: Form) {
        g.sources.push(Source {
            at: vec![node],
            need,
            flag: g.flags,
        });
        g.keys.push(g.flags);
        g.flags += 1;
    }

    #[test]
    fn a_key_behind_its_own_door_is_never_taken() {
        let mut g = graph(2, 1, 0, door(0, 1, 0).to_vec());
        lie(&mut g, 1, Form::True);
        assert_eq!(pairs(&g.rules(0)), [vec![(0, 0)], vec![]]);
        // One brought in opens it.
        assert_eq!(pairs(&g.rules(1))[1], [(1, 0)]);
    }

    #[test]
    fn two_keys_open_two_doors_in_either_order() {
        let doors = || [door(0, 1, 0), door(0, 2, 1)].concat();
        let mut g = graph(3, 2, 0, doors());
        lie(&mut g, 0, Form::True);
        lie(&mut g, 0, Form::True);
        assert_eq!(pairs(&g.rules(0)), vec![vec![(0, 0)]; 3]);
        // With the second key past the first door, the other door takes
        // the first key and room 1 is lost. Room 2 isn't: past door 0 the
        // second key has nowhere else to go.
        let mut g = graph(3, 2, 0, doors());
        lie(&mut g, 0, Form::True);
        lie(&mut g, 1, Form::True);
        assert_eq!(pairs(&g.rules(0)), [vec![(0, 0)], vec![], vec![(0, 0)]]);
    }

    #[test]
    fn a_key_the_other_age_takes_is_no_key_of_this_ones() {
        // The child's hall has a key, and locks 0 and 1 to rooms 1 and
        // 2. The second key lies at the adult's door, room 3, which
        // leads nowhere.
        let mut g = graph(4, 2, 2, [door(0, 1, 0), door(0, 2, 1)].concat());
        g.starts = vec![0, 3];
        lie(&mut g, 0, Form::True);
        lie(&mut g, 3, Form::True);
        // Where a door asks no age, the adult's key is the child's.
        assert_eq!(pairs(&g.rules(0)), vec![vec![(0, 0)]; 4]);
        // Each door asks its age, words 0 and 1: a room past a lock asks
        // the adult's too, and neither door asks its own again.
        g.entry = vec![1, 2];
        let (open, both) = (vec![(0, 0)], vec![(0, 2)]);
        assert_eq!(pairs(&g.rules(0)), [open.clone(), both.clone(), both, open]);
    }

    #[test]
    fn a_key_takes_what_its_check_asks() {
        // The key at the start is behind word 0.
        let mut g = graph(2, 1, 1, door(0, 1, 0).to_vec());
        lie(&mut g, 0, Word(0));
        assert_eq!(pairs(&g.rules(1))[1], [(0, 1), (1, 0)]);
    }

    #[test]
    fn a_key_that_shows_once_a_flag_is_set_takes_what_setting_it_asks() {
        // The key at the start shows once flag 0 is set there, behind
        // word 0: a chest in a room to clear.
        let mut g = graph(2, 1, 1, door(0, 1, 0).to_vec());
        let (at, need, flag) = (vec![0], Word(0), g.flags);
        g.sources.push(Source { at, need, flag });
        g.flags += 1;
        lie(&mut g, 0, Form::Flag(flag));
        assert_eq!(pairs(&g.rules(1))[1], [(0, 1), (1, 0)]);
    }

    #[test]
    fn a_key_can_be_left_behind_where_the_water_has_levels() {
        // Anyone sets the water low for good, where lock 0 is. The key
        // lies at the high water.
        let mut g = graph(3, 1, 0, vec![arc(0, 1, Form::True), arc(1, 2, Lock(0))]);
        lie(&mut g, 0, Form::True);
        let one = g.clone();
        (g.starts, g.level) = (vec![0, 1], vec![0, 1, 1]);
        assert_eq!(pairs(&g.rules(0))[2], []);
        // With one level the key stays in reach, so he takes it first.
        assert_eq!(pairs(&one.rules(0))[2], [(0, 0)]);
    }

    #[test]
    fn a_ring_is_taken_whole_where_the_water_has_levels() {
        // Lock 0 is before the water's switch and lock 1 past it, at the
        // low water. The keys lie at the high water's entrance.
        let arcs = || {
            vec![
                arc(0, 1, Lock(0)),
                arc(1, 2, Form::True),
                arc(3, 2, Lock(0)),
                arc(2, 4, Lock(1)),
            ]
        };
        let leveled = |g: &mut Graph| (g.starts, g.level) = (vec![0, 3], vec![0, 0, 1, 1, 1]);
        // One at a time, he takes one through lock 0 and leaves the other
        // above the water.
        let mut g = graph(5, 2, 0, arcs());
        lie(&mut g, 0, Form::True);
        lie(&mut g, 0, Form::True);
        leveled(&mut g);
        assert_eq!(pairs(&g.rules(0))[4], []);
        // A ring's two come together.
        let mut g = graph(5, 2, 0, arcs());
        lie(&mut g, 0, Form::True);
        g.keys.push(g.keys[0]);
        leveled(&mut g);
        assert_eq!(pairs(&g.rules(0))[4], [(0, 0)]);
    }

    /// [`random`], or [`leveled`] every other time, with one or two keys
    /// lying inside: each at a node, behind a word or a lock at times,
    /// and at times a ring of two.
    fn keyed(rng: &mut zootr_game::rng::Rng, levels: bool) -> Graph {
        let mut g = match levels {
            true => leveled(rng),
            false => random(rng),
        };
        for _ in 0..1 + rng.below(2) {
            let mut below = |n: usize| rng.below(n as u64) as usize;
            let need = match (below(4), g.words) {
                (2, 1..) => Word(below(g.words)),
                (3, _) => Lock(below(g.locks)),
                _ => Form::True,
            };
            let (node, ring) = (below(g.nodes), below(3) == 0);
            lie(&mut g, node, need);
            g.keys.extend(ring.then_some(g.flags - 1));
        }
        g
    }

    #[test]
    fn what_is_sure_with_keys_lying_inside_no_play_loses() {
        let mut rng = zootr_game::rng::Rng::new(13);
        (0..1000).for_each(|i| no_play_loses(&keyed(&mut rng, i % 2 == 1)));
    }
}

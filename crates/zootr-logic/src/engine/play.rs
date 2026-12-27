//! Playing the world: what Link reaches with what he has, round by round.

use std::collections::{BTreeSet, HashMap, HashSet};

use zootr_game::world::Era;

use super::*;

/// What Link has past the graph's own edges, by where he stands and
/// what he holds: more places he stands at, and places whose checks
/// alone are in his reach.
#[derive(Default)]
pub struct Past {
    pub at: Vec<usize>,
    pub checks: Vec<usize>,
}

impl Graph {
    /// Grow `seen` to every place reachable with `have`, among the places
    /// `inside` keeps, never by the edges `skip` names.
    fn grow(&self, seen: &mut [bool], have: &Have, inside: &dyn Fn(usize) -> bool, skip: &[usize]) {
        let mut grew = true;
        while grew {
            grew = false;
            let eras = self.stood(seen);
            for (i, e) in self.edges.iter().enumerate() {
                if seen[e.to] || !inside(e.to) || skip.contains(&i) {
                    continue;
                }
                if self.crossed(e, seen, eras, have) {
                    seen[e.to] = true;
                    grew = true;
                }
            }
        }
    }

    /// Whether any of the places `seen` is in each era.
    fn stood(&self, seen: &[bool]) -> [bool; 2] {
        let mut eras = [false; 2];
        for (i, _) in seen.iter().enumerate().filter(|(_, s)| **s) {
            eras[self.places[i].1 as usize] = true;
        }
        eras
    }

    /// Whether Link holding `have` at the places `seen`, some in each of
    /// `eras`, walks `edge`.
    fn crossed(&self, edge: &Edge, seen: &[bool], eras: [bool; 2], have: &Have) -> bool {
        let (from, era) = match edge.from {
            Some(f) => (seen[f], self.places[f].1),
            None => {
                let era = self.places[edge.to].1;
                (eras[era as usize], era)
            }
        };
        from && edge.need.met(have, era)
    }

    /// Whether Link holding `have` at the places `seen` walks `edge`,
    /// wherever it leads.
    pub fn crosses(&self, edge: &Edge, seen: &[bool], have: &Have) -> bool {
        self.crossed(edge, seen, self.stood(seen), have)
    }

    /// Collect everything reachable from `START`, starting with `start`,
    /// with `items` at the checks that hold them, round by round.
    pub fn play(&self, start: &Have, items: &HashMap<u64, &str>) -> Play {
        self.play_in(&[self.start], &|_| true, &|_| true, start, items)
    }

    /// [`Graph::play`] from the places `from`, never leaving the places
    /// `inside` keeps (a dungeon's rooms or an area's maps, for `logic
    /// sample`), and taking only the sources `sources` keeps.
    pub fn play_in(
        &self,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
        sources: &dyn Fn(&Source) -> bool,
        start: &Have,
        items: &HashMap<u64, &str>,
    ) -> Play {
        let none = |_: &[bool], _: &Have| Past::default();
        (self.play_by(from, inside, sources, &[], &none, start, items)).0
    }

    /// [`Graph::play_in`] with what `past` gives past the graph's own
    /// edges, and by the end the places Link stands at, then those whose
    /// checks he reaches.
    pub fn play_past(
        &self,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
        past: &dyn Fn(&[bool], &Have) -> Past,
        start: &Have,
        items: &HashMap<u64, &str>,
    ) -> (Play, [Vec<bool>; 2]) {
        self.play_by(from, inside, &|_| true, &[], past, start, items)
    }

    /// What Link reaches from `from` alone with `start` and nothing at the
    /// checks, with the places he sees: how far a start lets him go. Never
    /// by the edges `skip` names.
    pub fn reach_from(&self, from: usize, skip: &[usize], start: &Have) -> (Play, Vec<bool>) {
        let none = |_: &[bool], _: &Have| Past::default();
        let nothing = HashMap::new();
        let (play, _) = self.play_by(&[from], &|_| true, &|_| true, skip, &none, start, &nothing);
        let mut seen = vec![false; self.places.len()];
        seen[from] = true;
        self.grow(&mut seen, &play.have, &|_| true, skip);
        (play, seen)
    }

    /// [`Graph::play_past`], taking only the sources `sources` keeps
    /// and never by the edges `skip` names.
    #[allow(clippy::too_many_arguments)]
    fn play_by(
        &self,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
        sources: &dyn Fn(&Source) -> bool,
        skip: &[usize],
        past: &dyn Fn(&[bool], &Have) -> Past,
        start: &Have,
        items: &HashMap<u64, &str>,
    ) -> (Play, [Vec<bool>; 2]) {
        let mut have = start.clone();
        let mut seen = vec![false; self.places.len()];
        from.iter().for_each(|&f| seen[f] = true);
        let mut near = seen.clone();
        let (mut reached, mut sourced) = (HashSet::new(), vec![false; self.sources.len()]);
        // An item's sources that share a name are its copies, each at a
        // place with its own need: one item, taken once.
        let mut taken: HashSet<&str> = HashSet::new();
        let mut first = vec![None; self.locations.len()];
        let mut rounds = Vec::new();
        loop {
            self.grow(&mut seen, &have, inside, skip);
            let more = past(&seen, &have);
            more.checks.into_iter().for_each(|p| near[p] = true);
            let stood = |p: usize| !std::mem::replace(&mut seen[p], true);
            if more.at.into_iter().map(stood).fold(false, |a, b| a | b) {
                continue;
            }
            let mut round = Vec::new();
            for (i, l) in self.locations.iter().enumerate() {
                let (era, at) = (self.places[l.place].1, seen[l.place] || near[l.place]);
                if first[i].is_none() && at && l.need.met(&have, era) {
                    first[i] = Some(rounds.len());
                    if reached.insert(l.hash) {
                        round.push(Got::Check(l.hash));
                    }
                }
            }
            for (i, s) in self.sources.iter().enumerate() {
                let here = |&p: &usize| seen[p] && s.need.met(&have, self.places[p].1);
                if !sourced[i] && sources(s) && s.places.iter().any(here) {
                    sourced[i] = true;
                    if s.gives == Gives::Flag || taken.insert(&s.name) {
                        round.push(Got::Source(i));
                    }
                }
            }
            if round.is_empty() {
                break;
            }
            for got in &round {
                match got {
                    Got::Check(h) => items.get(h).into_iter().for_each(|i| have.add(i)),
                    Got::Source(i) => {
                        let s = &self.sources[*i];
                        have.gain(&s.item, s.gives);
                    }
                }
            }
            rounds.push(round);
        }
        near.iter_mut().zip(&seen).for_each(|(n, s)| *n |= *s);
        let play = Play {
            have,
            rounds,
            reached,
            first,
        };
        (play, [seen, near])
    }

    /// The age each one-age check in `reached` needs something done at
    /// first: the other era, when withholding every source whose places
    /// are all in that era loses the check. Starts with `start`, nothing
    /// at the checks.
    pub fn firsts(&self, start: &Have, reached: &HashSet<u64>) -> HashMap<u64, Era> {
        self.firsts_in(start, reached, &|_| true)
    }

    /// [`Graph::firsts`], taking only the sources `sources` keeps.
    pub fn firsts_in(
        &self,
        start: &Have,
        reached: &HashSet<u64>,
        sources: &dyn Fn(&Source) -> bool,
    ) -> HashMap<u64, Era> {
        let without = |era: Era| {
            let keep =
                |s: &Source| sources(s) && !s.places.iter().all(|&p| self.places[p].1 == era);
            let play = self.play_in(&[self.start], &|_| true, &keep, start, &HashMap::new());
            play.reached
        };
        let reached_without = [without(Era::Child), without(Era::Adult)];
        let mut eras: HashMap<u64, BTreeSet<Era>> = HashMap::new();
        for l in &self.locations {
            let era = self.places[l.place].1;
            let copy = eras.entry(l.hash).or_default();
            if l.need.possible(era) {
                copy.insert(era);
            }
        }
        let other = |era: Era| match era {
            Era::Child => Era::Adult,
            Era::Adult => Era::Child,
        };
        (eras.into_iter())
            .filter(|(h, _)| reached.contains(h))
            .filter_map(|(h, eras)| {
                let only = *eras.first().filter(|_| eras.len() == 1)?;
                let first = other(only);
                (!reached_without[first as usize].contains(&h)).then_some((h, first))
            })
            .collect()
    }

    /// Which places are reachable with `have`, without collecting anything.
    pub fn seen(&self, have: &Have) -> Vec<bool> {
        self.seen_in(&[self.start], &|_| true, have)
    }

    /// [`Graph::seen`] from the places `from`, never leaving the places
    /// `inside` keeps.
    pub fn seen_in(
        &self,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
        have: &Have,
    ) -> Vec<bool> {
        let mut seen = vec![false; self.places.len()];
        from.iter().for_each(|&f| seen[f] = true);
        self.grow(&mut seen, have, inside, &[]);
        seen
    }

    /// The places `inside` keeps in `era` that a way in from a place it
    /// doesn't keep lands at, among the edges `from_ok` takes by their
    /// (from, to): where `logic sample` enters an area.
    pub fn arrivals(
        &self,
        era: Era,
        inside: &dyn Fn(usize) -> bool,
        from_ok: &dyn Fn(usize, usize) -> bool,
    ) -> Vec<usize> {
        let mut out: Vec<usize> = (self.edges.iter())
            .filter(|e| e.from.is_some_and(|f| !inside(f) && from_ok(f, e.to)))
            .filter(|e| inside(e.to) && self.places[e.to].1 == era)
            .map(|e| e.to)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every place reachable with `have`, without collecting anything.
    pub fn reach(&self, have: &Have) -> BTreeSet<&Place> {
        let reached = self.places.iter().zip(self.seen(have)).filter(|(_, s)| *s);
        reached.map(|(p, _)| p).collect()
    }

    /// Whether only a child (`Some(true)`) or only an adult can get the
    /// check at `hash`: the eras of its copies whose rule anything could
    /// meet there. `None` when both can, or logic can't tell.
    pub fn only_child(&self, hash: u64) -> Option<bool> {
        let eras = self.eras(hash, Need::possible)?;
        match eras.len() {
            1 => eras.first().map(|e| *e == Era::Child),
            _ => None,
        }
    }

    /// Whether logic has the check at `hash` but no item or flag gets
    /// Link to it at either age, like a child's copy that needs the Iron
    /// Boots.
    pub fn never(&self, hash: u64) -> bool {
        self.eras(hash, Need::ever)
            .is_some_and(|eras| eras.is_empty())
    }

    /// The eras whose copy of the check at `hash` has a rule `could`
    /// meet. `None` when logic has no copy of it.
    fn eras(&self, hash: u64, could: fn(&Need, Era) -> bool) -> Option<BTreeSet<Era>> {
        let mut copies = (self.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| (l, self.places[l.place].1))
            .peekable();
        copies.peek()?;
        Some(
            copies
                .filter(|(l, era)| could(&l.need, *era))
                .map(|(_, era)| era)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_flag_is_held_once_its_room_is_reached() {
        let place: Place = ("FakeRoom_Child".into(), Era::Child);
        let flag = "#1a2b3c4d";
        let world = Graph {
            places: vec![place],
            locations: vec![Location {
                hash: 1,
                place: 0,
                need: Need::Flag(flag.into()),
                words: None,
                more: None,
                also: vec![],
            }],
            sources: vec![Source {
                name: "Fake Room Unlocked".into(),
                places: vec![0],
                item: flag.into(),
                gives: Gives::Flag,
                need: Need::Always,
                words: None,
            }],
            ..Default::default()
        };
        let play = world.play(&Have::default(), &HashMap::new());
        assert!(play.reached.contains(&1));
        assert!(play.have.flags().contains(flag) && play.have.items.is_empty());
        assert_eq!(play.rounds.len(), 2, "the flag first, then the check");
    }

    /// An item's source standing at two places, each with its own need, is
    /// one item: a play takes the copy it reaches first, and not the other.
    #[test]
    fn an_items_source_at_two_places_is_taken_once() {
        let place = |name: &str, era| (name.to_owned(), era);
        let copy = |at| Source {
            name: "Fake Spider".into(),
            places: vec![at],
            item: "Fake_Token".into(),
            gives: Gives::Item,
            need: Need::Always,
            words: None,
        };
        let world = Graph {
            places: vec![
                place("FakeHill_Child", Era::Child),
                place("FakeHill_Adult", Era::Adult),
            ],
            edges: vec![Edge {
                from: Some(0),
                to: 1,
                need: Need::Always,
                words: None,
            }],
            sources: vec![copy(0), copy(1)],
            ..Default::default()
        };
        let play = world.play(&Have::default(), &HashMap::new());
        assert_eq!(play.have.items.get("Fake_Token"), Some(&1));
        let other = Source {
            name: "Fake Other Spider".into(),
            ..copy(1)
        };
        let world = Graph {
            sources: vec![copy(0), other],
            ..world
        };
        let play = world.play(&Have::default(), &HashMap::new());
        assert_eq!(play.have.items.get("Fake_Token"), Some(&2));
    }

    /// A child hill, its adult copy behind a flag, an adult cave open to
    /// all, and a child nook behind the flag too. Check 1 is in the adult
    /// hill, 2 in the cave, 3 in both the adult hill and the nook. The
    /// flag's sources are at `flag_at`.
    fn hill(flag_at: &[usize]) -> Graph {
        let flag = "#0f0f0f0f";
        let place = |name: &str, era| (name.to_owned(), era);
        let edge = |to, need| Edge {
            from: Some(0),
            to,
            need,
            words: None,
        };
        let at = |hash, place| Location {
            hash,
            place,
            need: Need::Always,
            words: None,
            more: None,
            also: vec![],
        };
        Graph {
            places: vec![
                place("FakeHill_Child", Era::Child),
                place("FakeHill_Adult", Era::Adult),
                place("FakeCave_Adult", Era::Adult),
                place("FakeNook_Child", Era::Child),
            ],
            edges: vec![
                edge(1, Need::Flag(flag.into())),
                edge(2, Need::Always),
                edge(3, Need::Flag(flag.into())),
            ],
            locations: vec![at(1, 1), at(2, 2), at(3, 1), at(3, 3)],
            sources: (flag_at.iter())
                .map(|&p| Source {
                    name: "Fake Flag".into(),
                    places: vec![p],
                    item: flag.into(),
                    gives: Gives::Flag,
                    need: Need::Always,
                    words: None,
                })
                .collect(),
            ..Default::default()
        }
    }

    /// A vale's two child places and its adult map, and a hill beside it
    /// in each era. The hill's ways in land on the vale's floor, a warp
    /// lands on its ledge, and the ledge is a climb from the floor.
    fn vale() -> Graph {
        let place = |name: &str, era| (name.to_owned(), era);
        let edge = |from, to| Edge {
            from,
            to,
            need: Need::Always,
            words: None,
        };
        Graph {
            places: vec![
                place("FakeVale_Child", Era::Child),
                place("FakeVale_Child#fake-ledge", Era::Child),
                place("FakeHill_Child", Era::Child),
                place("FakeVale_Adult", Era::Adult),
                place("FakeHill_Adult", Era::Adult),
            ],
            edges: vec![
                edge(Some(2), 0),
                edge(Some(0), 2),
                edge(Some(0), 1),
                edge(None, 1),
                edge(Some(4), 3),
            ],
            locations: vec![(1, 1), (2, 2), (3, 3)]
                .into_iter()
                .map(|(hash, place)| Location {
                    hash,
                    place,
                    need: Need::Always,
                    words: None,
                    more: None,
                    also: vec![],
                })
                .collect(),
            start: 2,
            ..Default::default()
        }
    }

    #[test]
    fn an_area_is_entered_where_ways_in_from_outside_land() {
        let world = vale();
        let inside = |p: usize| world.places[p].0.starts_with("FakeVale");
        assert_eq!(
            world.arrivals(Era::Child, &inside, &|_, _| true),
            vec![0],
            "not the warp's ledge"
        );
        assert_eq!(world.arrivals(Era::Adult, &inside, &|_, _| true), vec![3]);
        let play = world.play_in(
            &[0, 3],
            &inside,
            &|_| true,
            &Have::default(),
            &HashMap::new(),
        );
        assert_eq!(
            play.reached,
            HashSet::from([1, 3]),
            "both eras, never the hill"
        );
    }

    #[test]
    fn an_adult_check_past_a_child_flag_needs_the_child_first() {
        let world = hill(&[0]);
        let play = world.play(&Have::default(), &HashMap::new());
        assert!([1, 2, 3].iter().all(|h| play.reached.contains(h)));
        let firsts = world.firsts(&Have::default(), &play.reached);
        assert_eq!(firsts, HashMap::from([(1, Era::Child)]));
    }

    #[test]
    fn a_flag_an_adult_can_set_too_needs_no_child_first() {
        let world = hill(&[0, 2]);
        let play = world.play(&Have::default(), &HashMap::new());
        assert!(world.firsts(&Have::default(), &play.reached).is_empty());
        let none = world.firsts(&Have::default(), &HashSet::new());
        assert!(none.is_empty(), "only reached checks");
    }
}

//! Which item opened which check: each round of a playthrough collects the
//! checks the items new at the end of the round before let Link reach.

use std::collections::{HashMap, HashSet, VecDeque};

use super::{Gives, Got, Graph, Have, Play};

/// What opened a check: the check whose item did, an event, or the start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opener {
    Check(u64),
    Event(String),
    Start,
}

/// How a check needs its opener, in the spoiler's words: `All` where
/// losing it loses the check, `Any` for one of several alternatives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    All,
    Any,
}

/// One check and what opened it.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub check: u64,
    pub by: Vec<(Opener, Need)>,
}

/// Something a round collected that a rule reads: a check's item or a
/// source's item or flag.
#[derive(Clone)]
struct Gain<'a> {
    opener: Opener,
    item: &'a str,
    gives: Gives,
}

impl Gain<'_> {
    fn give(&self, have: &mut Have) {
        match self.gives {
            Gives::Item => have.add(self.item),
            Gives::Flag => have.set(self.item),
        }
    }

    /// Two gains of one item or flag, whose removals are one reach.
    fn key(&self) -> &str {
        self.item
    }
}

/// What opened each check `play` collected, `items` at the checks that
/// hold them and `start` held from the beginning. Round 0's open from the
/// start. A later round's need each item new at the end of the round
/// before whose loss loses them, or, where no single loss does, any of
/// those items that opens them alone, or any of them where none does.
pub fn opened(world: &Graph, start: &Have, items: &HashMap<u64, &str>, play: &Play) -> Vec<Opened> {
    let mentioned = world.items();
    let gains: Vec<Vec<Gain>> = (play.rounds.iter())
        .map(|round| {
            let gain = |got: &Got| match *got {
                Got::Check(h) => (items.get(&h))
                    .filter(|i| mentioned.contains(**i))
                    .map(|&item| Gain {
                        opener: Opener::Check(h),
                        item,
                        gives: Gives::Item,
                    }),
                Got::Source(i) => {
                    let s = &world.sources[i];
                    Some(Gain {
                        opener: Opener::Event(s.name.clone()),
                        item: &s.item,
                        gives: s.gives,
                    })
                }
            };
            round.iter().filter_map(gain).collect()
        })
        .collect();
    // One reach per round and new item: what the round's checks are
    // without it, every other gain before the round held.
    let removals: Vec<(usize, &str)> = (1..play.rounds.len())
        .flat_map(|r| {
            let mut keys: Vec<&str> = gains[r - 1].iter().map(Gain::key).collect();
            keys.sort_unstable();
            keys.dedup();
            keys.into_iter().map(move |k| (r, k))
        })
        .collect();
    // The round's checks a reach with `have` misses.
    let missed = |r: usize, have: &Have| {
        let reached = reached(world, have);
        let checks = play.rounds[r].iter().filter_map(|g| match g {
            Got::Check(h) => Some(*h),
            Got::Source(_) => None,
        });
        checks
            .filter(|h| !reached.contains(h))
            .collect::<HashSet<u64>>()
    };
    let lost = ounce_formats::par_map(&removals, |&(r, key)| {
        let mut have = start.clone();
        let mut skipped = false;
        for gain in gains[..r].iter().flatten() {
            match !skipped && gain.key() == key {
                true => skipped = true,
                false => gain.give(&mut have),
            }
        }
        missed(r, &have)
    });
    let lost: HashMap<(usize, &str), HashSet<u64>> = removals.iter().copied().zip(lost).collect();
    let needed = |r: usize, check: u64| -> Vec<(Opener, Need)> {
        let loses = |g: &&Gain| lost[&(r, g.key())].contains(&check);
        (gains[r - 1].iter().filter(loses))
            .map(|g| (g.opener.clone(), Need::All))
            .collect()
    };
    // A round with a check no single loss loses asks, of each new item,
    // what it opens alone: the round's earlier gains and it, no other.
    let any_in = |r: usize| {
        let checks = play.rounds[r].iter().filter_map(|g| match g {
            Got::Check(h) => Some(*h),
            Got::Source(_) => None,
        });
        checks.into_iter().any(|h| needed(r, h).is_empty())
    };
    let alone: Vec<(usize, &str)> = (removals.iter().copied())
        .filter(|&(r, _)| any_in(r))
        .collect();
    let opens = ounce_formats::par_map(&alone, |&(r, key)| {
        let mut have = start.clone();
        gains[..r - 1]
            .iter()
            .flatten()
            .for_each(|g| g.give(&mut have));
        let gain = gains[r - 1].iter().find(|g| g.key() == key);
        gain.into_iter().for_each(|g| g.give(&mut have));
        missed(r, &have)
    });
    let misses: HashMap<(usize, &str), HashSet<u64>> = alone.into_iter().zip(opens).collect();
    let mut out = Vec::new();
    for (r, round) in play.rounds.iter().enumerate() {
        for got in round {
            let Got::Check(check) = *got else { continue };
            let by = match r {
                0 => vec![(Opener::Start, Need::All)],
                _ => match needed(r, check) {
                    needed if !needed.is_empty() => needed,
                    _ => {
                        let any = |g: &&Gain| !misses[&(r, g.key())].contains(&check);
                        let alone: Vec<&Gain> = gains[r - 1].iter().filter(any).collect();
                        // None opens it alone (it asks two of them, each
                        // with an alternative): any of the round's gains.
                        let by = match alone.is_empty() {
                            true => gains[r - 1].iter().collect(),
                            false => alone,
                        };
                        (by.into_iter())
                            .map(|g| (g.opener.clone(), Need::Any))
                            .collect()
                    }
                },
            };
            out.push(Opened { check, by });
        }
    }
    out
}

/// Every check Link reaches with `have`, collecting nothing.
fn reached(world: &Graph, have: &Have) -> HashSet<u64> {
    let seen = world.seen(have);
    (world.locations.iter())
        .filter(|l| seen[l.place] && l.need.met(have, world.places[l.place].1))
        .map(|l| l.hash)
        .collect()
}

/// `hash` and every check that opened it, back to the start, by `opened`.
pub fn chain(opened: &[Opened], hash: u64) -> Vec<&Opened> {
    let by: HashMap<u64, &Opened> = opened.iter().map(|o| (o.check, o)).collect();
    let (mut todo, mut seen) = (VecDeque::from([hash]), HashSet::from([hash]));
    let mut out = Vec::new();
    while let Some(check) = todo.pop_front() {
        let Some(&o) = by.get(&check) else { continue };
        for (opener, _) in &o.by {
            if let Opener::Check(h) = opener
                && seen.insert(*h)
            {
                todo.push_back(*h);
            }
        }
        out.push(o);
    }
    out
}

#[cfg(test)]
mod tests {
    use zootr_game::world::Era;

    use super::*;
    use crate::engine::{self, Edge, Location, Source};

    const GATE: &str = "#0f0f0f0f";

    /// A child field and a yard behind a gate. The field's checks 1 to 3
    /// are open, 4 wants the hook, 5 the hook or the boots, 7 both, 8 the
    /// longshot, and 9 two of the rupee, the hook and the boots. Check 6
    /// is in the yard, which the gate's flag opens.
    fn field() -> Graph {
        let items = |names: &[&str], count| engine::Need::Items {
            actors: names.iter().map(|n| n.to_string()).collect(),
            count,
        };
        let at = |hash, place, need| Location { hash, place, need };
        Graph {
            places: vec![
                ("FakeField_Child".into(), Era::Child),
                ("FakeYard_Child".into(), Era::Child),
            ],
            edges: vec![Edge {
                from: Some(0),
                to: 1,
                need: engine::Need::Flag(GATE.into()),
                words: None,
            }],
            locations: vec![
                at(1, 0, engine::Need::Always),
                at(2, 0, engine::Need::Always),
                at(3, 0, engine::Need::Always),
                at(4, 0, items(&["FakeHook"], 1)),
                at(5, 0, items(&["FakeHook", "FakeBoots"], 1)),
                at(6, 1, engine::Need::Always),
                at(7, 0, items(&["FakeHook", "FakeBoots"], 2)),
                at(8, 0, items(&["FakeLongshot"], 1)),
                at(9, 0, items(&["FakeRupee", "FakeHook", "FakeBoots"], 2)),
            ],
            sources: vec![Source {
                name: "Fake Gate".into(),
                places: vec![0],
                item: GATE.into(),
                gives: Gives::Flag,
                need: engine::Need::Always,
                words: None,
            }],
            ..Default::default()
        }
    }

    /// What opened each check of [`field`], its hook at 2, its boots at 3
    /// and its longshot at 4.
    fn field_opened() -> HashMap<u64, Vec<(Opener, Need)>> {
        let world = field();
        let items = HashMap::from([
            (1, "FakeRupee"),
            (2, "FakeHook"),
            (3, "FakeBoots"),
            (4, "FakeLongshot"),
        ]);
        let start = Have::default();
        let play = world.play(&start, &items);
        (opened(&world, &start, &items, &play).into_iter())
            .map(|o| (o.check, o.by))
            .collect()
    }

    #[test]
    fn each_check_names_the_new_items_that_opened_it() {
        let by = field_opened();
        let (hook, boots) = (Opener::Check(2), Opener::Check(3));
        for check in [1, 2, 3] {
            assert_eq!(by[&check], [(Opener::Start, Need::All)], "{check}");
        }
        assert_eq!(by[&4], [(hook.clone(), Need::All)]);
        let gate = Opener::Event("Fake Gate".into());
        assert_eq!(by[&6], [(gate, Need::All)], "an event opens it");
        assert_eq!(by[&7], [(hook, Need::All), (boots, Need::All)]);
        assert_eq!(by[&8], [(Opener::Check(4), Need::All)], "a round later");
        assert_eq!(by.len(), 9);
    }

    /// Check 5 takes the hook or the boots. The gate opens in the same
    /// round, but alone it gets Link nowhere near 5: no arrow.
    #[test]
    fn an_alternative_opens_the_check_alone() {
        let by = field_opened();
        let any = [Opener::Check(2), Opener::Check(3)].map(|o| (o, Need::Any));
        assert_eq!(by[&5], any);
    }

    /// Check 9 takes two of three items from one round: no loss loses it,
    /// and none opens it alone, so any of the round's gains did.
    #[test]
    fn a_check_no_gain_opens_alone_takes_any_of_them() {
        let by = field_opened();
        let names = |os: &mut dyn Iterator<Item = &Opener>| {
            let mut v: Vec<String> = os.map(|o| format!("{o:?}")).collect();
            v.sort();
            v
        };
        let gate = Opener::Event("Fake Gate".into());
        let all = [Opener::Check(1), Opener::Check(2), Opener::Check(3), gate];
        assert_eq!(
            names(&mut by[&9].iter().map(|(o, _)| o)),
            names(&mut all.iter())
        );
        assert!(by[&9].iter().all(|(_, need)| *need == Need::Any));
    }

    fn link(check: u64, by: &[(Opener, Need)]) -> Opened {
        Opened {
            check,
            by: by.to_vec(),
        }
    }

    #[test]
    fn a_chain_runs_back_to_the_start_each_check_once() {
        let all = [
            link(1, &[(Opener::Start, Need::All)]),
            link(2, &[(Opener::Check(1), Need::All)]),
            link(3, &[(Opener::Check(1), Need::Any)]),
            link(
                4,
                &[(Opener::Check(2), Need::Any), (Opener::Check(3), Need::Any)],
            ),
            link(5, &[(Opener::Event("Fake Gate".into()), Need::All)]),
        ];
        let checks: Vec<u64> = chain(&all, 4).into_iter().map(|o| o.check).collect();
        assert_eq!(checks, [4, 2, 3, 1]);
        assert!(chain(&all, 9).is_empty(), "not a check the bench reached");
    }
}

//! Whether one rule asks at least what another does: what the export
//! holds a pool's layout to, against the rules a seed works out itself.

use std::collections::BTreeMap;

use anyhow::{Result, ensure};
use zootr_game::world::Era;
use zootr_logic::rules::{Have, Need};

/// One way to meet a rule: how many of each actor, and each flag.
type Way = BTreeMap<Held, u32>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Held {
    Actor(String),
    Flag(String),
}

/// The most ways one rule is taken apart into.
const MOST: usize = 20_000;

/// Whether `a` asks all of `b`.
fn within(a: &Way, b: &Way) -> bool {
    b.iter().all(|(k, n)| a.get(k).is_some_and(|m| m >= n))
}

/// `ways` without those that ask all of another and more.
fn fewest(ways: Vec<Way>) -> Vec<Way> {
    let mut out: Vec<Way> = Vec::new();
    for way in ways {
        if out.iter().any(|o| within(&way, o)) {
            continue;
        }
        out.retain(|o| !within(o, &way));
        out.push(way);
    }
    out
}

/// The fewest ways to meet `need` at `era`. A count of several actors is
/// met by one of them alone here, not by a mix.
fn ways(need: &Need, era: Era) -> Result<Vec<Way>> {
    let one = |held: Held, n: u32| Way::from([(held, n)]);
    Ok(match need {
        Need::Always => vec![Way::new()],
        Need::Never | Need::Setting(_) => vec![],
        Need::Era(e) => match *e == era {
            true => vec![Way::new()],
            false => vec![],
        },
        Need::Items { count: 0, .. } => vec![Way::new()],
        Need::Items { actors, count } => (actors.iter())
            .map(|a| one(Held::Actor(a.clone()), *count))
            .collect(),
        Need::Flag(f) => vec![one(Held::Flag(f.clone()), 1)],
        Need::Any(needs) => {
            let all = needs
                .iter()
                .map(|n| ways(n, era))
                .collect::<Result<Vec<_>>>()?;
            fewest(all.into_iter().flatten().collect())
        }
        Need::All(needs) => {
            let mut out = vec![Way::new()];
            for n in needs {
                let each = ways(n, era)?;
                let mut both = Vec::with_capacity(out.len() * each.len());
                for (a, b) in out.iter().flat_map(|a| each.iter().map(move |b| (a, b))) {
                    let mut way = a.clone();
                    for (k, n) in b {
                        let held = way.entry(k.clone()).or_default();
                        *held = (*held).max(*n);
                    }
                    both.push(way);
                }
                out = fewest(both);
                ensure!(out.len() <= MOST, "a rule with over {MOST} ways to meet it");
            }
            out
        }
    })
}

/// Whether meeting `more` at `era` always meets `less`: `more` asks at
/// least what `less` does. No rule asks nothing. Both must be read by one
/// `Ctx`, so a count names the same actors in each: [`ways`] takes a count
/// of several an actor at a time, and misses that a mix of them meets
/// `more` where `less` counts each apart.
pub(super) fn asks(more: Option<&Need>, less: Option<&Need>, era: Era) -> Result<bool> {
    let Some(less) = less else {
        return Ok(true);
    };
    // The same rule, as most of a pool's are a seed's own: no ways to
    // take apart.
    if more == Some(less) {
        return Ok(true);
    }
    let more = more.map_or(Ok(vec![Way::new()]), |n| ways(n, era))?;
    Ok(more.iter().all(|way| {
        let mut have = Have::default();
        for (held, n) in way {
            match held {
                Held::Actor(a) => (0..*n).for_each(|_| have.add(a)),
                Held::Flag(f) => have.set(f),
            }
        }
        less.met(&have, era)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(actor: &str, count: u32) -> Need {
        Need::Items {
            actors: vec![actor.into()],
            count,
        }
    }

    #[test]
    fn a_rule_asks_what_a_weaker_one_does() {
        let (hook, bow) = (item("Hook", 1), item("Bow", 1));
        let both = Need::All(vec![item("Key", 2), hook.clone()]);
        let either = Need::Any(vec![hook.clone(), bow.clone()]);
        let asks = |more: &Need, less: &Need| asks(Some(more), Some(less), Era::Adult).unwrap();
        // More keys and the same item ask a count of fewer.
        assert!(asks(&both, &Need::All(vec![hook.clone(), item("Key", 1)])));
        assert!(!asks(&Need::All(vec![hook.clone(), item("Key", 1)]), &both));
        // One of two asks no more than either, and either doesn't ask the one.
        assert!(asks(&hook, &either));
        assert!(!asks(&either, &hook));
        // The order of a rule's parts is nothing.
        let turned = Need::All(vec![hook.clone(), item("Key", 2)]);
        assert!(asks(&both, &turned) && asks(&turned, &both));
        // A rule asks itself, however many ways it would come apart into.
        let pair = |i: u32| Need::Any(vec![item(&format!("A{i}"), 1), item(&format!("B{i}"), 1)]);
        let wide = Need::All((0..15).map(pair).collect());
        assert!(asks(&wide, &wide));
        // Never asks everything, and nothing asks it.
        assert!(asks(&Need::Never, &both));
        assert!(!asks(&both, &Need::Never));
    }

    #[test]
    fn no_rule_asks_nothing() {
        let hook = item("Hook", 1);
        assert!(asks(Some(&hook), None, Era::Adult).unwrap());
        assert!(!asks(None, Some(&hook), Era::Adult).unwrap());
        // An age's part is met at that age alone.
        let adult = Need::Any(vec![Need::Era(Era::Adult), hook.clone()]);
        assert!(asks(None, Some(&adult), Era::Adult).unwrap());
        assert!(!asks(None, Some(&adult), Era::Child).unwrap());
    }
}

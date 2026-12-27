//! A rule resolved: the parser reads one into an expression of words, the
//! library resolves that for a seed into a [`Need`], and [`Have`] meets it or
//! doesn't.

use std::collections::{BTreeSet, HashMap, HashSet};

use zootr_game::world::Era;

use super::Gives;
use crate::lang::{FLAG, flag_hash};
use crate::rule_shapes::{ALWAYS, NEVER};

/// A rule resolved for one seed's settings.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Need {
    Always,
    Never,
    /// At least `count` of these actors between them.
    Items {
        actors: Vec<String>,
        count: u32,
    },
    Era(Era),
    Flag(String),
    /// A toggle the Archipelago export leaves open, answered per player.
    /// Unmet here: no seed of ours opens one.
    Setting(String),
    All(Vec<Need>),
    Any(Vec<Need>),
}

/// What Link has collected so far.
#[derive(Clone, Debug, Default)]
pub struct Have {
    pub items: HashMap<String, u32>,
    flags: HashSet<String>,
    /// Each held flag's hash, so asking for one hashes it alone.
    hashes: HashSet<u32>,
}

impl Have {
    pub fn add(&mut self, actor: &str) {
        *self.items.entry(actor.to_owned()).or_default() += 1;
    }

    /// Hold `flag`, named or as `#hash`.
    pub fn set(&mut self, flag: &str) {
        self.hashes.extend(flag_hash(flag));
        self.flags.insert(flag.to_owned());
    }

    /// Hold what a check or a source gives.
    pub fn gain(&mut self, item: &str, gives: Gives) {
        match gives {
            Gives::Item => self.add(item),
            Gives::Flag => self.set(item),
        }
    }

    /// Every flag held, as it was set.
    pub fn flags(&self) -> &HashSet<String> {
        &self.flags
    }

    /// Whether Link holds `flag`, named or as `#hash`, either way round.
    pub fn flag(&self, flag: &str) -> bool {
        self.flags.contains(flag) || flag_hash(flag).is_some_and(|h| self.hashes.contains(&h))
    }
}

impl Need {
    /// Each need it asks all of, as written: an `All` opened up, and
    /// `Always` left out. None where it asks nothing.
    pub fn asked(&self) -> Vec<&Need> {
        match self {
            Need::Always => vec![],
            Need::All(ns) => ns.iter().flat_map(Need::asked).collect(),
            need => vec![need],
        }
    }

    pub fn met(&self, have: &Have, era: Era) -> bool {
        match self {
            Need::Always => true,
            Need::Never => false,
            Need::Items { actors, count } => {
                actors
                    .iter()
                    .map(|a| have.items.get(a).copied().unwrap_or(0))
                    .sum::<u32>()
                    >= *count
            }
            Need::Era(e) => *e == era,
            Need::Flag(f) => have.flag(f),
            Need::Setting(_) => false,
            Need::All(needs) => needs.iter().all(|n| n.met(have, era)),
            Need::Any(needs) => needs.iter().any(|n| n.met(have, era)),
        }
    }

    /// Whether anything could meet this in `era`: every item, no flags.
    pub fn possible(&self, era: Era) -> bool {
        self.could(era, false)
    }

    /// Whether anything could ever meet this in `era`: every item, and
    /// every flag set.
    pub fn ever(&self, era: Era) -> bool {
        self.could(era, true)
    }

    fn could(&self, era: Era, flags: bool) -> bool {
        match self {
            Need::Always | Need::Items { .. } | Need::Setting(_) => true,
            Need::Never => false,
            Need::Flag(_) => flags,
            Need::Era(e) => *e == era,
            Need::All(needs) => needs.iter().all(|n| n.could(era, flags)),
            Need::Any(needs) => needs.iter().any(|n| n.could(era, flags)),
        }
    }

    /// This as it reads in `era`: `child` and `adult` settled, nested
    /// groups flattened, what's always met and repeats dropped, and an
    /// `or` that another part of its `and` already meets dropped.
    pub fn in_era(&self, era: Era) -> Need {
        match self {
            Need::Era(e) if *e == era => Need::Always,
            Need::Era(_) => Need::Never,
            Need::All(needs) => group(needs, era, true),
            Need::Any(needs) => group(needs, era, false),
            other => other.clone(),
        }
    }

    /// Every flag this mentions, as it names them.
    pub fn flags<'a>(&'a self, out: &mut BTreeSet<&'a str>) {
        match self {
            Need::Flag(f) => {
                out.insert(f);
            }
            Need::All(needs) | Need::Any(needs) => needs.iter().for_each(|n| n.flags(out)),
            _ => {}
        }
    }

    /// Every item actor this mentions.
    pub fn items<'a>(&'a self, out: &mut BTreeSet<&'a str>) {
        match self {
            Need::Items { actors, .. } => out.extend(actors.iter().map(String::as_str)),
            Need::All(needs) | Need::Any(needs) => needs.iter().for_each(|n| n.items(out)),
            _ => {}
        }
    }

    /// What's left of this for `have` in `era`: met parts and ways no item
    /// opens drop out, so the rest says what Link lacks, settled at `era`.
    pub fn unmet(&self, have: &Have, era: Era) -> Need {
        if self.met(have, era) {
            return Need::Always;
        }
        match self {
            Need::All(needs) => Need::All(
                (needs.iter().map(|n| n.unmet(have, era)))
                    .filter(|n| *n != Need::Always)
                    .collect(),
            ),
            Need::Any(needs) => {
                let mut left: Vec<Need> = (needs.iter())
                    .filter(|n| n.ever(era))
                    .map(|n| n.unmet(have, era))
                    .collect();
                match left.len() {
                    1 => left.remove(0),
                    _ => Need::Any(left),
                }
            }
            other => other.clone(),
        }
        .in_era(era)
    }
}

/// `needs` as one rule's text, each joined with "or", and the item ids it
/// names: a check's rule across its copies.
pub fn texts(needs: &[&Need]) -> (String, Vec<String>) {
    let mut texts: Vec<String> = Vec::new();
    for text in needs.iter().map(|n| n.to_string()) {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    let wrap = |t: &String| match texts.len() > 1 && t.contains(' ') {
        true => format!("({t})"),
        false => t.clone(),
    };
    let text = texts.iter().map(wrap).collect::<Vec<_>>().join(" or ");
    let mut items = BTreeSet::new();
    needs.iter().for_each(|n| n.items(&mut items));
    (text, items.into_iter().map(str::to_owned).collect())
}

/// An `and` (`all`) or `or` group of `needs` in `era`, simplified.
fn group(needs: &[Need], era: Era, all: bool) -> Need {
    let (unit, zero) = match all {
        true => (Need::Always, Need::Never),
        false => (Need::Never, Need::Always),
    };
    let mut parts: Vec<Need> = Vec::new();
    for n in needs.iter().map(|n| n.in_era(era)) {
        let inner = match (&n, all) {
            (Need::All(v), true) | (Need::Any(v), false) => v.clone(),
            _ => vec![n],
        };
        for n in inner {
            if n == zero {
                return zero;
            }
            if n != unit && !parts.contains(&n) {
                parts.push(n);
            }
        }
    }
    if !all {
        parts = merge_items(parts);
    }
    // `a and (a or b)` is `a`, and `a or (a and b)` is `a`. Items count
    // the same way: `a and a|b` is `a`, and `a|b or (a|b)*2` is `a|b`.
    let asks_no_less = |n: &Need, m: &Need| match (n, m) {
        (
            Need::Items { actors, count },
            Need::Items {
                actors: a,
                count: c,
            },
        ) => match all {
            true => c >= count && a.iter().all(|x| actors.contains(x)),
            false => c <= count && actors.iter().all(|x| a.contains(x)),
        },
        _ => false,
    };
    let covered = |i: usize, n: &Need| match (n, all) {
        (Need::Any(v), true) | (Need::All(v), false) => v.iter().any(|m| parts.contains(m)),
        // Two that cover each other are one: the first stays.
        _ => (parts.iter().enumerate())
            .any(|(j, m)| j != i && asks_no_less(n, m) && (j < i || !asks_no_less(m, n))),
    };
    let kept: Vec<Need> = (parts.iter().enumerate())
        .filter(|(i, n)| !covered(*i, n))
        .map(|(_, n)| n.clone())
        .collect();
    match kept.len() {
        0 => unit,
        1 => kept.into_iter().next().unwrap_or(unit),
        _ if all => Need::All(kept),
        _ => Need::Any(kept),
    }
}

/// An `or`'s single items as one group: `a or b` is `a|b`.
fn merge_items(parts: Vec<Need>) -> Vec<Need> {
    let mut one: Vec<String> = Vec::new();
    let mut rest = Vec::new();
    let mut at = None;
    for n in parts {
        match n {
            Need::Items { actors, count: 1 } => {
                at.get_or_insert(rest.len());
                one.extend(
                    actors
                        .into_iter()
                        .filter(|a| !one.contains(a))
                        .collect::<Vec<_>>(),
                );
            }
            n => rest.push(n),
        }
    }
    if let Some(at) = at {
        rest.insert(
            at,
            Need::Items {
                actors: one,
                count: 1,
            },
        );
    }
    rest
}

impl std::fmt::Display for Need {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let join = |f: &mut std::fmt::Formatter, needs: &[Need], op: &str| {
            let parts: Vec<String> = needs
                .iter()
                .filter(|n| op == "or" || **n != Need::Always)
                .map(|n| match n {
                    Need::All(v) | Need::Any(v) if v.len() > 1 => format!("({n})"),
                    _ => n.to_string(),
                })
                .collect();
            match parts.is_empty() {
                true => f.write_str(ALWAYS),
                false => write!(f, "{}", parts.join(&format!(" {op} "))),
            }
        };
        match self {
            Need::Always => f.write_str(ALWAYS),
            Need::Never => f.write_str(NEVER),
            Need::Items { actors, count: 1 } => write!(f, "{}", actors.join("|")),
            Need::Items { actors, count } => write!(f, "{}*{count}", actors.join("|")),
            Need::Era(e) => write!(f, "{e}"),
            Need::Flag(name) => write!(f, "{FLAG}{name}"),
            Need::Setting(id) => write!(f, "setting:{id}"),
            Need::All(v) => join(f, v, "and"),
            Need::Any(v) => join(f, v, "or"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_need_in_one_era_settles_the_ages_and_drops_what_repeats() {
        let item = |a: &str| Need::Items {
            actors: vec![a.into()],
            count: 1,
        };
        let adult = |n: Need| Need::All(vec![Need::Era(Era::Adult), n]);
        let child = |n: Need| Need::All(vec![Need::Era(Era::Child), n]);
        let hook = adult(item("Hook"));
        let need = Need::All(vec![
            hook.clone(),
            Need::All(vec![hook.clone(), item("Ocarina")]),
            Need::Any(vec![child(item("Sling")), adult(item("Bow")), hook.clone()]),
        ]);
        assert_eq!(need.in_era(Era::Child), Need::Never);
        assert_eq!(need.in_era(Era::Adult).to_string(), "Hook and Ocarina");
        let either = Need::Any(vec![child(item("Sling")), adult(item("Bow"))]);
        assert_eq!(either.in_era(Era::Child).to_string(), "Sling");
        assert_eq!(
            Need::All(vec![Need::Era(Era::Adult)]).in_era(Era::Adult),
            Need::Always
        );
    }

    /// Each covers the other, so one stays: with both gone, nothing was
    /// left to ask.
    #[test]
    fn a_group_in_another_order_is_the_same_group() {
        let items = |a: &[&str], count| Need::Items {
            actors: a.iter().map(|a| a.to_string()).collect(),
            count,
        };
        let (ab, ba) = (items(&["A", "B"], 1), items(&["B", "A"], 1));
        let both = Need::All(vec![ab, ba]);
        assert_eq!(both.in_era(Era::Child).to_string(), "A|B");
        let twice = Need::Any(vec![items(&["A", "B"], 2), items(&["B", "A"], 2)]);
        assert_eq!(twice.in_era(Era::Child).to_string(), "A|B*2");
    }

    #[test]
    fn an_or_of_items_merges_and_drops_a_larger_count_of_the_same() {
        let items = |a: &[&str], count| Need::Items {
            actors: a.iter().map(|a| a.to_string()).collect(),
            count,
        };
        let need = Need::Any(vec![
            items(&["Meter"], 1),
            items(&["Double"], 1),
            items(&["Meter", "Double"], 2),
            items(&["Meter"], 1),
            Need::All(vec![Need::Never, items(&["Din"], 1)]),
        ]);
        assert_eq!(need.in_era(Era::Child).to_string(), "Meter|Double");
        let bags = Need::All(vec![
            items(&["Lens"], 1),
            Need::Any(vec![items(&["Bag"], 1), items(&["Chus"], 1)]),
        ]);
        assert_eq!(bags.in_era(Era::Child).to_string(), "Lens and Bag|Chus");
    }
}

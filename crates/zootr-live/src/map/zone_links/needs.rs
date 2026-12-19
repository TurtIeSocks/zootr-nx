//! What the ways between parts take, in ability words.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Unbounded};

/// Ability words, all needed at once: empty needs nothing.
pub type Needs = BTreeSet<String>;

/// What a path from `a` to `b` needs over `ways` (each pair of nodes
/// joined, by what each way between them needs): `always` when ways that
/// need nothing reach it, else each word that alone opens a path, else
/// each pair of words; `None` when no pair does.
pub fn reach_need(
    ways: &BTreeMap<(usize, usize), BTreeSet<Needs>>,
    a: usize,
    b: usize,
) -> Option<String> {
    let reaches = |have: &[&str]| {
        let mut seen = BTreeSet::from([a]);
        let mut todo = vec![a];
        while let Some(p) = todo.pop() {
            for ((_, to), needs) in ways.range((p, 0)..(p + 1, 0)) {
                let open = |n: &Needs| n.iter().all(|w| have.contains(&w.as_str()));
                if needs.iter().any(open) && seen.insert(*to) {
                    todo.push(*to);
                }
            }
        }
        seen.contains(&b)
    };
    if reaches(&[]) {
        return Some("always".to_owned());
    }
    let words: BTreeSet<&str> = (ways.values().flatten().flatten())
        .map(String::as_str)
        .collect();
    let ones: Vec<&str> = words.iter().copied().filter(|w| reaches(&[w])).collect();
    if !ones.is_empty() {
        return Some(ones.join(" or "));
    }
    let pairs: Vec<String> = (words.iter())
        .flat_map(|&x| {
            words
                .range::<&str, _>((Excluded(x), Unbounded))
                .map(move |&y| (x, y))
        })
        .filter(|&(x, y)| reaches(&[x, y]))
        .map(|(x, y)| format!("{x} and {y}"))
        .collect();
    (!pairs.is_empty()).then(|| pairs.join(" or "))
}

/// What going between two parts takes: `always` when one of `ways` needs
/// nothing, else each way's words joined by `and`, the ways by `or`,
/// leaving out a way that needs more than another.
pub fn need(ways: &BTreeSet<Needs>) -> String {
    if ways.iter().any(BTreeSet::is_empty) {
        return "always".to_owned();
    }
    let least = |w: &&Needs| !ways.iter().any(|o| o != *w && o.is_subset(w));
    let words: Vec<String> = (ways.iter().filter(least))
        .map(|w| {
            w.iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" and ")
        })
        .collect();
    words.join(" or ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_need_is_always_once_any_way_needs_nothing() {
        let ways = |w: &[&[&str]]| -> BTreeSet<Needs> {
            (w.iter())
                .map(|n| n.iter().map(|s| (*s).to_owned()).collect())
                .collect()
        };
        assert_eq!(need(&ways(&[&["swim"], &[]])), "always");
        assert_eq!(need(&ways(&[&["swim"], &["jump"]])), "jump or swim");
        // A way needing more than another adds nothing.
        assert_eq!(need(&ways(&[&["smash"], &["smash", "child"]])), "smash");
        assert_eq!(need(&ways(&[&["smash", "child"]])), "child and smash");
    }
}

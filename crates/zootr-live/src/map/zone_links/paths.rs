//! Paths over a map's finished links: what each zone reaches, the part it
//! falls in, and the way from one to another.

use std::collections::{BTreeMap, BTreeSet};

use super::ZoneLink;

/// Which of `count` zones Link reaches by `links`, whatever they need,
/// from those `root` says, going into only those `into` says.
pub(super) fn reach(
    count: usize,
    links: &[ZoneLink],
    root: impl Fn(usize) -> bool,
    into: impl Fn(usize) -> bool,
) -> Vec<bool> {
    let mut out: Vec<Vec<usize>> = vec![vec![]; count];
    for l in links {
        out[l.from].push(l.to);
    }
    let mut reached: Vec<bool> = (0..count).map(root).collect();
    let mut todo: Vec<usize> = (0..count).filter(|&z| reached[z]).collect();
    while let Some(z) = todo.pop() {
        for &to in &out[z] {
            if !reached[to] && into(to) {
                reached[to] = true;
                todo.push(to);
            }
        }
    }
    reached
}

/// One way from zone `a` to zone `b` by `links`, move by move: the one
/// taking the fewest moves that need anything, then the fewest moves.
pub(super) fn way(links: &[ZoneLink], a: usize, b: usize) -> Option<Vec<&ZoneLink>> {
    let mut best: BTreeMap<usize, ((usize, usize), Option<&ZoneLink>)> = BTreeMap::new();
    best.insert(a, ((0, 0), None));
    let mut todo = BTreeSet::from([((0, 0), a)]);
    while let Some((cost, z)) = todo.pop_first() {
        for l in links.iter().filter(|l| l.from == z) {
            let next = (cost.0 + usize::from(!l.needs.is_empty()), cost.1 + 1);
            if best.get(&l.to).is_none_or(|(c, _)| next < *c) {
                best.insert(l.to, (next, Some(l)));
                todo.insert((next, l.to));
            }
        }
    }
    let mut out = vec![];
    let mut z = b;
    while let Some(l) = best.get(&z)?.1 {
        out.push(l);
        z = l.from;
    }
    out.reverse();
    Some(out)
}

/// Each of `count` zones' part under `links`: zones joined both ways by
/// links that need nothing are one part.
pub(super) fn parted(count: usize, links: &[ZoneLink]) -> Vec<usize> {
    let free: Vec<_> = (links.iter())
        .filter(|l| l.needs.is_empty())
        .map(|l| (l.from, l.to))
        .collect();
    strong(count, &free)
}

/// Each of `n` nodes' strongly connected component under `edges`,
/// numbered from 0 (Kosaraju's, without recursion).
pub(crate) fn strong(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut out = vec![vec![]; n];
    let mut into = vec![vec![]; n];
    for &(a, b) in edges {
        out[a].push(b);
        into[b].push(a);
    }
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    for s in 0..n {
        if seen[s] {
            continue;
        }
        seen[s] = true;
        let mut stack = vec![(s, 0)];
        while let Some(top) = stack.last_mut() {
            let v = top.0;
            if let Some(&w) = out[v].get(top.1) {
                top.1 += 1;
                if !seen[w] {
                    seen[w] = true;
                    stack.push((w, 0));
                }
            } else {
                order.push(v);
                stack.pop();
            }
        }
    }
    let mut comp = vec![usize::MAX; n];
    let mut count = 0;
    for &s in order.iter().rev() {
        if comp[s] != usize::MAX {
            continue;
        }
        comp[s] = count;
        let mut stack = vec![s];
        while let Some(v) = stack.pop() {
            for &w in &into[v] {
                if comp[w] == usize::MAX {
                    comp[w] = count;
                    stack.push(w);
                }
            }
        }
        count += 1;
    }
    comp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_one_way_drop_keeps_two_parts_and_a_loop_makes_one() {
        // 0 <-> 1 walk both ways, 1 -> 2 a drop only.
        let comp = strong(3, &[(0, 1), (1, 0), (1, 2)]);
        assert_eq!(comp[0], comp[1]);
        assert_ne!(comp[1], comp[2]);
        let comp = strong(3, &[(0, 1), (1, 2), (2, 0)]);
        assert!(comp.iter().all(|&c| c == comp[0]));
    }
}

//! The words Link holds in a part, which no way out of it takes again.

use std::collections::{BTreeMap, BTreeSet};

use super::needs::having;
use super::{Needs, ZoneLink};
use crate::rules::rooms::Via;

/// The most ways of holding words kept for a part: past it, only what
/// they all share.
const WAYS: usize = 4;

/// `sets` with `new` among them, where it says something: none of them
/// is all in it. Those holding all of it go, and past [`WAYS`] only the
/// words they all share stay. Whether `sets` changed.
fn add(sets: &mut Vec<Needs>, new: Needs) -> bool {
    if sets.iter().any(|s| s.is_subset(&new)) {
        return false;
    }
    sets.retain(|s| !new.is_subset(s));
    sets.push(new);
    if sets.len() > WAYS {
        *sets = vec![shared(sets)];
    }
    true
}

/// The words every one of `sets` holds.
fn shared(sets: &[Needs]) -> Needs {
    let (first, rest) = sets.split_first().expect("a way in");
    let all = |w: &&String| rest.iter().all(|s| s.contains(*w));
    first.iter().filter(all).cloned().collect()
}

/// Drops from each way out of a part the words Link holds in it, and says
/// whether any went. He holds in a part what a way into it gives: the
/// way's own words, what they give ([`having`]) and what he held where it
/// starts, none in a part a start marker (of `starts`, by zone) stands in. Leaving the room behind
/// a cracked wall, or the Great Fairy's nook past its pool, needs no
/// explosive again.
///
/// Ways in that give different words are kept apart, up to [`WAYS`]: the
/// Well's moat is swum into, or walked into once its water is sunk. Moves
/// alike but for their needs (one zone to another, one kind) are then one
/// move, asking what's left of the cheapest of them however he came in,
/// where that's no more than any of them asked: out of the moat is free,
/// by the swim he came in on or by the song.
pub(super) fn drop_held(links: &mut Vec<ZoneLink>, part: &[usize], starts: &[usize]) -> bool {
    let count = part.iter().max().map_or(0, |m| m + 1);
    let open: BTreeSet<usize> = starts.iter().map(|&z| part[z]).collect();
    // Empty until a way in from a part reached is seen.
    let mut held: Vec<Vec<Needs>> = (0..count)
        .map(|p| Vec::from_iter(open.contains(&p).then(Needs::new)))
        .collect();
    let ways: Vec<(usize, usize, &Needs)> = (links.iter())
        .map(|l| (part[l.from], part[l.to], &l.needs))
        .filter(|&(a, b, _)| a != b && !open.contains(&b))
        .collect();
    loop {
        let mut changed = false;
        for &(a, b, needs) in &ways {
            for came in held[a].clone() {
                let holds = having(needs.union(&came).cloned().collect());
                changed |= add(&mut held[b], holds);
            }
        }
        if !changed {
            break;
        }
    }
    let mut alike: BTreeMap<(usize, usize, Via), Vec<usize>> = BTreeMap::new();
    for (i, l) in links.iter().enumerate() {
        if part[l.from] != part[l.to] && !held[part[l.from]].is_empty() {
            alike.entry((l.from, l.to, l.via)).or_default().push(i);
        }
    }
    let mut gone = vec![false; links.len()];
    let mut dropped = false;
    for (&(from, ..), moves) in &alike {
        let came = &held[part[from]];
        let least = |h: &Needs| {
            let left = |&i: &usize| -> Needs { links[i].needs.difference(h).cloned().collect() };
            moves.iter().map(left).min_by_key(Needs::len)
        };
        let left: Needs = came.iter().filter_map(least).flatten().collect();
        if moves.iter().all(|&i| left.is_subset(&links[i].needs)) {
            dropped |= moves.len() > 1 || links[moves[0]].needs != left;
            links[moves[0]].needs = left;
            for &i in &moves[1..] {
                gone[i] = true;
            }
            continue;
        }
        let all = shared(came);
        for &i in moves {
            if links[i].needs.iter().any(|w| all.contains(w)) {
                links[i].needs.retain(|w| !all.contains(w));
                dropped = true;
            }
        }
    }
    let mut at = 0..;
    links.retain(|_| !gone[at.next().unwrap_or_default()]);
    dropped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(from: usize, to: usize, needs: &[&str]) -> ZoneLink {
        ZoneLink {
            from,
            to,
            via: Via::Walk,
            leave: [0.0; 3],
            land: [0.0; 3],
            by: None,
            needs: needs.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn a_way_out_drops_what_every_way_in_needs() {
        // Zones 0 (the start), 1 behind a wall, 2 a pool off 1 stepped
        // back out of for free.
        let mut links = vec![
            way(0, 1, &["smash"]),
            way(1, 0, &["smash"]),
            way(1, 2, &["swim"]),
            way(2, 1, &[]),
            way(2, 0, &["smash", "jump"]),
        ];
        let part = vec![0, 1, 2];
        assert!(drop_held(&mut links, &part, &[0]));
        let needs: Vec<Vec<&str>> = (links.iter())
            .map(|l| l.needs.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(
            needs,
            vec![vec!["smash"], vec![], vec!["swim"], vec![], vec!["jump"]]
        );
    }

    #[test]
    fn a_gate_with_ground_open_both_sides_takes_its_word_both_ways() {
        // The trail (0) and the cavern's mouth (2), both arrived at, either
        // side of a boulder's doorway (1), each crossing of its edge
        // taking the boulder's word.
        let mut links = vec![
            way(0, 1, &["goron-bracelet"]),
            way(1, 0, &["goron-bracelet"]),
            way(1, 2, &["goron-bracelet"]),
            way(2, 1, &["goron-bracelet"]),
        ];
        assert!(drop_held(&mut links, &[0, 1, 2], &[0, 2]));
        let needs: Vec<usize> = links.iter().map(|l| l.needs.len()).collect();
        // Out of the doorway is free once in it, but in from either side
        // takes the bracelet.
        assert_eq!(needs, vec![1, 0, 0, 1]);
    }

    #[test]
    fn a_way_out_is_free_where_each_way_in_pays_for_one_like_it() {
        // A moat (1) off the bank (0): swum into, or walked into on a
        // song. Out of it asks the swim or the song again, and a crawl
        // off it (2) the song either way.
        let mut links = vec![
            way(0, 1, &["swim"]),
            way(0, 1, &["song"]),
            way(1, 0, &["swim"]),
            way(1, 0, &["song"]),
            way(1, 2, &["song", "swim"]),
            way(1, 2, &["song"]),
        ];
        assert!(drop_held(&mut links, &[0, 1, 2], &[0]));
        let needs: Vec<(usize, usize, Vec<&str>)> = (links.iter())
            .map(|l| (l.from, l.to, l.needs.iter().map(String::as_str).collect()))
            .collect();
        assert_eq!(
            needs,
            vec![
                (0, 1, vec!["swim"]),
                (0, 1, vec!["song"]),
                (1, 0, vec![]),
                (1, 2, vec!["song"]),
            ]
        );
        assert!(!drop_held(&mut links, &[0, 1, 2], &[0]), "nothing more");
    }

    #[test]
    fn a_start_part_holds_nothing() {
        let mut links = vec![way(0, 1, &["smash"]), way(1, 0, &["smash"])];
        assert!(!drop_held(&mut links, &[0, 1], &[0, 1]));
    }
}

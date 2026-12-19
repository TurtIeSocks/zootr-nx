//! The words Link holds in a part, which no way out of it takes again.

use std::collections::BTreeSet;

use super::{Needs, ZoneLink};

/// Drops from each way out of a part the words Link holds in it, and says
/// whether any went. He holds in a part what every way into it gives:
/// the way's own words and what he held where it starts, none in a part
/// a start marker (of `starts`, by zone) stands in. Leaving the room
/// behind a cracked wall, or the Great Fairy's nook past its pool, needs
/// no explosive again.
pub(super) fn drop_held(links: &mut [ZoneLink], part: &[usize], starts: &[usize]) -> bool {
    let count = part.iter().max().map_or(0, |m| m + 1);
    let open: BTreeSet<usize> = starts.iter().map(|&z| part[z]).collect();
    // `None` until a way in from a part reached is seen.
    let mut held: Vec<Option<Needs>> = (0..count)
        .map(|p| open.contains(&p).then(Needs::new))
        .collect();
    let ways: Vec<(usize, usize, &Needs)> = (links.iter())
        .map(|l| (part[l.from], part[l.to], &l.needs))
        .filter(|&(a, b, _)| a != b && !open.contains(&b))
        .collect();
    loop {
        let mut changed = false;
        for &(a, b, needs) in &ways {
            let Some(came) = &held[a] else {
                continue;
            };
            let with: Needs = needs.union(came).cloned().collect();
            let next = match &held[b] {
                None => with,
                Some(h) => h.intersection(&with).cloned().collect(),
            };
            if held[b].as_ref() != Some(&next) {
                held[b] = Some(next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut dropped = false;
    for l in links.iter_mut() {
        let (from, to) = (part[l.from], part[l.to]);
        let Some(words) = held[from].as_ref().filter(|_| from != to) else {
            continue;
        };
        if l.needs.iter().any(|w| words.contains(w)) {
            l.needs.retain(|w| !words.contains(w));
            dropped = true;
        }
    }
    dropped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::rooms::Via;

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
    fn a_start_part_holds_nothing() {
        let mut links = vec![way(0, 1, &["smash"]), way(1, 0, &["smash"])];
        assert!(!drop_held(&mut links, &[0, 1], &[0, 1]));
    }
}

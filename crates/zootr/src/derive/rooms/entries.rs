//! The parts of each room Link enters, grown across the shutters a flag
//! opens inside a room.

use std::collections::{BTreeSet, HashMap, HashSet};

/// `entries` (room, part) grown across `opens`, each a pair of parts of
/// one room with only a flag shutter between: the parts Link enters.
pub(super) fn past_shutters(
    mut entries: HashSet<(u32, usize)>,
    opens: &[(usize, usize)],
) -> HashSet<(u32, usize)> {
    loop {
        // Every room entered at `a`: a part may hold two rooms, and
        // picking one by the set's order made derive differ run to run.
        let more: Vec<(u32, usize)> = (opens.iter())
            .flat_map(|&(a, b)| {
                (entries.iter())
                    .filter(move |(_, p)| *p == a)
                    .map(move |&(r, _)| (r, b))
            })
            .filter(|e| !entries.contains(e))
            .collect();
        if more.is_empty() {
            return entries;
        }
        entries.extend(more);
    }
}

/// `sources` (each entry's rooms it is entered from) grown across `opens`
/// the way `past_shutters` grows the entries.
pub(super) fn past_shutters_from(
    mut sources: HashMap<(u32, usize), BTreeSet<Option<u32>>>,
    opens: &[(usize, usize)],
) -> HashMap<(u32, usize), BTreeSet<Option<u32>>> {
    loop {
        let mut grew = false;
        for &(a, b) in opens {
            let from: Vec<(u32, BTreeSet<Option<u32>>)> = (sources.iter())
                .filter(|((_, p), _)| *p == a)
                .map(|(&(r, _), f)| (r, f.clone()))
                .collect();
            for (r, f) in from {
                let to = sources.entry((r, b)).or_default();
                let before = to.len();
                to.extend(f);
                grew |= to.len() > before;
            }
        }
        if !grew {
            return sources;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_entered_between_a_shutters_leaves_is_entered_past_them() {
        // Room 2 entered on the strip (part 7) between its shutter's leaves,
        // the room itself past the second (part 8); part 9 is behind a web.
        let entries = HashSet::from([(2, 7)]);
        let found = past_shutters(entries, &[(7, 8), (3, 9)]);
        assert_eq!(found, HashSet::from([(2, 7), (2, 8)]));
    }
}

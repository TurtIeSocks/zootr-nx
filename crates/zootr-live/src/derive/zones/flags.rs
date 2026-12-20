//! The flags a place's rules name: each `flag:#` word in your entries
//! and in the written rules, set in the written part its setter stands
//! in, with the setter's need. The setters are traced as today's derive
//! traces them ([`Setters`]), over the writer's parts in place of rooms.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use ounce_formats::{Romfs, murmur3};

use crate::derive::rooms::inputs::Whole;
use crate::derive::rooms::locks::{Setters, counter_locks, flag_rule, locks_in};
use crate::map::zone_links::Parts;
use crate::rules::Book;
use crate::rules::kinds::Kind;
use crate::warp::Placement;

/// A flag set in a written part.
pub(super) struct Set {
    /// The part (the writer's cut) its setter stands in.
    pub part: usize,
    pub hash: u32,
    pub name: String,
    pub needs: String,
    pub why: String,
    pub guess: bool,
    pub defeats: Vec<u64>,
}

/// Each flag hash a `flag:#` word in `needs` names.
pub(super) fn named<'n>(needs: impl Iterator<Item = &'n str>) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for n in needs {
        for word in n.split("flag:#").skip(1) {
            let hex: String = word.chars().take_while(char::is_ascii_hexdigit).collect();
            if let Ok(h) = u32::from_str_radix(&hex, 16) {
                out.insert(h);
            }
        }
    }
    out
}

/// Each of the flags `named` that a shutter or lift on `map`, an enemy
/// counter there or a chest's graph reads, with what sets it: the part
/// its setters stand in, and their need. One no setter on a part sets
/// is in `unset`.
#[allow(clippy::too_many_arguments)]
pub(super) fn sets(
    romfs: &Romfs,
    map: &str,
    book: &Book,
    whole: &Whole,
    flagmap: &crate::flagmap::Graph,
    parts: &Parts,
    named: &BTreeSet<u32>,
    unset: &mut Vec<u32>,
) -> Result<Vec<Set>> {
    let level = &parts.floor.level;
    let graph = level.graph();
    let mut found: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    let gates = whole.shutters.iter().chain(&whole.lifts);
    for g in gates.filter(|g| level.placement(g.hash).is_ok()) {
        locks_in(&g.expr, &mut found);
    }
    for g in &whole.chest_gates {
        locks_in(&g.expr, &mut found);
    }
    let linked = |h| crate::warp::linked(romfs, map, h, None);
    for (_, name, setters) in counter_locks(&level.placed, linked)? {
        found.entry(name).or_default().extend(setters);
    }
    found.retain(|name, _| named.contains(&murmur3(name.as_bytes())));
    // Each face's part, as today's derive gives each its room.
    let room: Vec<Option<u32>> = (parts.floor.zone.iter())
        .map(|z| z.and_then(|z| u32::try_from(parts.part[z]).ok()))
        .collect();
    let kinds: BTreeMap<u32, &Kind> = book.kinds.iter().map(|k| (k.hash, k)).collect();
    let kind_at = |p: &Placement| kinds.get(&murmur3(p.name.as_bytes())).copied();
    let room_at = |p: &Placement| u32::try_from(parts.at(p.pose.at)?).ok();
    let setters = Setters {
        flagmap,
        level,
        graph: &graph,
        room: &room,
        whole,
        kind_at: &kind_at,
        room_at: &room_at,
    };
    let mut out = vec![];
    for (name, by) in found {
        let (lock, kinds) = setters.lock(&name, by, None);
        // The part its setters stand in, never the room its name gives.
        let part = (lock.setters.iter())
            .filter_map(|h| level.placement(*h).ok())
            .find_map(|p| parts.at(p.pose.at));
        let Some(part) = part else {
            continue;
        };
        let (needs, why, guess) = flag_rule(&lock, &kinds, &BTreeMap::new());
        out.push(Set {
            part,
            hash: lock.hash(),
            name: crate::derive::words(&lock.name),
            needs,
            why,
            guess,
            defeats: lock.defeats.clone(),
        });
    }
    let set: BTreeSet<u32> = out.iter().map(|s| s.hash).collect();
    unset.extend(named.iter().filter(|h| !set.contains(h)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each `flag:#` word's hash, once, wherever it stands in a need.
    #[test]
    fn a_needs_flag_words_are_named() {
        let needs = [
            "flag:#f2a863c4",
            "lens and (flag:#0000beef or swim)",
            "always",
        ];
        assert_eq!(
            named(needs.into_iter()),
            BTreeSet::from([0xf2a8_63c4, 0xbeef])
        );
    }
}

//! The doors the game keeps shut until a flag. A link from one room to
//! another past a shutter waits on the flags its locks hold it shut on
//! that way, read as today's derive reads them ([`Setters::locks`],
//! [`wait_on`]): a lattice on one side of its door bars that side alone,
//! and a room that locks Link in until he clears it lets him in. A
//! shutter whose kind needs more than `always` asks that by its kind, in
//! the engine as in today's derive. The engine leaves a shutter its kind
//! names by name alone out, so its walk crosses it as open floor: the
//! rooms cut the parts at its door, and the link between them takes the
//! flags.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3};

use crate::derive::ALWAYS;
use crate::derive::rooms::floor::Floor;
use crate::derive::rooms::inputs::Whole;
use crate::derive::rooms::locks::Setters;
use crate::derive::rooms::seen::wait_on;
use crate::map::zone_links::{Parts, passes};
use crate::rules::Book;
use crate::rules::kinds::Kind;
use crate::warp::Placement;

/// `parts`' links from one room to another (`room_of`, by part) past a
/// shutter, each given the `flag:#` words its locks hold it shut on that
/// way. `floor` is today's reading of the map (`area` for an overworld
/// one).
#[allow(clippy::too_many_arguments)]
pub(super) fn shut(
    romfs: &Romfs,
    map: &str,
    book: &Book,
    whole: &Whole,
    flagmap: &crate::flagmap::Graph,
    parts: &mut Parts,
    floor: &Floor,
    area: bool,
    room_of: &[Option<u32>],
) -> Result<()> {
    let room = |z: usize| room_of[parts.part[z]];
    let level = &parts.floor.level;
    let graph = level.graph();
    let faces: Vec<Option<u32>> = (parts.floor.zone.iter())
        .map(|z| z.and_then(room))
        .collect();
    let kinds: BTreeMap<u32, &Kind> = book.kinds.iter().map(|k| (k.hash, k)).collect();
    let kind_at = |p: &Placement| kinds.get(&murmur3(p.name.as_bytes())).copied();
    let room_at = |p: &Placement| parts.zone(p.pose.at).and_then(room);
    let setters = Setters {
        flagmap,
        level,
        graph: &graph,
        room: &faces,
        whole,
        kind_at: &kind_at,
        room_at: &room_at,
    };
    let locks = setters.locks(romfs, map, floor, area)?;
    let shutters: Vec<(u64, [f32; 3])> = (floor.obstacles.iter())
        .filter(|(h, k, _)| k.needs == ALWAYS && locks.contains_key(h))
        .filter_map(|(h, ..)| Some((*h, floor.level.placement(*h).ok()?.pose.at)))
        .collect();
    let mut words = vec![];
    for l in &parts.links {
        let mut needs = vec![];
        if let (Some(from), Some(to)) = (room(l.from), room(l.to))
            && from != to
        {
            let past = shutters
                .iter()
                .filter(|(_, at)| passes(*at, l.leave, l.land));
            for (h, _) in past {
                let mut why = String::new();
                wait_on(
                    &locks,
                    *h,
                    "",
                    (from, to),
                    (&mut why, &mut needs, &mut false),
                );
            }
        }
        words.push(needs);
    }
    for (l, needs) in parts.links.iter_mut().zip(words) {
        l.needs.extend(needs);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};
    use std::path::Path;

    use super::*;
    use crate::derive::rooms::Scope;
    use crate::derive::zones::{flags, rooms};
    use crate::map::zone_links::parts_both;
    use crate::rules::kinds::Kind;

    /// The Deku Tree, from the dump, at the child's reach: the scrub's
    /// room (1) locks Link in until he beats the scrub, so a link out of
    /// it past its shutters waits on the room's flag, and one in doesn't.
    /// The flag is written with the scrub that sets it. A link inside one
    /// room is as the engine gave it, and so are links between rooms no
    /// flag shuts.
    #[test]
    fn a_shutter_on_a_flag_gates_the_link_through_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let book = Book::load().unwrap();
        let scope = Scope::of(&romfs, "deku-tree").unwrap();
        let map = scope.maps[0].0.as_str();
        let whole = Whole::of(&romfs).unwrap();
        let flagmap = crate::flagmap::Graph::dev().unwrap();
        let kinds: HashMap<u32, &Kind> = book.kinds.iter().map(|k| (k.hash, k)).collect();
        let floor = Floor::of(&romfs, game, map, None, &kinds).unwrap();
        let mut parts = parts_both(&romfs, game, map, true).unwrap();
        let zones: Vec<Option<u32>> = parts.floor.zones.iter().map(|z| z.room).collect();
        let cut = rooms::cut(&zones, &parts.part, &parts.links);
        parts.part = cut.part;
        let before = parts.links.clone();
        shut(
            &romfs, map, &book, &whole, &flagmap, &mut parts, &floor, false, &cut.room,
        )
        .unwrap();
        let room = |z: usize| cut.room[parts.part[z]];
        let flag = "flag:#64edd2f3";
        let way = |a: u32, b: u32| {
            (parts.links.iter())
                .filter(|l| room(l.from) == Some(a) && room(l.to) == Some(b))
                .collect::<Vec<_>>()
        };
        let out = way(1, 0);
        assert!(out.iter().any(|l| l.needs.contains(flag)), "{out:?}");
        let into = way(0, 1);
        assert!(!into.is_empty());
        assert!(into.iter().all(|l| !l.needs.contains(flag)), "{into:?}");
        // What a link gains it gains between rooms, and only flags.
        let mut free = 0;
        for (was, now) in before.iter().zip(&parts.links) {
            let gained: Vec<&String> = now.needs.difference(&was.needs).collect();
            let (a, b) = (room(now.from), room(now.to));
            if a == b {
                assert!(gained.is_empty(), "{now:?}");
            }
            assert!(gained.iter().all(|w| w.starts_with("flag:#")), "{now:?}");
            free += usize::from(a != b && gained.is_empty() && a != Some(1) && b != Some(1));
        }
        assert!(free > 0, "every door elsewhere shut on a flag");
        let named = BTreeSet::from([0x64ed_d2f3]);
        let set = flags::sets(
            &romfs,
            map,
            &book,
            &whole,
            &flagmap,
            &parts,
            &named,
            &mut vec![],
        )
        .unwrap();
        let scrub = set.iter().find(|s| s.hash == 0x64ed_d2f3).unwrap();
        assert_eq!(scrub.needs, "beat-deku-scrub", "{}", scrub.why);
    }
}

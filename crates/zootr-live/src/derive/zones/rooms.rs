//! A dungeon's rooms in the zones writer: the age its zones are read at,
//! and the engine's parts cut by the room of each zone, which the writer
//! letters and files room by room. The engine's parts stay as they are.

use std::collections::VecDeque;

use anyhow::{Result, bail};

use super::super::rooms::Scope;
use crate::derive::rooms::confirmed::{node, split};
use crate::map::zone_links::{ZoneLink, strong};
use crate::rules::PlaceRule;
use crate::rules::rooms::Key;

/// A written part: its room, and its key there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Node {
    pub room: u32,
    pub key: Key,
}

impl Node {
    /// Its node as today's derive numbers it.
    pub fn number(self) -> u32 {
        node(self.room, self.key)
    }

    /// The written part today's derive numbers `n`.
    pub fn of(n: u32) -> Self {
        let (room, key) = split(n);
        Self { room, key }
    }
}

/// The age a scope's zones are read at: `child` as [`parts`] takes it,
/// and whether both ages enter it ([`parts_both`]).
///
/// [`parts`]: crate::map::zone_links::parts
/// [`parts_both`]: crate::map::zone_links::parts_both
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Age {
    pub child: Option<bool>,
    pub both: bool,
}

/// The age `scope`'s zones are read at: an area's by its map's name
/// (none), a dungeon's by its `[[inside]]` rule in `insides`. One that
/// says `child` or `adult` alone reads the dungeon at that age. One both
/// ages enter (`always`, or no rule) is read at the reach its place names
/// (`reach`, the child's where true): the child's for a child's dungeon,
/// whose every jump, hover and climb the adult makes too.
pub(super) fn age(scope: &Scope, insides: &[PlaceRule], reach: Option<bool>) -> Result<Age> {
    let one = |child| Ok(Age { child, both: false });
    if scope.is_area() {
        return one(None);
    }
    let rule = insides.iter().find(|r| r.place == scope.node);
    let needs = rule.map(|r| r.needs.trim());
    match needs {
        Some("child") => one(Some(true)),
        Some("adult") => one(Some(false)),
        Some("always") | None if reach.is_some() => Ok(Age {
            child: reach,
            both: true,
        }),
        _ => bail!(
            "{}: the zones writer reads a dungeon at one age, and {}: a child's dungeon both ages enter says so in its place.toml (`zones-reach = \"child\"`), an adult's names his age alone in its [[inside]] rule",
            scope.label,
            match needs {
                Some(needs) => format!("its rule says `{needs}`"),
                None => "it has no rule".to_owned(),
            }
        ),
    }
}

/// The engine's parts as the writer writes them.
#[derive(Debug, PartialEq)]
pub(super) struct Cut {
    /// Each zone's written part.
    pub part: Vec<usize>,
    pub count: usize,
    /// Each written part's room: none for one no room holds.
    pub room: Vec<Option<u32>>,
    /// The zones no room holds, left out.
    pub roomless: Vec<usize>,
}

/// The engine's parts (`part`, by zone) cut by the room of each zone
/// (`rooms`), then inside one room by what stays joined both ways by
/// `links` that need nothing without leaving it.
pub(super) fn cut(rooms: &[Option<u32>], part: &[usize], links: &[ZoneLink]) -> Cut {
    let n = rooms.len();
    let free: Vec<(usize, usize)> = (links.iter())
        .filter(|l| l.needs.is_empty() && part[l.from] == part[l.to])
        .map(|l| (l.from, l.to))
        .collect();
    // A zone no room holds takes the room of the zones freely joined to
    // it in its engine part, the nearest first.
    let mut next = vec![vec![]; n];
    for &(a, b) in &free {
        next[a].push(b);
        next[b].push(a);
    }
    let mut room = rooms.to_vec();
    let mut todo: VecDeque<usize> = (0..n).filter(|&z| room[z].is_some()).collect();
    while let Some(z) = todo.pop_front() {
        for &w in &next[z] {
            if room[w].is_none() {
                room[w] = room[z];
                todo.push_back(w);
            }
        }
    }
    let inside: Vec<(usize, usize)> = (free.into_iter())
        .filter(|&(a, b)| room[a] == room[b])
        .collect();
    let part = strong(n, &inside);
    let count = part.iter().max().map_or(0, |m| m + 1);
    let mut of = vec![None; count];
    for (z, &p) in part.iter().enumerate() {
        of[p] = room[z];
    }
    Cut {
        part,
        count,
        room: of,
        roomless: (0..n).filter(|&z| room[z].is_none()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derive::zones::links::moves;
    use crate::map::zone_links::Needs;
    use crate::rules::rooms::{MAIN, Via};

    /// A walk from zone `from` to zone `to` that needs `needs`.
    fn walk(from: usize, to: usize, needs: &[&str]) -> ZoneLink {
        ZoneLink {
            from,
            to,
            via: Via::Walk,
            leave: [from as f32, 0.0, 0.0],
            land: [to as f32, 0.0, 0.0],
            by: None,
            needs: needs.iter().map(|w| (*w).to_owned()).collect::<Needs>(),
        }
    }

    /// Each way of `links` both ways between `a` and `b`.
    fn both(a: usize, b: usize) -> [ZoneLink; 2] {
        [walk(a, b, &[]), walk(b, a, &[])]
    }

    /// One engine part across rooms 1 and 2 is a part in each, joined by
    /// a link each way that needs nothing.
    #[test]
    fn a_part_across_two_rooms_is_one_in_each_joined_both_ways() {
        let links = both(0, 1);
        let cut = cut(&[Some(1), Some(2)], &[0, 0], &links);
        assert_eq!(cut.count, 2);
        assert_ne!(cut.part[0], cut.part[1]);
        assert_eq!(cut.room[cut.part[0]], Some(1));
        assert_eq!(cut.room[cut.part[1]], Some(2));
        let node: Vec<Option<Node>> = (cut.room.iter())
            .map(|r| r.map(|room| Node { room, key: MAIN }))
            .collect();
        let written = moves(&links, &cut.part, &node, &[]).unwrap();
        let ends: Vec<(u32, u32, String)> = (written.iter())
            .map(|m| (m.from.room, m.to.room, m.needs()))
            .collect();
        assert_eq!(ends, [(1, 2, "always".into()), (2, 1, "always".into())]);
    }

    /// Two pieces of room 1 that meet only through room 2 are two parts,
    /// though the engine's is one; a zone no room holds takes the room of
    /// the zones it's freely joined to, and one joined to none is left
    /// out.
    #[test]
    fn a_rooms_pieces_that_meet_only_through_another_are_two_parts() {
        let links: Vec<ZoneLink> = [both(0, 2), both(1, 2), both(3, 0)]
            .into_iter()
            .flatten()
            .chain([walk(0, 1, &["hover-jump"])])
            .collect();
        let rooms = [Some(1), Some(1), Some(2), None, None];
        let cut = cut(&rooms, &[0, 0, 0, 0, 1], &links);
        assert_eq!(cut.count, 4, "{cut:?}");
        let [a, b, c, d, e] = [0, 1, 2, 3, 4].map(|z| cut.part[z]);
        assert_ne!(a, b);
        assert_eq!(a, d);
        assert_eq!(
            [cut.room[a], cut.room[b], cut.room[c]],
            [Some(1), Some(1), Some(2)]
        );
        assert_eq!(cut.room[e], None);
        assert_eq!(cut.roomless, [4]);
    }

    /// The age of a dungeon's zones comes from its `[[inside]]` rule, the
    /// Well's a child's; an area's from its map. A dungeon both ages enter
    /// (`always`, or no rule) is read at the child's reach where its place
    /// says so, and refused where it doesn't, the message naming both ways
    /// out.
    #[test]
    fn a_dungeon_both_ages_enter_is_read_at_the_childs_reach_where_it_says() {
        let book = crate::rules::Book::load().unwrap();
        let dungeon = |node: &str| Scope {
            node: node.into(),
            label: node.into(),
            maps: vec![(node.into(), None)],
            boss: None,
        };
        let well = crate::known::map::BOTTOM_OF_THE_WELL.get();
        let one = |child| Age { child, both: false };
        let well = age(&dungeon(well), &book.insides, None).unwrap();
        assert_eq!(well, one(Some(true)));
        let hill = Scope {
            maps: vec![("FakeHill_Child".into(), Some(1))],
            ..dungeon("FakeHill")
        };
        assert_eq!(age(&hill, &[], None).unwrap(), one(None));
        let rule = |needs: &str| -> PlaceRule {
            toml::from_str(&format!("place = \"FakeCave\"\nneeds = \"{needs}\"\n")).unwrap()
        };
        let cave = |rules: &[PlaceRule], reach| age(&dungeon("FakeCave"), rules, reach);
        assert_eq!(cave(&[rule("adult")], None).unwrap(), one(Some(false)));
        let both = Age {
            child: Some(true),
            both: true,
        };
        for rules in [vec![rule("always")], vec![]] {
            assert_eq!(cave(&rules, Some(true)).unwrap(), both);
            let err = format!("{:#}", cave(&rules, None).unwrap_err());
            assert!(
                err.contains("zones-reach") && err.contains("[[inside]]"),
                "{err}"
            );
        }
        for rules in [vec![rule("child or adult")]] {
            let err = cave(&rules, Some(true)).unwrap_err();
            assert!(format!("{err:#}").contains("one age"), "{err:#}");
        }
    }
}

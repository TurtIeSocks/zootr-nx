//! Which parts of a place's rooms a move joins and which it drops
//! (hand-owned places spec, A5 steps 3 and 4), and its links re-pointed.

use std::collections::{BTreeMap, BTreeSet};

use zootr_logic::rules::rooms::{Key, Link, MAIN};

/// A room by its node and number.
pub(super) type RoomId = (String, u32);

/// A room as the move reads it.
#[derive(Default)]
pub(super) struct Shape {
    pub parts: BTreeSet<Key>,
    /// Parts a hand rule names by their region: kept as they are.
    pub pinned: BTreeSet<Key>,
    /// Parts some entry stands in.
    pub holds: BTreeSet<Key>,
    pub ways: Vec<Way>,
}

/// One link, as the move reads it.
pub(super) struct Way {
    pub from: Key,
    pub to: u32,
    pub to_part: Key,
    /// Needs nothing: `always`, no tool for its way, not switched off.
    pub free: bool,
}

/// Each part's key after the move, and the parts it drops.
#[derive(Default)]
pub(super) struct Remap {
    keys: BTreeMap<(RoomId, Key), Key>,
    dropped: BTreeSet<(RoomId, Key)>,
}

impl Remap {
    /// Part `part` of `room` after the move: `None` once dropped. A room
    /// the move doesn't hold keeps its parts.
    pub fn at(&self, room: &RoomId, part: Key) -> Option<Key> {
        let key = (self.keys.get(&(room.clone(), part))).map_or(part, |k| *k);
        (!self.dropped.contains(&(room.clone(), key))).then_some(key)
    }

    /// How many parts joined another.
    pub fn merged(&self) -> usize {
        (self.keys.iter()).filter(|((_, p), k)| p != *k).count()
    }

    /// How many parts it drops, the ones joined to them aside.
    pub fn dropped(&self) -> usize {
        self.dropped.len()
    }
}

/// The parts of `shapes` joined and dropped: two parts join when a free
/// link runs each way between them, and a group keeps its lowest key, or
/// is the room itself when [`MAIN`] is in it. Then a part that holds
/// nothing and has no link out goes, with its links in, until none is
/// left.
pub(super) fn remap(shapes: &BTreeMap<RoomId, Shape>) -> Remap {
    let mut out = Remap::default();
    for (room, shape) in shapes {
        let mut group: BTreeMap<Key, Key> = shape.parts.iter().map(|&p| (p, p)).collect();
        let free = |a: Key, b: Key| {
            (shape.ways.iter()).any(|w| w.free && w.to == room.1 && w.from == a && w.to_part == b)
        };
        for w in shape.ways.iter().filter(|w| w.to == room.1) {
            let (a, b) = (w.from, w.to_part);
            let pinned = shape.pinned.contains(&a) || shape.pinned.contains(&b);
            if a == b || pinned || !free(a, b) || !free(b, a) {
                continue;
            }
            let (ga, gb) = (find(&group, a), find(&group, b));
            // The lower key leads, so `a` leads any group it's in.
            group.insert(ga.max(gb), ga.min(gb));
        }
        for &p in &shape.parts {
            out.keys.insert((room.clone(), p), find(&group, p));
        }
    }
    while let Some(dead) = dead_end(shapes, &out) {
        out.dropped.insert(dead);
    }
    out
}

/// The group `part` is in, by its leading key.
fn find(group: &BTreeMap<Key, Key>, mut part: Key) -> Key {
    while let Some(&up) = group.get(&part).filter(|&&up| up != part) {
        part = up;
    }
    part
}

/// A part of `shapes`, not yet dropped, that holds nothing and has no
/// link out.
fn dead_end(shapes: &BTreeMap<RoomId, Shape>, remap: &Remap) -> Option<(RoomId, Key)> {
    for (room, shape) in shapes {
        let mut led: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
        for &p in &shape.parts {
            led.entry(remap.keys[&(room.clone(), p)])
                .or_default()
                .push(p);
        }
        for (lead, members) in led {
            let kept =
                (members.iter()).any(|p| shape.pinned.contains(p) || shape.holds.contains(p));
            if lead == MAIN || kept || remap.at(room, lead).is_none() {
                continue;
            }
            let out = (shape.ways.iter())
                .filter(|w| remap.at(room, w.from) == Some(lead))
                .any(|w| {
                    let to = (room.0.clone(), w.to);
                    remap
                        .at(&to, w.to_part)
                        .is_some_and(|t| (&to, t) != (room, lead))
                });
            if !out {
                return Some((room.clone(), lead));
            }
        }
    }
    None
}

/// `needs` joined by `or`: `always` when one is, the rule alone when
/// all are one.
pub(super) fn any_of(needs: &[&str]) -> String {
    let mut seen: Vec<&str> = vec![];
    for n in needs {
        if !seen.contains(n) {
            seen.push(n);
        }
    }
    match seen.as_slice() {
        _ if seen.contains(&zootr_logic::rules::ALWAYS) => zootr_logic::rules::ALWAYS.to_owned(),
        [one] => (*one).to_owned(),
        _ => (seen.iter().map(|n| format!("({n})")))
            .collect::<Vec<_>>()
            .join(" or "),
    }
}

/// `room`'s links re-pointed by `remap`: one to a dropped part or inside
/// a group goes, and those left with one key become one link, their
/// rules joined by `or`.
pub(super) fn links(room: &RoomId, links: &[Link], remap: &Remap) -> Vec<Link> {
    let mut out: Vec<Link> = vec![];
    for l in links {
        let to = (room.0.clone(), l.to);
        let (Some(from), Some(to_part)) = (remap.at(room, l.from), remap.at(&to, l.to_part)) else {
            continue;
        };
        if l.to == room.1 && from == to_part {
            continue;
        }
        let same = |o: &&mut Link| (o.from, o.to, o.to_part, o.via) == (from, l.to, to_part, l.via);
        match out.iter_mut().find(same) {
            Some(o) => {
                o.needs = any_of(&[&o.needs, &l.needs]);
                o.why = format!("{}; or {}", o.why, l.why);
                o.guess |= l.guess;
                o.off &= l.off;
                for e in &l.evidence {
                    if !o.evidence.contains(e) {
                        o.evidence.push(e.clone());
                    }
                }
            }
            None => out.push(Link {
                from,
                to_part,
                ..l.clone()
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(s: &str) -> Key {
        s.parse().unwrap()
    }

    fn way(from: &str, to: u32, to_part: &str, free: bool) -> Way {
        Way {
            from: k(from),
            to,
            to_part: k(to_part),
            free,
        }
    }

    fn room(n: u32) -> RoomId {
        ("FakeDungeon".to_owned(), n)
    }

    fn shape(parts: &[&str], holds: &[&str], ways: Vec<Way>) -> Shape {
        Shape {
            parts: parts.iter().map(|p| k(p)).collect(),
            pinned: BTreeSet::new(),
            holds: holds.iter().map(|p| k(p)).collect(),
            ways,
        }
    }

    /// Two parts free both ways join, under the room's own key when it's
    /// one of them; a one-way or a costly pair stays apart.
    #[test]
    fn parts_free_both_ways_join_under_the_lowest_key() {
        let ways = vec![
            way("a", 1, "b", true),
            way("b", 1, "a", true),
            way("c", 1, "d", true),
            way("d", 1, "c", true),
            way("d", 1, "e", true),
            way("e", 1, "d", true),
            way("a", 1, "f", true),
            way("f", 1, "a", false),
            way("a", 1, "c", false),
            way("c", 1, "a", false),
        ];
        let shapes = BTreeMap::from([(
            room(1),
            shape(&["a", "b", "c", "d", "e", "f"], &["b", "c", "f"], ways),
        )]);
        let remap = remap(&shapes);
        let at = |p| remap.at(&room(1), k(p)).map(|k| k.to_string());
        assert_eq!(at("b").as_deref(), Some("a"));
        assert_eq!(at("e").as_deref(), Some("c"), "d and e join c through d");
        assert_eq!(at("f").as_deref(), Some("f"), "its way back costs");
        assert_eq!(remap.merged(), 3);
    }

    /// A part that holds nothing and leads nowhere goes, and so does one
    /// whose only way out led there; a part held or pinned stays.
    #[test]
    fn dead_ends_go_until_none_is_left() {
        let ways = vec![
            way("a", 1, "b", false),
            way("b", 1, "c", false),
            way("a", 1, "d", false),
            way("a", 2, "a", false),
        ];
        let mut one = shape(&["a", "b", "c", "d", "e"], &[], ways);
        one.pinned.insert(k("e"));
        let two = shape(&["a", "b"], &["b"], vec![way("b", 1, "d", false)]);
        let shapes = BTreeMap::from([(room(1), one), (room(2), two)]);
        let remap = remap(&shapes);
        let at = |r, p| remap.at(&room(r), k(p)).map(|k| k.to_string());
        assert_eq!(
            (at(1, "b"), at(1, "c")),
            (None, None),
            "c is a dead end, then b"
        );
        assert_eq!(at(1, "d"), None, "links in from two rooms, none out");
        assert_eq!(at(1, "e").as_deref(), Some("e"), "pinned");
        assert_eq!(at(2, "b").as_deref(), Some("b"), "it holds an entry");
    }

    #[test]
    fn rules_join_by_or() {
        assert_eq!(any_of(&["bombs", "bombs"]), "bombs");
        assert_eq!(any_of(&["bombs", "hammer"]), "(bombs) or (hammer)");
        assert_eq!(any_of(&["bombs", "always"]), "always");
    }
}

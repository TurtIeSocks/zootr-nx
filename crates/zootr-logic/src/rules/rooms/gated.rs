//! What a dungeon or an area loses when one kind of link closes: the
//! checks Link no longer reaches from where he lands, and the parts he
//! still reaches but can no longer leave (`zootr logic gated`). Its room
//! files make one graph, a node per room and part. Every need is taken as
//! met, so it measures the links alone.

use std::collections::{BTreeMap, BTreeSet};

use super::{Entry, Link, MAIN, RoomFile, Via};
use crate::rules::rooms::Key;

/// A room's part.
type Node = (u32, Key);

/// One folder's rooms with some links closed, against all of them open.
#[derive(Debug, Default, PartialEq)]
pub struct Gated {
    /// Checks in a part reached with every link and lost with some
    /// closed: room, hash and name.
    pub checks: Vec<(u32, u64, String)>,
    /// Parts still reached that reach no exit once the links close, though
    /// they did with them open.
    pub stuck: Vec<Node>,
    /// The closed links that leave a part Link reaches.
    pub closed: Vec<String>,
}

/// `rooms` with every link `closed` picks shut. Link starts at each
/// arrival's part and leaves through each exit's.
pub fn gated(rooms: &[RoomFile], closed: impl Fn(&Link) -> bool) -> Gated {
    let node = |r: &RoomFile, part: Option<Key>| (r.room, part.unwrap_or(MAIN));
    let starts: BTreeSet<Node> = (rooms.iter())
        .flat_map(|r| r.arrival.iter().map(move |a| node(r, a.part)))
        .collect();
    let exits: BTreeSet<Node> = (rooms.iter())
        .flat_map(|r| r.exit.iter().map(move |e| node(r, e.part)))
        .collect();
    // [`super::tree::rooms_in`] lays nothing over anything, so an `off`
    // entry of yours sits beside the derived link it switches off.
    let off: BTreeSet<(u32, String)> = (rooms.iter())
        .flat_map(|r| (r.link.iter().filter(|l| l.off)).map(|l| (r.room, l.key())))
        .collect();
    let on = |room: u32, l: &Link| {
        let mut keys = std::iter::once(l.key()).chain(l.loose());
        !keys.any(|k| off.contains(&(room, k)))
    };
    let all: Vec<(Node, &Link)> = (rooms.iter())
        .flat_map(|r| {
            (r.link.iter().filter(move |l| on(r.room, l))).map(move |l| ((r.room, l.from), l))
        })
        .collect();
    let open: Vec<(Node, &Link)> = all.iter().copied().filter(|(_, l)| !closed(l)).collect();
    let all_reach = reach(&starts, &all);
    let open_reach = reach(&starts, &open);
    let leaves = |n: Node, links: &[(Node, &Link)]| !reach(&[n].into(), links).is_disjoint(&exits);
    let checks = (rooms.iter())
        .flat_map(|r| r.check.iter().map(move |c| (node(r, c.part), c)))
        .filter(|(n, _)| all_reach.contains(n) && !open_reach.contains(n))
        .map(|((room, _), c)| (room, c.hash, c.name.clone()))
        .collect();
    let stuck = (open_reach.iter())
        .filter(|&&n| leaves(n, &all) && !leaves(n, &open))
        .copied()
        .collect();
    let closed = (all.iter())
        .filter(|(n, l)| closed(l) && all_reach.contains(n))
        .map(|((room, from), l)| format!("{room}{from} to {}{}: {}", l.to, l.to_part, l.why))
        .collect();
    Gated {
        checks,
        stuck,
        closed,
    }
}

/// The parts `links` lead to from `starts`, the starts included.
fn reach(starts: &BTreeSet<Node>, links: &[(Node, &Link)]) -> BTreeSet<Node> {
    let mut seen = starts.clone();
    let mut todo: Vec<Node> = starts.iter().copied().collect();
    while let Some(at) = todo.pop() {
        for (_, l) in links.iter().filter(|(from, _)| *from == at) {
            if seen.insert((l.to, l.to_part)) {
                todo.push((l.to, l.to_part));
            }
        }
    }
    seen
}

/// The path a report's file starts under: its `# path.toml` line. A room
/// file's own first line is a comment too, but names no file.
fn header(line: &str) -> Option<&str> {
    (line.strip_prefix("# ")).filter(|p| p.ends_with(".toml") && !p.contains(' '))
}

/// The rooms in `texts`, by path: each a room's standard file, or
/// derive's report of an area not yet derived (each file under a `# path`
/// line, then derive's own summary), grouped by place.
fn folders(texts: &[(String, String)]) -> anyhow::Result<BTreeMap<String, Vec<RoomFile>>> {
    let mut files: Vec<(String, String)> = vec![];
    for (path, text) in texts {
        if text.lines().next().and_then(header).is_none() {
            files.push((path.clone(), text.clone()));
            continue;
        }
        for line in text.lines() {
            if line.contains(" room files derived, not written, for ") {
                break;
            }
            match (header(line), files.last_mut()) {
                (Some(path), _) => files.push((path.to_owned(), String::new())),
                (None, Some((_, body))) => {
                    body.push_str(line);
                    body.push('\n');
                }
                (None, None) => {}
            }
        }
    }
    files.retain(|(p, _)| p.ends_with(".toml"));
    let mut out: BTreeMap<String, Vec<RoomFile>> = BTreeMap::new();
    for (place, file) in super::tree::rooms_in(&files)? {
        out.entry(place).or_default().push(file);
    }
    Ok(out)
}

/// Print what closing every real jump costs each folder of room files in
/// `texts` (see [`folders`]). A folder that loses nothing prints one line.
pub fn print(texts: &[(String, String)]) -> anyhow::Result<()> {
    for (folder, rooms) in folders(texts)? {
        let g = gated(&rooms, real_jump);
        println!(
            "{folder}: {} rooms, {} checks lost, {} parts stuck, {} jumps closed",
            rooms.len(),
            g.checks.len(),
            g.stuck.len(),
            g.closed.len()
        );
        if g.checks.is_empty() && g.stuck.is_empty() {
            continue;
        }
        let name = |room: u32| {
            rooms
                .iter()
                .find(|r| r.room == room)
                .map_or("?", |r| &r.name)
        };
        g.closed.iter().for_each(|c| println!("  closed {c}"));
        for (room, hash, check) in &g.checks {
            println!("  lost {check} ({hash}) in {}", name(*room));
        }
        for (room, part) in &g.stuck {
            println!("  stuck in {room}{part} ({})", name(*room));
        }
    }
    Ok(())
}

/// A jump link over a real gap. Derive also tags as a jump the seam the
/// navmesh leaves at a door, a shutter or a Lens floor, and names the
/// actor after the gap (`level gap 1.2 m: ...; Door Chain Lock ...`):
/// Link walks those. Terrain no run has walked is still a gap.
pub fn real_jump(l: &Link) -> bool {
    const TERRAIN: &str = "on terrain floor no live run has walked";
    l.via == Via::Jump && l.why.split("; ").skip(1).all(|s| s == TERRAIN)
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::split;
    use super::*;

    /// Main part `a` lands Link and leaves by an exit. A walk goes to `b`
    /// and back, a jump from `b` to `c`, which holds a chest, and a drop
    /// back to `a`.
    const ROOM: &str = r#"
room = 1
name = "Fake Room"

[[part]]
key = "b"
at = "0,0,0"
why = "test"

[[part]]
key = "c"
at = "0,0,0"
why = "test"

[[arrival]]
hash = 1
name = "In"

[[exit]]
hash = 2
name = "Out"

[[link]]
to = "b"
needs = "always"
via = "walk"
why = "walk, 3 edges"

[[link]]
from = "b"
to = "a"
needs = "always"
via = "walk"
why = "walk, 3 edges"

[[link]]
from = "b"
to = "c"
needs = "always"
via = "jump"
why = "level gap 1.5 m: within a running jump (2.0 m)"

[[link]]
from = "c"
to = "a"
needs = "always"
via = "drop"
why = "drop 2.0 m"

[[check]]
hash = 7
name = "Fake chest"
needs = "always"
why = "test"
part = "c"
"#;

    fn room(text: &str) -> RoomFile {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn closing_the_jump_loses_the_part_past_it_and_its_check() {
        let g = gated(&[room(ROOM)], real_jump);
        assert_eq!(g.checks, vec![(1, 7, "Fake chest".to_owned())]);
        assert!(g.stuck.is_empty());
        assert_eq!(g.closed.len(), 1);
    }

    #[test]
    fn a_part_dropped_into_and_left_only_by_a_jump_is_stuck() {
        // The drop now goes from the main part down into `c`, and the jump
        // is the only way back up.
        let text = ROOM
            .replace("from = \"b\"\nto = \"c\"", "from = \"c\"\nto = \"a\"")
            .replace(
                "from = \"c\"\nto = \"a\"\nneeds = \"always\"\nvia = \"drop\"",
                "to = \"c\"\nneeds = \"always\"\nvia = \"drop\"",
            );
        let g = gated(&[room(&text)], real_jump);
        assert!(g.checks.is_empty(), "{g:?}");
        assert_eq!(g.stuck, vec![(1, Key(2))]);
    }

    #[test]
    fn a_room_left_by_a_link_into_the_next_one_reaches_its_exit() {
        // The fake room's exit moves to room 2, past a walk from `b`: the
        // jump's loss is the same, and nothing is stuck.
        let first = ROOM.replace("[[exit]]\nhash = 2\nname = \"Out\"\n", "")
            + "\n[[link]]\nfrom = \"b\"\nto = \"2a\"\nneeds = \"always\"\nvia = \"door\"\nwhy = \"door\"\n";
        let second = "room = 2\nname = \"Fake Next\"\n\n[[exit]]\nhash = 2\nname = \"Out\"\n";
        let g = gated(&[room(&first), room(second)], real_jump);
        assert_eq!(g.checks, vec![(1, 7, "Fake chest".to_owned())]);
        assert!(g.stuck.is_empty(), "{g:?}");
    }

    /// Alone, or one of yours beside the derived link it switches off:
    /// `rooms_in` lays neither over the other.
    #[test]
    fn a_link_switched_off_is_no_way_through() {
        let alone = ROOM.replace("via = \"jump\"", "via = \"jump\"\noff = true");
        let beside = ROOM.to_owned()
            + "\n[[link]]\nfrom = \"b\"\nto = \"c\"\nneeds = \"always\"\nvia = \"jump\"\noff = true\nwhy = \"x\"\n";
        for text in [alone, beside] {
            let g = gated(&[room(&text)], |_| false);
            assert!(g.closed.is_empty() && g.checks.is_empty(), "{g:?}");
            let shut = gated(&[room(&text)], real_jump);
            assert!(shut.checks.is_empty() && shut.closed.is_empty(), "{shut:?}");
        }
    }

    #[test]
    fn a_derive_report_splits_into_its_files_without_its_summary() {
        let mut report = String::new();
        for (path, text) in split("areas/fake-area/map-fake", true, ROOM) {
            report += &format!("# {path}\n{text}\n");
        }
        let other = ROOM.replace("room = 1", "room = 2");
        for (path, text) in split("areas/fake-area/map-other", true, &other) {
            report += &format!("# {path}\n{text}\n");
        }
        report += "2 room files derived, not written, for Fake Area\n3 of 9 faces in no room\n";
        let got = folders(&[("report.txt".into(), report)]).unwrap();
        assert_eq!(got["fake-area"].len(), 2);
        assert_eq!(got["fake-area"][0].check.len(), 1);
    }

    #[test]
    fn a_seam_an_actor_spans_is_a_walk_and_terrain_is_still_a_gap() {
        let file = room(ROOM);
        let mut l = file.link[2].clone();
        assert!(real_jump(&l));
        l.why = format!("{}; Fake Door Chain Lock 1 in front", l.why);
        assert!(!real_jump(&l));
        l.why = "level gap 1.5 m: within a running jump (2.0 m); on terrain floor no live run has walked".into();
        assert!(real_jump(&l));
    }
}

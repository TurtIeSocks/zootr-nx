//! An entry of yours names a part past the main one by its letter and
//! by the spot derive wrote for it (its `[[part]]`'s `at`): `part-at`,
//! or a link's `from-at` and `to-at`. Derive letters a room's parts by
//! size, so a rederive that splits or merges one reletters others, and a
//! letter alone would then name another part without a word. The spot
//! tells: a pin whose part no longer starts there is refused, with the
//! part that does.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};

use super::{Entry, Key, MAIN, Point, Room, RoomFile, Spots, part_of, room_part};
use crate::rules::data::Origin;

/// How far a pin may stand from its part's spot, in m: both are written
/// from one f32.
const NEAR: f32 = 0.01;

/// A part an entry names: its room, the part, and the spot pinned.
struct Pin<'f> {
    origin: &'f Origin,
    key: String,
    room: u32,
    part: Key,
    at: Option<Point>,
    /// The field that holds `at`.
    field: &'static str,
}

/// Each part past the main one `file`'s entries name. A flag with `at`
/// is left out: derive checks its spot's part.
fn pins(file: &RoomFile) -> Vec<Pin<'_>> {
    fn pin<E: Entry>(e: &E, room: u32, part: Option<Key>, at: Option<Point>) -> Pin<'_> {
        Pin {
            origin: e.origin(),
            key: e.key(),
            room,
            part: part_of(part),
            at,
            field: "part-at",
        }
    }
    let room = file.room;
    let mut out: Vec<Pin> = (file.check.iter())
        .map(|c| pin(c, room, c.part, c.part_at))
        .chain(
            (file.flag.iter().filter(|f| f.at.is_none())).map(|f| pin(f, room, f.part, f.part_at)),
        )
        .chain(file.bean.iter().map(|b| pin(b, room, b.part, b.part_at)))
        .chain(file.rupee.iter().map(|r| pin(r, room, r.part, r.part_at)))
        .chain(file.level.iter().map(|l| pin(l, room, l.part, l.part_at)))
        .chain((file.exit.iter().chain(&file.arrival)).map(|s| pin(s, room, s.part, s.part_at)))
        .collect();
    for l in &file.link {
        out.push(Pin {
            field: "from-at",
            ..pin(l, room, Some(l.from), l.from_at)
        });
        out.push(Pin {
            field: "to-at",
            ..pin(l, l.to, Some(l.to_part), l.to_at)
        });
    }
    out.retain(|p| p.part != MAIN);
    out
}

/// Each part past the main one an entry of yours names has its spot.
pub(super) fn required(file: &RoomFile) -> Result<()> {
    let Some(p) = pins(file).into_iter().find(|p| p.at.is_none()) else {
        return Ok(());
    };
    bail!(
        "{}: {} names part {} without its spot: copy that [[part]]'s `at` from the room's spots.derived.toml into `{}`",
        p.origin,
        p.key,
        room_part(p.room, p.part),
        p.field
    )
}

/// Where part `part` of room `n`, beside `at` in its node, starts: what
/// a pin of yours names.
pub(super) fn spot(rooms: &[Room], at: &Room, n: u32, part: Key) -> Result<Point> {
    (rooms.iter())
        .filter(|r| r.node == at.node && r.file.room == n)
        .flat_map(|r| &r.file.part)
        .find(|p| p.key == part)
        .map(|p| p.at)
        .with_context(|| format!("{} has no part {}", at.node, room_part(n, part)))
}

/// Whether spot `a` is `b`'s, as closely as derive writes it.
pub(super) fn near(a: Point, b: Point) -> bool {
    (0..3).all(|i| (a.0[i] - b.0[i]).abs() < NEAR)
}

/// Each pinned part still starts at its pin's spot.
pub(super) fn check(rooms: &BTreeMap<(String, u32), (RoomFile, Spots)>) -> Result<()> {
    for ((node, _), (file, _)) in rooms {
        for p in pins(file) {
            let (Some(at), Some((far, _))) = (p.at, rooms.get(&(node.clone(), p.room))) else {
                continue;
            };
            let now = far.part.iter().find(|q| q.key == p.part).map(|q| q.at);
            let now_there = far.part.iter().find(|q| near(q.at, at));
            ensure!(
                now.is_some_and(|now| near(now, at)),
                "{}: {} pins part {} at {at}, but {node} part {} {} now: {}",
                p.origin,
                p.key,
                p.part,
                room_part(p.room, p.part),
                now.map_or("is gone".into(), |now| format!("starts at {now}")),
                match now_there {
                    Some(q) => format!(
                        "the part at its pin is {} now, so pin `{}`",
                        room_part(p.room, q.key),
                        q.key
                    ),
                    None => "no part starts at its pin now: pin the part it means anew".into(),
                }
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::load::tests::{PARTS, base, loaded, mine};

    /// [`PARTS`] with a third part, `c`, and the main part's check 2.
    fn three() -> String {
        format!(
            "{PARTS}\n[[part]]\nkey = \"c\"\nat = \"4,5,6\"\nwhy = \"fake alcove\"\n\
             [[check]]\nhash = 2\nneeds = \"always\"\nwhy = \"x\"\n"
        )
    }

    /// Your check 1 in part `part`, pinned at `at`.
    fn check_in(part: &str, at: Option<&str>) -> String {
        let at = at.map_or(String::new(), |a| format!("part-at = \"{a}\"\n"));
        format!(
            "room = 4\nname = \"Room04\"\n[[check]]\nhash = 1\npart = \"{part}\"\n{at}needs = \"bombs\"\n\
             why = \"fake web\"\nevidence = [\"fake-trace\"]\n"
        )
    }

    fn err(yours: &str) -> String {
        format!("{:#}", loaded(&[base(&three()), mine(yours)]).unwrap_err())
    }

    #[test]
    fn a_pin_at_its_parts_spot_loads() {
        let rooms = loaded(&[base(&three()), mine(&check_in("b", Some("1,2,3")))]).unwrap();
        assert_eq!(rooms[0].file.check[0].needs, "bombs");
    }

    #[test]
    fn a_pin_without_its_spot_is_refused() {
        let e = err(&check_in("b", None));
        assert!(e.contains("names part 4b without its spot"), "{e}");
    }

    /// A rederive swapped the letters: the pin's `b` starts at 4,5,6 now,
    /// and the part it meant is `c`.
    #[test]
    fn a_relettered_part_names_the_part_at_its_pin() {
        let e = err(&check_in("b", Some("4,5,6")));
        assert!(e.contains("part 4b starts at 1,2,3 now"), "{e}");
        assert!(e.contains("is 4c now, so pin `c`"), "{e}");
        let e = err(&check_in("b", Some("7,8,9")));
        assert!(e.contains("no part starts at its pin now"), "{e}");
        // A merge took the last letter: `d` is gone, its floor in `c`.
        let e = err(&check_in("d", Some("4,5,6")));
        assert!(
            e.contains("part 4d is gone now: the part at its pin is 4c"),
            "{e}"
        );
    }

    #[test]
    fn a_links_parts_are_pinned_at_both_ends() {
        let link = |from_at: &str| {
            format!(
                "room = 4\nname = \"Room04\"\n[[link]]\nfrom = \"b\"\n{from_at}to = 4\nneeds = \"bombs\"\n\
                 via = \"drop\"\nwhy = \"fake drop\"\nevidence = [\"fake-trace\"]\n"
            )
        };
        assert!(err(&link("")).contains("link from b to 4 by Drop names part 4b"));
        assert!(err(&link("from-at = \"4,5,6\"\n")).contains("so pin `c`"));
        loaded(&[base(&three()), mine(&link("from-at = \"1,2,3\"\n"))]).unwrap();
    }
}

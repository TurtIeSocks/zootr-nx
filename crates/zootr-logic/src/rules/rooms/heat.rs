//! Scorching rooms (GTG heat spec): a room the game's data heats drains
//! Link without the Goron Tunic, so every way in from another room asks
//! it. Derive marks the rooms (`hot = true`); links between a hot room's
//! own parts are covered by the way in.
//!
//! Where only some of a map asks it, its spots name those parts
//! (`hot-parts`). Link lands in one off a warp song, out of a dungeon or as
//! a seed's start, with no link to ask it on, so all he does from there
//! asks it instead. An exit's rule is in `links.toml`, and says it itself.

use std::collections::{BTreeMap, BTreeSet};

use oot_api::Ability;

use super::{Expr, Key, RoomFile, Spots, part_of};
use crate::rules::{ALWAYS, tricks};

/// What the heat asks: the Pro trick lifts it, and the word keeps its age.
pub const TUNIC: Ability = Ability::GoronTunic;

/// Whether `expr` names [`TUNIC`] anywhere, a place written with it or not:
/// a rule written with it keeps its own say.
fn names(expr: &Expr) -> bool {
    expr.words().any(|w| tricks::bare(w) == TUNIC.word())
}

/// `expr` and [`TUNIC`] both.
fn also_asks(expr: &mut Expr) {
    let tunic = Expr::Word(TUNIC.to_string());
    if let Expr::All(asked) = expr {
        asked.push(tunic);
    } else if matches!(expr, Expr::Word(w) if w == ALWAYS) {
        *expr = tunic;
    } else {
        *expr = Expr::All(vec![expr.clone(), tunic]);
    }
}

/// Each link into a hot room from another room, and all done from a hot
/// part, asks [`TUNIC`] on top of its own needs, once confirmed entries are
/// laid over the baseline. Its `needs` stays as its file has it: the editor
/// writes that text, and pairs a link with the one back by it.
pub(super) fn ask(rooms: &mut BTreeMap<(String, u32), (RoomFile, Spots)>) {
    let hot: BTreeSet<(String, u32)> = (rooms.iter())
        .filter(|(_, (file, _))| file.hot)
        .map(|(key, _)| key.clone())
        .collect();
    for ((node, n), (file, _)) in rooms.iter_mut() {
        let into = |to: u32| to != *n && hot.contains(&(node.clone(), to));
        for l in file
            .link
            .iter_mut()
            .filter(|l| !l.off && into(l.to) && !names(&l.expr))
        {
            also_asks(&mut l.expr);
        }
        let hot = file.hot_parts.clone();
        for (_, expr) in done_from(file).filter(|(part, e)| hot.contains(part) && !names(e)) {
            also_asks(expr);
        }
    }
}

/// Each rule of `file`'s with the part Link meets it from, but a link's
/// that is switched off.
fn done_from(file: &mut RoomFile) -> impl Iterator<Item = (Key, &mut Expr)> {
    let links = (file.link.iter_mut().filter(|l| !l.off)).map(|l| (l.from, &mut l.expr));
    links
        .chain((file.check.iter_mut()).map(|c| (part_of(c.part), &mut c.expr)))
        .chain((file.flag.iter_mut()).map(|f| (part_of(f.part), &mut f.expr)))
        .chain((file.bean.iter_mut()).map(|b| (part_of(b.part), &mut b.expr)))
        .chain((file.rupee.iter_mut()).map(|r| (part_of(r.part), &mut r.expr)))
        .chain((file.level.iter_mut()).map(|l| (part_of(l.part), &mut l.expr)))
}

#[cfg(test)]
mod tests {
    use super::super::load::tests::load;
    use super::super::tree::tests::split;
    use crate::known::map;
    use crate::rules::data::pairs;

    /// Made-up Deku Tree rooms, each `(number, derived, text)`: the hot
    /// rooms are pretend.
    fn tree(rooms: &[(u32, bool, &str)]) -> Vec<(String, String)> {
        let place = "name = \"Deku Tree\"\nderived = true\nrooms = \"deku-tree\"\n";
        let mut files = vec![("areas/deku-tree/place.toml".to_owned(), place.to_owned())];
        for &(n, derived, text) in rooms {
            files.extend(split(
                &format!("areas/deku-tree/room-{n:02}"),
                derived,
                text,
            ));
        }
        files
    }

    const COOL: &str = r#"
        room = 1
        name = "Fake Cool Hall"
        [[link]]
        to = 2
        needs = "always"
        via = "walk"
        why = "into the fake furnace"
        [[link]]
        to = 2
        needs = "hookshot or bow"
        via = "hookshot"
        why = "over the fake lava"
        [[link]]
        to = 3
        needs = "always"
        via = "walk"
        why = "into the other cool room"
    "#;

    const HOT: &str = r#"
        room = 2
        name = "Fake Furnace"
        hot = true
        [[part]]
        key = "b"
        at = "1,2,3"
        why = "fake ledge"
        [[link]]
        to = "b"
        needs = "hookshot"
        via = "hookshot"
        why = "up to the ledge, inside the heat"
        [[link]]
        to = 1
        needs = "always"
        via = "walk"
        why = "back out to the cool hall"
    "#;

    const HOT_AGAIN: &str = r#"
        room = 3
        name = "Fake Kiln"
        hot = true
        [[link]]
        to = 2
        needs = "goron-tunic or hover-boots"
        via = "walk"
        why = "a rule that names the tunic keeps its say"
        [[link]]
        to = 2
        needs = "goron-tunic:death-mountain-crater"
        via = "climb"
        why = "and so does one that names another place's"
    "#;

    #[test]
    fn a_way_into_a_hot_room_asks_the_goron_tunic() {
        needs_names!();
        let files = tree(&[(1, true, COOL), (2, true, HOT), (3, true, HOT_AGAIN)]);
        let (rooms, _) = load(&pairs(&files)).unwrap();
        let links = |room: u32| {
            &rooms
                .iter()
                .find(|r| r.file.room == room)
                .unwrap()
                .file
                .link
        };
        let needs =
            |room: u32| -> Vec<String> { links(room).iter().map(|l| l.expr.to_string()).collect() };
        // From the cool hall: into the furnace asks it, into the kiln
        // (hot too) as well; brackets keep an `or` whole.
        assert_eq!(
            needs(1),
            [
                "goron-tunic",
                "(hookshot or bow) and goron-tunic",
                "goron-tunic"
            ]
        );
        // Inside the furnace, to its own ledge: nothing. Out to the cool
        // hall: nothing.
        assert_eq!(needs(2), ["hookshot", "always"]);
        // Already naming the tunic: left alone, no second word.
        assert_eq!(
            needs(3),
            [
                "goron-tunic or hover-boots",
                "goron-tunic:death-mountain-crater"
            ]
        );
        // Each link's own text stays as its file has it: the editor writes
        // it, and pairs a link with the one back by it.
        let written: Vec<&str> = links(1).iter().map(|l| l.needs.as_str()).collect();
        assert_eq!(written, ["always", "hookshot or bow", "always"]);
    }

    /// Heat's rule doesn't open a link switched off.
    #[test]
    fn a_way_into_a_hot_room_switched_off_stays_off() {
        needs_names!();
        let off = COOL.replacen(
            "needs = \"always\"",
            "needs = \"always\"\n        off = true",
            1,
        );
        let files = tree(&[(1, true, &off), (2, true, HOT), (3, true, HOT_AGAIN)]);
        let (rooms, _) = load(&pairs(&files)).unwrap();
        let link = &rooms[0].file.link[0];
        assert!(link.off);
        assert_eq!(link.expr.to_string(), crate::rules::NEVER);
    }

    /// Where a map's room is hot in part, all Link does from that part asks
    /// the tunic, however he got there: its checks and its links out. The
    /// way in from a cool part doesn't, nor what the cool part holds.
    #[test]
    fn all_done_from_a_hot_part_asks_the_goron_tunic() {
        needs_names!();
        let parts = r#"
            room = 1
            [[part]]
            key = "b"
            at = "1,2,3"
            why = "fake lava shore"
            [[link]]
            to = "b"
            needs = "hookshot"
            via = "hookshot"
            why = "over to the shore"
            [[link]]
            from = "b"
            to = "a"
            needs = "hookshot or bow"
            via = "hookshot"
            why = "back over"
            [[link]]
            from = "b"
            to = "a"
            needs = "always"
            via = "drop"
            why = "off the shore"
            [[check]]
            hash = 1
            needs = "bombs"
            why = "in the cool part"
            [[check]]
            hash = 2
            part = "b"
            needs = "bombs"
            why = "on the shore"
        "#;
        let marked = |key: &str| {
            let files = tree(&[
                (1, true, parts),
                (1, false, &format!("hot-parts = [{key:?}]\n")),
            ]);
            load(&pairs(&files))
        };
        let (rooms, _) = marked("b").unwrap();
        let file = &rooms[0].file;
        let links: Vec<String> = file.link.iter().map(|l| l.expr.to_string()).collect();
        assert_eq!(
            links,
            [
                "hookshot",
                "(hookshot or bow) and goron-tunic",
                "goron-tunic"
            ]
        );
        let checks: Vec<String> = file.check.iter().map(|c| c.expr.to_string()).collect();
        assert_eq!(checks, ["bombs", "bombs and goron-tunic"]);
        let err = format!("{:#}", marked("d").unwrap_err());
        assert!(err.contains("part d"), "{err}");
    }

    /// Derive marks a hot room from the data, and the top of your spots
    /// overrides it (logic layout spec).
    #[test]
    fn your_spots_heat_or_cool_a_room() {
        needs_names!();
        let hot = "hot = true\n";
        let files = tree(&[(1, true, COOL), (1, false, hot), (2, true, HOT)]);
        let (rooms, _) = load(&pairs(&files)).unwrap();
        assert!(rooms.iter().all(|r| r.file.hot), "{rooms:?}");
        let cool = "hot = false\n";
        let files = tree(&[(1, true, COOL), (2, true, HOT), (2, false, cool)]);
        let (rooms, _) = load(&pairs(&files)).unwrap();
        assert!(rooms.iter().all(|r| !r.file.hot), "{rooms:?}");
    }

    /// Only some of the Fire Temple's rooms are hot: the way from the
    /// entrance into the lava room asks the tunic, the way back doesn't.
    #[test]
    fn the_fire_temples_entrance_is_cool_and_its_lava_room_hot() {
        needs_names!();
        let book = crate::rules::Book::built_in().unwrap();
        let temple = map::FIRE_TEMPLE.get();
        let room = |n: u32| {
            let r = book
                .rooms
                .iter()
                .find(|r| r.node == temple && r.file.room == n);
            &r.unwrap().file
        };
        assert!(!room(0).hot && room(1).hot);
        let into = |from: u32, to: u32| -> Vec<bool> {
            let links = room(from).link.iter().filter(|l| l.to == to);
            links.map(|l| super::names(&l.expr)).collect()
        };
        assert!(!into(0, 1).is_empty() && into(0, 1).iter().all(|&t| t));
        assert!(!into(1, 0).is_empty() && into(1, 0).iter().all(|&t| !t));
    }
}

//! Scorching rooms (GTG heat spec): a room the game's data heats drains
//! Link without the Goron Tunic, so every way in from another room asks
//! it. Derive marks the rooms (`hot = true`); links between a hot room's
//! own parts are covered by the way in.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use oot_api::Ability;

use super::{Expr, RoomFile, Spots, rule};

/// What the heat asks: the Pro trick lifts it, and the word keeps its age.
pub const TUNIC: Ability = Ability::GoronTunic;

/// Whether `expr` names [`TUNIC`] anywhere: a rule written with it keeps
/// its own say.
fn names(expr: &Expr) -> bool {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().any(names),
        Expr::Word(w) => w == TUNIC.word(),
    }
}

/// Each link into a hot room from another room asks [`TUNIC`] on top of
/// its own needs, once confirmed entries are laid over the baseline. Its
/// `needs` stays as its file has it: the editor writes that text, and pairs
/// a link with the one back by it.
pub(super) fn ask(rooms: &mut BTreeMap<(String, u32), (RoomFile, Spots)>) -> Result<()> {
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
            let asked = match &l.expr {
                _ if l.needs == crate::rules::ALWAYS => TUNIC.to_string(),
                Expr::Any(_) => format!("({}) and {TUNIC}", l.needs),
                _ => format!("{} and {TUNIC}", l.needs),
            };
            l.expr = rule(&asked).with_context(|| format!("{node} room {n}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::load;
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
        assert_eq!(needs(3), ["goron-tunic or hover-boots"]);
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
        let book = crate::rules::Book::load().unwrap();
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

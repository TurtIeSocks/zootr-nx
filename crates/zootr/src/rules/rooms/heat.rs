//! Scorching rooms (GTG heat spec): a room the game's data heats drains
//! Link without the Goron Tunic, so every way in from another room asks
//! it. Derive marks the rooms (`hot = true`); links between a hot room's
//! own parts are covered by the way in.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};

use super::{Expr, RoomFile, Spots, rule};

/// The ability word for the heat: the Pro trick lifts it, and the word
/// keeps its age.
pub const TUNIC: &str = "goron-tunic";

/// Whether `expr` names [`TUNIC`] anywhere: a rule written with it keeps
/// its own say.
fn names(expr: &Expr) -> bool {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().any(names),
        Expr::Word(w) => w == TUNIC,
    }
}

/// Each link into a hot room from another room asks [`TUNIC`] on top of
/// its own needs, once confirmed entries are laid over the baseline.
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
            .filter(|l| into(l.to) && !names(&l.expr))
        {
            l.needs = match &l.expr {
                _ if l.needs == crate::derive::ALWAYS => TUNIC.into(),
                Expr::Any(_) => format!("({}) and {TUNIC}", l.needs),
                _ => format!("{} and {TUNIC}", l.needs),
            };
            l.expr = rule(&l.needs).with_context(|| format!("{node} room {n}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{folder, load};
    use crate::known::map;

    /// A Deku Tree room file, made up: the hot rooms are pretend.
    fn at(room: u32) -> String {
        format!(
            "baseline/{}/room-{room:02}.toml",
            folder(map::INSIDE_THE_DEKU_TREE.get())
        )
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
        let files = [(at(1), COOL), (at(2), HOT), (at(3), HOT_AGAIN)];
        let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
        let rooms = load(&files).unwrap();
        let needs = |room: u32| -> Vec<&str> {
            let r = rooms.iter().find(|r| r.file.room == room).unwrap();
            r.file.link.iter().map(|l| l.needs.as_str()).collect()
        };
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
    }

    /// Derive marks a hot room from the data: a confirmed file doesn't.
    #[test]
    fn a_confirmed_file_cant_heat_a_room() {
        needs_names!();
        let (base, confirmed) = (at(1), at(1).replacen("baseline", "confirmed", 1));
        let hot = "room = 1\nname = \"Fake Cool Hall\"\nhot = true\n";
        let err = load(&[(&base, COOL), (&confirmed, hot)]).unwrap_err();
        assert!(format!("{err:#}").contains("hot"), "{err:#}");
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

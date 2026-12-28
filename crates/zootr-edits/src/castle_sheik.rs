//! A Sheik in the entrance hall of Ganon's Castle who says where the Light
//! Arrows are. The game's own Sheik stands in the Temple of Time with a talk
//! event whose lines have no text, so ours says two of our own: the hint, and
//! what's left to do once Link has the arrows.

use anyhow::{Context, Result};
use ounce_formats::{Byml, Flowchart, Link};

use crate::check_point;
use crate::checks::{actor_list, placement, triple};
use crate::flows::{self, Model, Rewrites, string};
use crate::gamedata::got_flag;
use crate::known::{ActorName, EntryName, actor, entry, field, hash, item, map, ours};
use crate::placed::is_static;
use crate::settings::NewGame;
use crate::statues::{self, Person};
use crate::text::{Copies, CopyLine, Says};
use crate::world::node_of;

/// The line until Link has the arrows, which the hint takes over, in
/// [`check_point::FILE`].
pub const HINT: &str = "Rando_CastleSheik";
/// The line once he has them.
const HAS: &str = "Rando_CastleSheikHasArrows";

const SHEIK: &ActorName = actor::NPC_HYLIA_SHEIK_ADULT;
const TALK: (&ActorName, &EntryName) = (actor::NPC_EVENT_STARTER, entry::EVENT_TALK);

/// Beside the way in, turned to Link as he comes through the door.
const AT: [f32; 3] = [3.5, 110.25, 78.0];
const TURN: [f32; 3] = [0.0, -0.28, 0.0];

/// Sheik turns to Link, says the line for what he has and is done.
pub fn ask(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(SHEIK.flow(), tell)
}

fn tell(f: &mut Flowchart) -> Result<()> {
    let greets = f.start(entry::TALK)?;
    let says = Model::first(f, TALK)?;
    let mut line = |label: &str| {
        let id = string(&format!("EventFlowMsg/{}:{label}", check_point::FILE));
        says.push(f, [(field::MESSAGE_ID, id)], None)
    };
    let (hint, has) = (line(HINT)?, line(HAS)?);
    let asks = flows::ask_bool(f, &got_flag(item::ARROW_LIGHT), has, hint)?;
    f.link(Link::Next(greets), Some(asks))
}

/// Both lines, the first for the hint to take over.
pub fn captions() -> Copies<'static> {
    let line = |(label, says): (&str, &str)| CopyLine {
        label: label.into(),
        sources: vec![check_point::SOURCE.to_string()],
        says: Says::Text(says.into()),
    };
    let lines = [
        (HINT, "Only the Light Arrows can stop Ganondorf."),
        (HAS, "You carry the Light Arrows.\nGanondorf waits above."),
    ];
    Copies {
        file: "EventFlowMsg/RestrictedDoor",
        new: lines.map(line).into(),
    }
}

/// Sheik, for the statue to stand in while `new_game` holds the soul back.
pub fn person(new_game: &NewGame) -> Option<Person> {
    let who = (SHEIK, ours::name::SOUL_SHEIK);
    statues::placed(new_game, hash(HINT), who, (AT, TURN))
}

/// Stands Sheik in Banc `root`, at `rel`, where that's the castle's. Says
/// whether it was.
pub fn place(rel: &str, root: &mut Byml) -> Result<bool> {
    if !is_static(rel) || node_of(rel).0 != map::INSIDE_GANON_CASTLE.get() {
        return Ok(false);
    }
    let sheik = placement(SHEIK.get(), hash(HINT), triple(AT), triple(TURN), vec![]);
    actor_list(root)?.context("no actors")?.push(sheik);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::area;
    use crate::placed::static_file;
    use crate::settings::{Setting, Words};

    /// The talk says our two lines and no other, by the arrows' flag.
    #[test]
    fn sheik_says_the_line_for_what_link_has() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        ask(&mut rewrites).unwrap();
        let f = rewrites.flow(SHEIK.flow().get()).unwrap();
        let reached = flows::reachable(&f, entry::TALK).unwrap();
        let said = |label: &str| flows::talking(&f, |id| id.ends_with(&format!(":{label}")));
        let (hint, has) = (said(HINT), said(HAS));
        let mut talks = flows::talking(&f, |_| true);
        talks.retain(|e| reached.contains(e));
        assert_eq!(talks, [&hint[..], &has[..]].concat());
        let links = |to: u16, case: usize| {
            let from = f.links_to(to);
            let [Link::Branch(ask, i)] = from[..] else {
                panic!("{from:?}")
            };
            assert_eq!(i, case);
            ask
        };
        assert_eq!(links(has[0], 0), links(hint[0], 1));
    }

    /// Sheik stands in the castle alone. With the soul shuffled, a statue
    /// stands there until it's found.
    #[test]
    fn a_statue_waits_for_the_soul() {
        let Some(romfs) = dev_dump() else { return };
        let rel = static_file(area::INSIDE_GANON_CASTLE, map::INSIDE_GANON_CASTLE);
        let castle = ounce_formats::BymlDoc::parse(&romfs.read(&rel).unwrap()).unwrap();
        let count = |on: &[Setting]| {
            let mut root = castle.root.clone();
            let before = actor_list(&mut root).unwrap().unwrap().len();
            assert!(place(&rel, &mut root).unwrap());
            let game = NewGame {
                on: Words::of(on.iter().copied()),
                ..NewGame::default()
            };
            let people: Vec<Person> = person(&game).into_iter().collect();
            let gated = statues::place(&mut root, &people).unwrap();
            assert_eq!(gated, !people.is_empty());
            actor_list(&mut root).unwrap().unwrap().len() - before
        };
        assert_eq!(count(&[]), 1);
        assert_eq!(count(&[Setting::NpcSoulsStory]), 2);
        let mut elsewhere = castle.root.clone();
        assert!(!place("Banc/FakeHill/FakeHill_Static.byml", &mut elsewhere).unwrap());
    }
}

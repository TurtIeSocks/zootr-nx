//! A Sheik in the entrance hall of Ganon's Castle who says where the Light
//! Arrows are, and what's left to do once Link has them. The game's own Sheik
//! stands in the Temple of Time and shares the talk event, so the talk asks
//! which of the two it is, and the Temple's stays the game's.

use anyhow::{Context, Result};
use ounce_formats::{Byml, Flowchart, Link};

use crate::check_point;
use crate::checks::{actor_list, placement, triple};
use crate::flows::{self, Model, Rewrites, string};
use crate::gamedata::got_flag;
use crate::known::{ActorName, EntryName, FlowName, actor, entry, field, hash, item, map, ours};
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
/// The flow his lines are said in.
pub const FLOW: &FlowName = SHEIK.flow();
const TALK: (&ActorName, &EntryName) = (actor::NPC_EVENT_STARTER, entry::EVENT_TALK);
/// Asks whether the map Link is in has an actor.
const EXISTS: (&ActorName, &EntryName) = (actor::GAME_SYSTEM_ACTOR, entry::EVENT_QUERY_EXIST_ACTOR);
/// A flow that asks it, to copy the question from.
const ASKS: &ActorName = actor::NPC_HYLIA_DAMPE_001;
/// The Temple's Sheik stands beside it, and the castle has none.
const PEDESTAL: &ActorName = actor::OBJ_TIME_TEMPLE_MASTER_SWORD_A_01;

/// Beside the way in, turned to Link as he comes through the door.
pub const AT: [f32; 3] = [3.5, 110.25, 78.0];
const TURN: [f32; 3] = [0.0, -0.28, 0.0];

/// Sheik turns to Link. The castle's says the line for what he has and is
/// done, and the Temple's goes on as before.
pub fn ask(rewrites: &mut Rewrites) -> Result<()> {
    let exists = Model::first(&rewrites.flow(ASKS.flow().get())?, EXISTS)?;
    rewrites.edit(FLOW, |f| tell(f, &exists))
}

fn tell(f: &mut Flowchart, exists: &Model) -> Result<()> {
    let greets = f.start(entry::TALK)?;
    let temple = f.next(greets).context("Sheik only greets")?;
    let says = Model::first(f, TALK)?;
    let mut line = |label: &str| {
        let id = string(&format!("EventFlowMsg/{}:{label}", check_point::FILE));
        says.push(f, [(field::MESSAGE_ID, id)], None)
    };
    let (hint, has) = (line(HINT)?, line(HAS)?);
    let castle = flows::ask_bool(f, &got_flag(item::ARROW_LIGHT), has, hint)?;
    let pedestal = [(field::ACTOR_NAME, string(PEDESTAL.get()))];
    let asks = exists.ask(f, pedestal, temple, castle)?;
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
    use crate::checks::{GYAML, actors, load_banc, str_field};
    use crate::game::dev_dump;
    use crate::known::area;
    use crate::placed::static_file;
    use crate::settings::{Setting, Words};

    /// Where there's no pedestal the talk says our two lines and no other, by
    /// the arrows' flag.
    #[test]
    fn the_castles_sheik_says_the_line_for_what_link_has() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        ask(&mut rewrites).unwrap();
        let f = rewrites.flow(SHEIK.flow().get()).unwrap();
        let said = |label: &str| flows::talking(&f, |id| id.ends_with(&format!(":{label}")));
        let castle = f.case(asked(&f), 1).unwrap();
        assert_eq!(f.case(castle, 0).unwrap(), said(HAS)[0]);
        assert_eq!(f.case(castle, 1).unwrap(), said(HINT)[0]);
        for line in [HAS, HINT] {
            assert_eq!(f.next(said(line)[0]), None);
        }
    }

    /// Beside the pedestal the talk goes on just as the game's does.
    #[test]
    fn the_temples_sheik_keeps_the_games_talk() {
        let Some(romfs) = dev_dump() else { return };
        let vanilla = flows::timeline(&romfs, SHEIK.flow().get()).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        ask(&mut rewrites).unwrap();
        let f = rewrites.flow(SHEIK.flow().get()).unwrap();
        let greets = vanilla.start(entry::TALK).unwrap();
        assert_eq!(f.start(entry::TALK).unwrap(), greets);
        assert_eq!(f.case(asked(&f), 0).ok(), vanilla.next(greets));
        for (e, was) in vanilla.events.iter().enumerate() {
            if e != greets as usize {
                assert_eq!(format!("{:?}", f.events[e]), format!("{was:?}"));
            }
        }
    }

    /// The pedestal tells the two apart: it's in the game's own Sheik's map,
    /// and not in the castle.
    #[test]
    fn only_the_temple_has_the_pedestal() {
        let Some(romfs) = dev_dump() else { return };
        let has = |area, map, who: &ActorName| {
            let doc = load_banc(&romfs, &static_file(area, map)).unwrap();
            let placed = actors(&doc.root).unwrap();
            (placed.iter()).any(|a| str_field(a, GYAML) == Some(who.get()))
        };
        let temple = (area::MARKET, map::MARKET_ADULT);
        assert!(has(temple.0, temple.1, SHEIK));
        assert!(has(temple.0, temple.1, PEDESTAL));
        let castle = (area::INSIDE_GANON_CASTLE, map::INSIDE_GANON_CASTLE);
        assert!(!has(castle.0, castle.1, PEDESTAL));
    }

    /// The question the talk of `f` asks once Sheik has greeted Link.
    fn asked(f: &Flowchart) -> u16 {
        let at = f.next(f.start(entry::TALK).unwrap()).unwrap();
        assert_eq!(flows::running(f, EXISTS), [at]);
        at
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

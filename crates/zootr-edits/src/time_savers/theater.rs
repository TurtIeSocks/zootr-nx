//! Fast Deku Theater. Link on the stage in a mask starts the stage's event,
//! which rates him and plays the rating's scene. Only then does the elder
//! rise, and a talk with him gives the first two masks' prizes. The event
//! now runs the elder's prize flow in the scene's place for those two
//! ratings, and that flow goes straight to the prize.

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart, Params};

use crate::flows::{self, GAME_DATA, IN_POUCH, IS_BOOL, Model, Rewrites};
use crate::grant;
use crate::known::{
    ActorName, EntryName, FlagName, FlowName, ItemName, actor, entry, field, flag, flow, scene,
};
use crate::rsdb::Events;

/// The stage's event, and its flow of the same name.
const STAGE: &FlowName = flow::LOST_WOOD_SCRUB_FOREST_STAGE_SURFACE_FAIR;
/// The rating's scene.
const SCENE: &FlowName = scene::LOST_WOOD_0030;
const ENTRY: &EntryName = entry::ENTRY_POINT0;
const RATED: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_QUERY_GAME_DATA_INT_BRANCH,
);

/// A mask with a prize.
struct Mask {
    /// The stage's rating of its first show.
    rating: u32,
    /// The elder's flow that gives its prize, and its event.
    prize: &'static FlowName,
    /// Set once it's given.
    given: &'static FlagName,
}

const MASKS: [Mask; 2] = [
    Mask {
        rating: 6,
        prize: flow::LOST_WOOD_SCRUB_FOREST_STAGE_ELDER_SKULL_MASK_FIRST,
        given: flag::LOST_WOOD_SCRUB_FOREST_STAGE_SKULL_MASK_EVENT_LAUNCHED,
    },
    Mask {
        rating: 7,
        prize: flow::LOST_WOOD_SCRUB_FOREST_STAGE_ELDER_TRUE_MASK_FIRST,
        given: flag::LOST_WOOD_SCRUB_FOREST_STAGE_TRUE_MASK_EVENT_LAUNCHED,
    },
];

pub(super) fn flow(rewrites: &mut Rewrites) -> Result<()> {
    let scene = rewrites.flow(SCENE)?;
    rewrites.edit(STAGE, |f| at_once(f, &scene))?;
    MASKS
        .iter()
        .try_for_each(|m| rewrites.edit(m.prize, straight))
}

/// Ask for the rating before `scene` plays, as the scene itself does, and
/// run a mask's prize flow in its place until the prize is given.
fn at_once(f: &mut Flowchart, scene: &Flowchart) -> Result<()> {
    let plays = f.matching(
        |e| matches!(e, EventKind::SubFlow { flowchart, .. } if flowchart == SCENE.get()),
    );
    let play = flows::one(f, plays, "calls to the rating's scene")?;
    let before = f.links_to(play);
    let given = Model::first(scene, IS_BOOL)?;
    let mut cases = Vec::new();
    for mask in &MASKS {
        let prize = f.push(EventKind::SubFlow {
            next: None,
            params: Params::new(),
            flowchart: mask.prize.to_string(),
            entry_point: ENTRY.to_string(),
        });
        let sets = [(GAME_DATA, flows::string(mask.given))];
        cases.push((mask.rating, given.ask(f, sets, play, prize)?));
    }
    // The other ratings, all below the masks'.
    cases.splice(0..0, (1..MASKS[0].rating).map(|rating| (rating, play)));
    let rated = Model::first(scene, RATED)?;
    let (actor, query) = f.query(&rated.actor, rated.name);
    let ask = f.push(EventKind::Switch {
        actor,
        query,
        params: rated.params,
        cases,
    });
    f.link_all(before, Some(ask))
}

/// Start at the question which bag Link holds, past the crowd and the talk.
fn straight(f: &mut Flowchart) -> Result<()> {
    let bag = flows::only(f, IN_POUCH)?;
    f.set_start(ENTRY, Some(bag))
}

/// Have the prize flows give by the get that needs no giver, since the elder
/// is still underground. A gift's id is built from the call the game gives
/// it with, so this waits until the gifts are dealt.
pub(super) fn quiet(rewrites: &mut Rewrites) -> Result<()> {
    let held = grant::held(rewrites.romfs())?;
    MASKS
        .iter()
        .try_for_each(|m| rewrites.edit(m.prize, |f| giverless(f, &held)))
}

fn giverless(f: &mut Flowchart, held: &EventKind) -> Result<()> {
    for event in &mut f.events {
        let EventKind::SubFlow {
            next,
            params,
            entry_point,
            ..
        } = &event.kind
        else {
            continue;
        };
        if entry_point != entry::GET_IN_EVENT_NOT_TURN.get() {
            continue;
        }
        if let Some(item) = flows::param(params, field::ACTOR_NAME) {
            event.kind = grant::holding(held, &ItemName::of(item), *next)?;
        }
    }
    Ok(())
}

/// The stage's event runs the prize flows now, so it binds them and all
/// they call.
pub(super) fn bind(events: &mut Events) -> Result<()> {
    for mask in &MASKS {
        let mut flows = events.sub_flows(mask.prize)?;
        flows.push(mask.prize.to_string());
        events.bind(STAGE, &flows)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{dealt, fake, on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::settings::Setting;

    /// The flows outside it `flow` calls, in order, on `rating` with the
    /// Bools `set`.
    fn calls(flow: &Flowchart, rating: i32, set: &[&FlagName]) -> Vec<String> {
        let mut walk = Walk::new(flow);
        let name = flag::SCRUB_FOREST_STAGE_MANAGER_SELECT_EVENT_TYPE_REGISTRATION;
        walk.ints.insert(name.get().into(), rating);
        walk.bools.extend(set.iter().map(|f| f.get().to_owned()));
        walk.run(ENTRY);
        (walk.ran.iter())
            .filter_map(|&e| match &flow.events[e as usize].kind {
                EventKind::SubFlow { flowchart, .. } => Some(flowchart.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_masks_first_show_runs_its_prize_and_any_other_the_scene() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flow = written(&romfs, &on(&[Setting::FastTheater]), STAGE);
        for rating in 1..6 {
            assert_eq!(calls(&flow, rating, &[]), [SCENE.get()], "{rating}");
        }
        let [skull, truth] = &MASKS;
        for (mask, other) in [(skull, truth), (truth, skull)] {
            let rating = mask.rating as i32;
            assert_eq!(calls(&flow, rating, &[other.given]), [mask.prize.get()]);
            assert_eq!(calls(&flow, rating, &[mask.given]), [SCENE.get()]);
        }
    }

    #[test]
    fn each_prize_comes_with_no_talk_and_no_giver() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = on(&[Setting::FastTheater]);
        for (mask, giver) in MASKS
            .iter()
            .zip(["Deku Theater: Skull Mask", "Deku Theater: Mask of Truth"])
        {
            let flow = dealt(&romfs, &game, giver);
            let mut walk = Walk::new(&flow);
            walk.run(ENTRY);
            assert!(walk.bools.contains(mask.given.get()), "{giver}");
            let [get] = walk.given(&fake())[..] else {
                panic!("{giver} isn't given once");
            };
            let EventKind::SubFlow { entry_point, .. } = &flow.events[get as usize].kind else {
                unreachable!("a get is a call");
            };
            assert_eq!(entry_point, entry::GET_IN_EVENT_NOT_TURN_NOT_NPC.get());
            assert_eq!(walk.ran.len(), 2, "{giver} does more than give and mark");
        }
    }

    #[test]
    fn the_stages_event_binds_every_flow_a_prize_runs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut events = Events::load(&romfs).unwrap();
        bind(&mut events).unwrap();
        let bound = events.sub_flows(STAGE).unwrap();
        let mut want = grant::held_binds(&romfs).unwrap();
        want.push(SCENE.to_string());
        want.extend(MASKS.iter().map(|m| m.prize.to_string()));
        for flow in want {
            assert!(bound.contains(&flow), "{flow} isn't bound");
        }
    }
}

//! Saria's farewell on the bridge plays two scenes. The second gives her
//! gift, and `held_up.rs` has it show the dealt item. The first is a
//! timeline: she holds the gift out and Link takes it, for most of a minute
//! and a half. That has to show the dealt item too.
//!
//! A timeline can't ask what Link owns. An item given by level gets a copy of
//! it per level, each an event of its own, and the flow that starts the
//! farewell picks one. The game finds an event's soundtrack by the event's
//! name, so each copy is a sound user too, playing the scene's own.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{rename_timeline_actor, xlink};
use ounce_romfs::ModBuilder;

use super::later::scene_marks;
use super::{first_of, item_at, levels};
use crate::banks;
use crate::checks::Dropped;
use crate::copies::chest_drop;
use crate::events::Flows;
use crate::flags::played_flag;
use crate::flows::{self, Rewrites, params_mut, set_true_after, string};
use crate::known::{ActorName, BANKS, FlowName, ItemName, SOUNDS, actor, field, flow, scene};
use crate::progressive::Lines;
use crate::rsdb::Events;

/// The scene that gives the gift.
pub(super) const GIVES: &FlowName = scene::KOKIRI_0155;
/// The timeline before it, and the actor it shows the gift by. The ocarina in
/// Saria's hand is another: hers.
const SCENE: &FlowName = scene::KOKIRI_0150;
const GIFT: &ActorName = actor::DEMO_ITEM_OCARINA_FAIRY;
/// The event that plays both, and the flow it runs.
const PLAYS: &FlowName = flow::KOKIRI_FOREST_ARRIVE_LOST_WOOD;
const CALLER: &FlowName = flow::GOTO_HYRULE_CASTLE;

/// The event, and its timeline, showing `step` where the check holds `item`:
/// the game's own for `item` itself.
fn event(item: &ItemName, step: &ItemName) -> String {
    match step == item {
        true => SCENE.to_string(),
        false => format!("{SCENE}_Zootr_{step}"),
    }
}

/// Have the farewell's flow play the timeline showing the level of `item`
/// Link is about to get.
pub(super) fn by_level(
    flows: &Flows,
    rewrites: &mut Rewrites,
    item: &ItemName,
    lines: Lines,
) -> Result<()> {
    let asks = levels::model(flows)?;
    rewrites.edit(CALLER, |flow| {
        for at in scene_marks(flow, SCENE).0 {
            // A copy sets its own name's played flag, and the forest reads
            // the scene's.
            set_true_after(flow, at, &played_flag(SCENE))?;
            levels::by_level_with(flow, &asks, item, at, lines, |flow, at, step| {
                let params = params_mut(&mut flow.events[at as usize].kind);
                flows::set(params, field::EVENT_NAME, string(&event(item, step)))
            })?;
        }
        Ok(())
    })
}

/// Write the timeline showing what the check holds, and one for each other
/// level it gives, with its event in `events`.
pub fn write(
    builder: &mut ModBuilder,
    events: &mut Events,
    drops: &HashMap<u64, Dropped>,
    lines: Lines,
) -> Result<()> {
    let gift = first_of(GIVES).unwrap();
    let item = item_at(drops, gift.hash(), gift.item);
    let leveled = levels::needs(gift, item, lines);
    if item == gift.item && !leveled {
        return Ok(());
    }
    let own = flows::rel(SCENE);
    let game = builder.romfs().read(&own)?;
    let shows = |step: &ItemName| -> Result<Vec<u8>> {
        let mut data = game.clone();
        rename_timeline_actor(&mut data, GIFT, &chest_drop(step))?;
        Ok(data)
    };
    for step in levels::steps(item, lines).filter(|&s| leveled && s != item) {
        let name = event(item, step);
        builder.add(&flows::rel(&name), &shows(step)?, &own)?;
        let [from, to] = [SCENE.get(), &name].map(sound_user);
        let sounds = xlink::copy_user(&builder.read(SOUNDS)?, &from, &to)?;
        builder.write(SOUNDS, &sounds)?;
        let banks = banks::copy(&builder.read(BANKS)?, &from, &to)?;
        builder.write(BANKS, &banks)?;
        events.copy_timeline(&name, SCENE, PLAYS)?;
    }
    builder.write(&own, &shows(item)?)
}

/// The sound user of event `name`.
fn sound_user(name: &str) -> String {
    format!("Event_{name}")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ounce_formats::{BymlDoc, EventKind, timeline_actors};
    use ounce_romfs::Romfs;

    use super::*;
    use crate::flows::{ACTOR, param};
    use crate::gifts::Rules;
    use crate::gifts::tests::given_all;
    use crate::known::item;

    fn dealt(item: &ItemName) -> HashMap<u64, Dropped> {
        HashMap::from([(first_of(GIVES).unwrap().hash(), Dropped::from(item))])
    }

    /// The actors of `event`'s timeline, as `builder` has it.
    fn actors(builder: &ModBuilder, event: &str) -> Vec<String> {
        timeline_actors(&builder.read(&flows::rel(event)).unwrap()).unwrap()
    }

    /// The game's own timeline's actors, with `item` as the gift.
    fn showing(romfs: &Romfs, item: &ItemName) -> Vec<String> {
        let own = timeline_actors(&romfs.read(&flows::rel(SCENE)).unwrap()).unwrap();
        assert!(own.iter().any(|a| a == GIFT.get()));
        (own.into_iter())
            .map(|a| match a == GIFT.get() {
                true => chest_drop(item).to_string(),
                false => a,
            })
            .collect()
    }

    /// Each call of a sound user, and where what it plays is.
    fn heard<'a>(sounds: &'a [u8], user: &str) -> Vec<(&'a str, u32)> {
        let names = xlink::call_names(sounds, user).unwrap();
        let calls = xlink::calls(sounds, user).unwrap();
        (names.into_iter())
            .zip(calls.iter().map(|call| call.param))
            .collect()
    }

    #[test]
    fn the_farewell_shows_what_its_check_holds() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-farewell");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut events = Events::load(&romfs).unwrap();
        let mut write = |item, lines| write(&mut builder, &mut events, &dealt(item), lines);
        write(item::MEDAL_FOREST, Lines::default()).unwrap();
        assert_eq!(builder.written(), [flows::rel(SCENE)]);
        // Saria's own ocarina stays hers.
        assert_eq!(actors(&builder, SCENE), showing(&romfs, item::MEDAL_FOREST));
    }

    #[test]
    fn a_level_has_a_farewell_of_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-farewell-levels");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut events = Events::load(&romfs).unwrap();
        let lines = Lines::climbing();
        let drops = dealt(item::HOOKSHOT);
        write(&mut builder, &mut events, &drops, lines).unwrap();
        let on = Default::default();
        let rewrites = given_all(Rewrites::new(&romfs), &drops, lines, Rules::usual(&on));
        let flow = rewrites.flow(CALLER).unwrap();
        let (was, sounds) = (romfs.read(SOUNDS).unwrap(), builder.read(SOUNDS).unwrap());
        let loaded = BymlDoc::parse(&builder.read(BANKS).unwrap()).unwrap();
        // Everyone else plays what they did.
        for user in banks::rows(&loaded).unwrap().keys() {
            if xlink::call_names(&was, user).is_ok() {
                assert_eq!(heard(&sounds, user), heard(&was, user), "{user}");
            }
        }

        for (owned, gets) in [(false, item::HOOKSHOT), (true, item::LONGSHOT)] {
            let name = event(item::HOOKSHOT, gets);
            assert_eq!(actors(&builder, &name), showing(&romfs, gets));
            let (user, scenes) = (sound_user(&name), sound_user(SCENE));
            assert_eq!(heard(&sounds, &user), heard(&was, &scenes));
            let rows = banks::rows(&loaded).unwrap();
            assert_eq!(rows[&*user], rows[&*scenes]);
            crate::rsdb::row(&events.setting, &name).unwrap();
            crate::rsdb::row(&events.analyzed, &name).unwrap();

            // What the farewell plays a Link who owns the Hookshot or not.
            let mut stack: Vec<u16> = flow.entry(PLAYS).unwrap().main.into_iter().collect();
            let mut been = BTreeSet::new();
            let mut played = BTreeSet::new();
            while let Some(at) = stack.pop() {
                if !been.insert(at) {
                    continue;
                }
                let kind = &flow.events[at as usize].kind;
                match kind {
                    EventKind::Switch { params, .. } if param(params, ACTOR).is_some() => {
                        let has = owned && param(params, ACTOR) == Some(item::HOOKSHOT.get());
                        stack.extend(kind.case(if has { EventKind::YES } else { EventKind::NO }));
                        continue;
                    }
                    EventKind::Action { params, .. } => {
                        let event = param(params, field::EVENT_NAME);
                        played.extend(event.filter(|e| e.starts_with(SCENE.get())));
                    }
                    _ => {}
                }
                stack.extend(kind.after());
            }
            assert_eq!(played, BTreeSet::from([name.as_str()]));
        }
        // The forest reads the scene's own flag, which a copy doesn't set.
        let (plays, sets) = scene_marks(&flow, SCENE);
        assert_eq!((plays.len(), sets.len()), (1, 1));
    }
}

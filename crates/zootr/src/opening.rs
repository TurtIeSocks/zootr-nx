//! The opening's writes: what a new game starts with, the quest steps it
//! moves on, and any value it sets, each run just before the opening's
//! autosave.

use anyhow::{Context, Result, bail};
use ounce_formats::{Actor, EventKind, Flowchart, Params, Value};
use ounce_romfs::Romfs;

use crate::events::Flows;
use crate::flows::{self, GRANT, Model, Rewrites, only};
use crate::gamedata::GameData;
use crate::grant::{self as inline, grant_event, granting};
use crate::items;
use crate::known::{Name, actor, field, flag, flow};
use crate::starting::Grant;
use crate::steps::{self, quiet_end, rewinds, saved};

pub(crate) const OPENING: &Name = flow::OPENING_EVENT;

pub(crate) const AUTOSAVE: (&Name, &Name) = (
    field::GAME_SYSTEM_ACTOR,
    flow::EVENT_TRIGGER_REQUEST_AUTO_SAVE,
);

/// The swap's trade of each age's weapon and shield.
pub(crate) const GEAR: &Name = flow::REPLACE_EQUIPMENT_FOR_ERA_CHANGE;

/// `flow`'s first `action` whose `key` reads `value`, as a copy.
pub(crate) fn event<'a>(
    flow: &'a Flowchart,
    action: &Name,
    (key, value): (&Name, &str),
) -> Result<(&'a Actor, &'a str, Params)> {
    flow.events
        .iter()
        .find_map(|e| {
            let EventKind::Action {
                actor,
                action: a,
                params,
                ..
            } = &e.kind
            else {
                return None;
            };
            let actor = flow.actor_of(*actor);
            let name = actor.actions[*a as usize].as_str();
            (name == action.get() && flows::literal(params, key) == Some(value))
                .then(|| (actor, name, params.clone()))
        })
        .with_context(|| format!("no {action} with {key} {value}"))
}

/// Run `events` (actor, action, params) in `flow` just before its
/// autosave, in order.
pub(crate) fn before_save(flow: &mut Flowchart, events: Vec<(&Actor, &str, Params)>) -> Result<()> {
    let save = only(flow, AUTOSAVE)?;
    let callers = flow.links_to(save);
    let mut first = save;
    for (actor, action, params) in events.into_iter().rev() {
        let (actor, action) = flow.action(actor, action);
        first = flow.push(EventKind::Action {
            next: Some(first),
            actor,
            action,
            params,
        });
    }
    for link in callers {
        flow.link(link, Some(first))?;
    }
    Ok(())
}

/// The index a write to a value that isn't a list gives.
pub(crate) const NO_LIST: i32 = -1;

/// A write to GameData in the opening: its action, the name, the entry of
/// a list (or [`NO_LIST`]) and the value.
pub(crate) type Write = (&'static str, String, i32, Value);

/// Run `writes` in the opening, just before its autosave and in order.
/// Each is a copy of the gear timeline's String64 write.
pub(crate) fn write_data(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    writes: impl IntoIterator<Item = Write>,
) -> Result<()> {
    let gear = flows::timeline(romfs, GEAR)?;
    let (actor, _, params) = event(
        &gear,
        flow::EVENT_TRIGGER_SET_GAME_DATA_STRING64,
        (
            field::GAME_DATA_NAME,
            flag::PLAYER_STATUS_ANOTHER_ERA_EQUIP_WEAPON.get(),
        ),
    )?;
    let events = (writes.into_iter())
        .map(|(action, name, index, value)| {
            let mut p = params.clone();
            flows::set(&mut p, field::GAME_DATA_NAME, flows::string(&name))?;
            flows::set(&mut p, field::INDEX, Value::Int(vec![index]))?;
            flows::set(&mut p, field::VALUE, value)?;
            Ok((actor, action, p))
        })
        .collect::<Result<_>>()?;
    flows::edit(romfs, rewrites, OPENING, |flow| before_save(flow, events))
}

/// Run each `(challenge, step)` in the opening, just before its autosave
/// and in order, as copies of the quest flow's own progress event.
pub fn replay(romfs: &Romfs, rewrites: &mut Rewrites, steps: &[(String, String)]) -> Result<()> {
    if steps.is_empty() {
        return Ok(());
    }
    let progress = steps::progress(&steps::template(romfs)?)?;
    let events = steps
        .iter()
        .map(|(challenge, step)| {
            let params = steps::moving(&progress, flows::string(challenge), flows::string(step))?;
            Ok((&progress.actor, progress.name, params))
        })
        .collect::<Result<Vec<_>>>()?;
    flows::edit(romfs, rewrites, OPENING, |flow| before_save(flow, events))
}

/// Grant `grants` in `flow` just before its autosave, in order, with
/// `template`'s grant event as the model and `wait` after each one.
///
/// A grant queues String64 writes in a fixed pool, and the game aborts
/// when it's full (`0xd24e50`). Grants back to back filled it: 112
/// starting items crashed every new game. With a frame between grants the
/// pool empties, and all 112 land.
fn chain(flow: &mut Flowchart, template: &Flowchart, wait: &Model, grants: &[Grant]) -> Result<()> {
    let (actor, params) = grant_event(template)?;
    let mut events = Vec::with_capacity(grants.len() * 2);
    for g in grants {
        let mut params = granting(
            params,
            Value::String(vec![g.actor.clone()]),
            Value::Bool(vec![g.equip]),
        )?;
        flows::set(&mut params, flows::NUM, Value::Int(vec![g.num]))?;
        events.push((actor, GRANT.1.get(), params));
        events.push((&wait.actor, wait.name, wait.params.clone()));
    }
    before_save(flow, events)
}

/// The get flow's heart gauge calls, in the order a heart container's get
/// runs them: queue the refill, show the hearts, play it. A granted
/// container raises max health and health but leaves the hearts it added
/// drawn empty (live, 2026-11-23: twenty hearts drew as three and the
/// last), so the opening runs these after its grants.
const GAUGE: [(&Name, &Name); 3] = [
    (
        field::UI_SYSTEM_ACTOR,
        flow::EVENT_TRIGGER_RESERVE_RECOVER_OR_ADD_HEART_GAUGE,
    ),
    (
        field::UI_SYSTEM_ACTOR,
        flow::EVENT_TRIGGER_SET_DISPLAY_HEART_GAUGE,
    ),
    (
        field::UI_SYSTEM_ACTOR,
        flow::EVENT_START_RECOVER_OR_ADD_HEART_GAUGE,
    ),
];

/// [`GAUGE`]'s calls, copied from the get flow, when `grants` holds a
/// heart container. None otherwise.
fn redraw(romfs: &Romfs, grants: &[Grant]) -> Result<Vec<Model>> {
    let container = actor::OBJ_HEART_CONTAINER.get();
    if !grants.iter().any(|g| g.actor == container) {
        return Ok(Vec::new());
    }
    let get = flows::timeline(romfs, flow::SY_GET)?;
    (GAUGE.iter())
        .map(|&what| {
            let at = flows::switch(&get, what)
                .with_context(|| format!("{} never runs {}", flow::SY_GET, what.1))?;
            flows::model(&get, what, at)
        })
        .collect()
}

/// Add `grants` to the opening flow in `rewrites`, or the game's own when
/// no other setting rewrote it, then redraw the hearts any heart container
/// added.
pub fn grant(romfs: &Romfs, rewrites: &mut Rewrites, grants: &[Grant]) -> Result<()> {
    if grants.is_empty() {
        return Ok(());
    }
    for g in grants {
        if items::get(romfs, &g.actor)?.is_none() && !crate::known::is_ours(&g.actor) {
            bail!("{} isn't a pouch item. `zootr items` lists them", g.actor);
        }
    }
    let (template, pouch) = inline::Models::load(romfs)?;
    let wait = inline::frame(&pouch)?;
    let gauge = redraw(romfs, grants)?;
    flows::edit(romfs, rewrites, OPENING, |flow| {
        chain(flow, &template, &wait, grants).context("granting the starting items")?;
        let gauge = gauge.iter().map(|m| (&m.actor, m.name, m.params.clone()));
        before_save(flow, gauge.collect())
    })
}

/// Keep each quest `progress` moves on from moving back: every event that
/// moves one to an earlier step is stepped over. A step moves back as
/// readily as forward: Impa's send-off sets the Fire quest to
/// `KakarikoVillageNpc`, two steps before the trail the gate preset opens.
pub fn hold(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    all: &Flows,
    progress: &[(String, String)],
) -> Result<()> {
    if progress.is_empty() {
        return Ok(());
    }
    let gd = GameData::load(romfs)?;
    let wait = inline::frame(&flows::timeline(romfs, inline::POUCH)?)?;
    for (challenge, step) in progress {
        let steps = (gd.enum_values(&saved(challenge)))
            .with_context(|| format!("{challenge} isn't a quest"))?;
        let at = (steps.iter().position(|s| s == step))
            .with_context(|| format!("{step} isn't a step of {challenge}"))?;
        let rewinds = |flow: &Flowchart| rewinds(flow, challenge, &steps[..at]);
        let mut names: Vec<&String> = (all.charts.iter())
            .filter(|(_, flow)| !rewinds(flow).is_empty())
            .map(|(name, _)| name)
            .collect();
        names.sort();
        for name in names {
            flows::edit(romfs, rewrites, name, |flow| {
                quiet_end(flow, &wait);
                rewinds(flow)
                    .into_iter()
                    .try_for_each(|e| flows::step_over(flow, e))
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::{item, scene};
    use crate::starting::{Start, with_gives};
    use crate::steps::{PROGRESS, moves_to, named};
    use crate::vocab::Item;
    use oot_api::{GetEpona, GetStoneOfFire, GotoHyruleCastle, SageOfSpirit, Step};

    /// Every event any of `flow`'s entries reaches.
    fn reached(flow: &Flowchart) -> BTreeSet<u16> {
        (flow.entry_points.iter())
            .flat_map(|e| flows::reachable_from(flow, e.main))
            .collect()
    }

    #[test]
    fn a_heart_container_redraws_the_hearts_after_the_grants() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let opening = |hearts: i32| {
            let mut start = Start::of(&[Item::KokiriSword]);
            start.add_word("heart-containers", hearts).unwrap();
            let pouch = crate::inventory::Pouch::load(&romfs).unwrap();
            let mut rewrites = Rewrites::new();
            grant(&romfs, &mut rewrites, &start.grants(&pouch)).unwrap();
            flows::current(&romfs, &rewrites, OPENING).unwrap()
        };
        let flow = opening(2);
        let save = only(&flow, AUTOSAVE).unwrap();
        // Pushed last to first: the last grant, then the gauge in order,
        // then the save.
        let last = *flows::running(&flow, GRANT).first().unwrap();
        let mut at = last;
        for what in GAUGE {
            at = loop {
                let EventKind::Action { next, .. } = flow.events[at as usize].kind else {
                    unreachable!()
                };
                let next = next.unwrap();
                if flows::running(&flow, what).contains(&next) {
                    break next;
                }
                at = next;
            };
        }
        let EventKind::Action { next, .. } = flow.events[at as usize].kind else {
            unreachable!()
        };
        assert_eq!(next, Some(save));
        let none = opening(0);
        assert!(GAUGE.iter().all(|&w| flows::running(&none, w).is_empty()));
    }

    #[test]
    fn grants_run_in_order_before_the_autosave() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let before = flows::load(&romfs, OPENING).unwrap().unwrap();
        let mut flow = Flowchart::parse(&before.to_bytes()).unwrap().unwrap();
        let mut start = Start::default();
        start.add(Item::Bombs, 20).unwrap();
        start.add(Item::BombBag, 1).unwrap();
        start.add(Item::KokiriSword, 1).unwrap();
        let pouch = crate::inventory::Pouch::load(&romfs).unwrap();
        let (template, pouch_flow) = inline::Models::load(&romfs).unwrap();
        let wait = inline::frame(&pouch_flow).unwrap();
        chain(&mut flow, &template, &wait, &start.grants(&pouch)).unwrap();
        let save = only(&flow, AUTOSAVE).unwrap();
        // Pushed last to first, so reversed they run in order: the bag, the
        // sword, then the bombs.
        let mut run = flows::running(&flow, GRANT);
        run.reverse();
        assert_eq!(run.len(), 3, "{run:?}");
        let after = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        assert_eq!(after.links_to(run[0]), before.links_to(save));
        // Each grant waits a frame before the next one, and the last before
        // the save.
        let next = |e: u16| match after.events[e as usize].kind {
            EventKind::Action { next, .. } => next.unwrap(),
            _ => unreachable!(),
        };
        let waits: Vec<_> = run.iter().map(|&g| next(g)).collect();
        assert_eq!(
            waits.iter().map(|&w| next(w)).collect::<Vec<_>>(),
            [run[1], run[2], save]
        );
        for &w in &waits {
            let EventKind::Action {
                actor,
                action,
                params,
                ..
            } = &after.events[w as usize].kind
            else {
                unreachable!()
            };
            let actor = after.actor_of(*actor);
            assert_eq!(
                (
                    actor.name.as_str(),
                    actor.actions[*action as usize].as_str()
                ),
                flows::said(inline::WAIT)
            );
            assert!(params.contains(&("Frames".into(), Value::Int(vec![1]))));
        }
        let params = |e: u16| match &after.events[e as usize].kind {
            EventKind::Action { params, .. } => params.clone(),
            _ => unreachable!(),
        };
        let has = |e: u16, key: &str, v: Value| params(e).contains(&(key.into(), v));
        let (bag, sword) = (run[0], run[1]);
        assert!(has(
            sword,
            "Actor",
            Value::String(vec![item::SWORD_KOKIRI.to_string()])
        ));
        assert!(has(
            sword,
            field::IS_EQUIP_D_IRECT.get(),
            Value::Bool(vec![true])
        ));
        assert!(has(run[2], flows::NUM, Value::Int(vec![20])));
        assert!(has(
            bag,
            field::IS_EQUIP_D_IRECT.get(),
            Value::Bool(vec![false])
        ));
    }

    #[test]
    fn an_unknown_given_item_is_refused() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let err = grant(
            &romfs,
            &mut Rewrites::new(),
            &with_gives(vec![], &["Item_A".into()]),
        )
        .unwrap_err();
        assert!(err.to_string().contains("Item_A"), "{err}");
        let mut rewrites = Rewrites::new();
        grant(
            &romfs,
            &mut rewrites,
            &with_gives(vec![], &[item::GLASS_TRUTH.to_string()]),
        )
        .unwrap();
        assert!(rewrites.contains_key(&flows::rel(OPENING)));
    }

    #[test]
    fn the_opening_replays_the_steps_it_is_given() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::new();
        let (quest, step) = steps::named(SageOfSpirit::Step02);
        replay(&romfs, &mut rewrites, &[(quest.clone(), step.clone())]).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(OPENING)])
            .unwrap()
            .unwrap();
        // The vanilla opening already starts the Deku Tree quest.
        let ours = |e: &&u16| match &flow.events[**e as usize].kind {
            EventKind::Action { params, .. } => {
                flows::param(params, field::CHALLENGE_NAME) == Some(quest.as_str())
            }
            _ => false,
        };
        let running = flows::running(&flow, steps::PROGRESS);
        let [at] = running.iter().filter(ours).copied().collect::<Vec<_>>()[..] else {
            panic!("one progress of ours in {running:?}")
        };
        let EventKind::Action { params, .. } = &flow.events[at as usize].kind else {
            unreachable!()
        };
        assert_eq!(flows::param(params, field::STEP_NAME), Some(step.as_str()));
        assert!(params.contains(&(steps::QUIET.to_string(), Value::Bool(vec![true]))));
        let save = only(&flow, AUTOSAVE).unwrap();
        assert_eq!(flow.links_to(save), [ounce_formats::Link::Next(at)]);
        let none = &mut Rewrites::new();
        replay(&romfs, none, &[]).unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn steps_replay_in_the_order_given() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::new();
        let steps = [SageOfSpirit::Step02, GotoHyruleCastle::Step02].map(steps::named);
        replay(&romfs, &mut rewrites, &steps).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(OPENING)])
            .unwrap()
            .unwrap();
        let save = only(&flow, AUTOSAVE).unwrap();
        let [ounce_formats::Link::Next(last)] = flow.links_to(save)[..] else {
            panic!("one event before the autosave")
        };
        let named = |e: u16| match &flow.events[e as usize].kind {
            EventKind::Action { params, next, .. } => (
                flows::param(params, field::CHALLENGE_NAME).map(str::to_owned),
                *next,
            ),
            _ => panic!("not an action"),
        };
        assert_eq!(
            named(last),
            (Some(flow::GOTO_HYRULE_CASTLE.to_string()), Some(save))
        );
        let [ounce_formats::Link::Next(first)] = flow.links_to(last)[..] else {
            panic!("the first step runs the second")
        };
        assert_eq!(named(first).0.as_deref(), Some(&**flow::SAGE_OF_SPIRIT));
    }

    #[test]
    fn a_quest_the_opening_moves_on_never_moves_back() {
        let Some(romfs) = dev_dump() else { return };
        let all = Flows::shared(&romfs).unwrap();
        let mut rewrites = Rewrites::new();
        let trail = named(GetStoneOfFire::DeathMtTrailIn);
        hold(&romfs, &mut rewrites, &all, &[trail]).unwrap();
        let earlier = [
            GetStoneOfFire::Ready,
            GetStoneOfFire::KakarikoVillageNpc,
            GetStoneOfFire::KakarikoVillageLetter,
        ];
        let sets = |flow: &Flowchart, steps: &[Step]| {
            let reached = reached(flow);
            (steps.iter().flat_map(|&s| moves_to(flow, s))).any(|e| reached.contains(&e))
        };
        // Impa's send-off moved it back before.
        assert!(sets(&all.charts[&**flow::DOOR_OF_TIME], &earlier));
        let after = |name: &str| flows::current(&romfs, &rewrites, name).unwrap();
        for name in all.charts.keys() {
            assert!(!sets(&after(name), &earlier), "{name} still moves it back");
        }
        let door = after(flow::DOOR_OF_TIME);
        // Its own step, the Door of Time's, stays.
        assert!(
            flows::running(&door, PROGRESS)
                .iter()
                .any(|e| reached(&door).contains(e))
        );
        // The trail's arrival still moves it on.
        let fire = after(flow::GET_STONE_OF_FIRE);
        assert!(sets(&fire, &[GetStoneOfFire::DeathMtTrailNpc]));
    }

    #[test]
    fn epona_won_at_the_start_stays_won() {
        let Some(romfs) = dev_dump() else { return };
        let all = Flows::shared(&romfs).unwrap();
        let won = named(GetEpona::Complete);
        let epona = won.0.clone();
        let gd = GameData::load(&romfs).unwrap();
        let steps = gd.enum_values(&saved(&epona)).unwrap();
        let (last, earlier) = steps.split_last().unwrap();
        assert_eq!(*last, won.1);
        let mut rewrites = Rewrites::new();
        hold(&romfs, &mut rewrites, &all, &[won]).unwrap();
        let moves = |flow: &Flowchart| {
            let reached = reached(flow);
            (rewinds(flow, &epona, earlier).iter()).any(|e| reached.contains(e))
        };
        // Malon's song, and the grown Malon, whose flow has no quiet end.
        for name in [scene::MELODY_GET_EPONA, actor::NPC_HYLIA_MALON_ADULT] {
            assert!(moves(&all.charts[&**name]), "{name}");
        }
        for name in all.charts.keys() {
            let flow = flows::current(&romfs, &rewrites, name).unwrap();
            assert!(!moves(&flow), "{name} still moves her back");
        }
    }
}

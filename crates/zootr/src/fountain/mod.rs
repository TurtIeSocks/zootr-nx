//! The Great Fairies' fountains, cut down to the offering and the gift. A
//! visit is one event, which Zelda's Lullaby on the Triforce mark starts,
//! with the offering's choice inside it, so the story cut leaves it whole
//! (50 to 115 s). With the Great Fairies area skipped, what only shows the
//! scene goes: the fairy rising and leaving, the camera, effects, waits,
//! Navi, and every line but the offering's prompt and the replies to a
//! decline. The choice, the payment, the gift, the flags and the heal stay,
//! in order. The fairy never shows. What she asks is [`prices`]'s,
//! whether the area is skipped or not.

pub(crate) mod prices;

use std::collections::BTreeSet;

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart, Value};
use ounce_romfs::Romfs;

use crate::flows::{self, Rewrites};
use crate::known::{Name, actor, field, flow, scene};
use crate::prune::{bypass, remove};

/// The fountains' flows. Din's comes first: it holds the parts the others
/// call, so it is trimmed before they are.
pub(crate) const FOUNTAINS: [&Name; 6] = [
    scene::FAIRY_FOUNTAIN_DIN,
    scene::FAIRY_FOUNTAIN_COURAGE,
    scene::FAIRY_FOUNTAIN_FRORE,
    scene::FAIRY_FOUNTAIN_NAYRU,
    scene::FAIRY_FOUNTAIN_POWER,
    scene::FAIRY_FOUNTAIN_WISDOM,
];

/// Each fountain's fairy.
const FAIRIES: [&Name; 6] = [
    actor::NPC_GREAT_FAIRY_001,
    actor::NPC_GREAT_FAIRY_002,
    actor::NPC_GREAT_FAIRY_003,
    actor::NPC_GREAT_FAIRY_004,
    actor::NPC_GREAT_FAIRY_005,
    actor::NPC_GREAT_FAIRY_006,
];

/// Actors that only stage the scene: whatever they do goes.
const STAGING: [&Name; 7] = [
    flow::EVENT_CAMERA,
    field::POST_PROCESSING_ACTOR,
    field::DEVELOP_EVENT_SYSTEM_ACTOR,
    flow::EVENT_WORLD_MANAGER_CONTROLLER,
    actor::LOCATOR,
    actor::NPC_NAVI,
    actor::PLAYER_EVENT,
];

/// The entries in Din's flow that answer a decline and a short purse: their
/// lines stay.
const REPLIES: [&Name; 2] = [flow::DONT_PAY1, flow::DONT_PAY2];

/// Trims every fountain's flow into `rewrites`.
pub(crate) fn trim(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let mut empty = BTreeSet::new();
    for name in FOUNTAINS {
        flows::edit(romfs, rewrites, name, |f| cut(f, &mut empty))?;
    }
    Ok(())
}

/// Takes what only shows the scene out of `f`. `empty` holds the entries,
/// as (flow, entry), that trimming left with nothing: calls to them go too.
fn cut(f: &mut Flowchart, empty: &mut BTreeSet<(String, String)>) -> Result<()> {
    let kept = lines(f);
    let mut gone = BTreeSet::new();
    for e in 0..f.events.len() as u16 {
        if shows(f, e, &kept) {
            remove(f, e)?;
            gone.insert(e);
        }
    }
    loop {
        let name = f.name.clone();
        empty.extend(
            (f.entry_points.iter())
                .filter(|ep| ep.main.is_none())
                .map(|ep| (name.clone(), ep.name.clone())),
        );
        // A fork left with no branch ran nothing.
        gone.extend((0u16..).zip(&f.events).filter_map(|(i, e)| {
            matches!(&e.kind, EventKind::Fork { branches, .. } if branches.is_empty()).then_some(i)
        }));
        let mut changed = false;
        for e in 0..f.events.len() as u16 {
            if gone.contains(&e) {
                continue;
            }
            let next = match &f.events[e as usize].kind {
                EventKind::SubFlow {
                    flowchart,
                    entry_point,
                    ..
                } => {
                    let callee = if flowchart.is_empty() {
                        &name
                    } else {
                        flowchart
                    };
                    if !empty.contains(&(callee.clone(), entry_point.clone())) {
                        continue;
                    }
                    remove(f, e)?;
                    gone.insert(e);
                    changed = true;
                    continue;
                }
                EventKind::Switch { cases, .. } => match settled(cases, &gone) {
                    Some(next) => next,
                    None => continue,
                },
                _ => continue,
            };
            bypass(f, e, next)?;
            gone.insert(e);
            changed = true;
        }
        if !changed {
            return Ok(());
        }
    }
}

/// What a switch whose choice no longer matters runs instead: every case
/// ended (`None`), or every case runs the same event.
fn settled(cases: &[(u32, u16)], gone: &BTreeSet<u16>) -> Option<Option<u16>> {
    // A case still naming an event that went had nothing after it.
    if cases.iter().all(|c| gone.contains(&c.1)) {
        return Some(None);
    }
    let first = cases.first()?.1;
    cases.iter().all(|c| c.1 == first).then_some(Some(first))
}

/// The lines of `f` that stay: each prompt with a choice, and in Din's flow
/// the replies to a decline.
pub(crate) fn lines(f: &Flowchart) -> BTreeSet<u16> {
    let replies: BTreeSet<u16> = (f.entry_points.iter())
        .filter(|ep| REPLIES.iter().any(|r| ep.name == r.get()))
        .flat_map(|ep| flows::reachable_from(f, ep.main))
        .collect();
    (0u16..)
        .zip(&f.events)
        .filter(|(i, e)| match &e.kind {
            EventKind::Action { params, .. } => {
                talks(f, *i)
                    && (replies.contains(i)
                        || !params.iter().any(|(k, v)| {
                            k == field::CHOICE_NUMBER.get() && *v == Value::Int(vec![0])
                        }))
            }
            _ => false,
        })
        .map(|(i, _)| i)
        .collect()
}

/// Whether event `e` of `f` is a line.
pub(crate) fn talks(f: &Flowchart, e: u16) -> bool {
    matches!(&f.events[e as usize].kind,
        EventKind::Action { actor, action, .. }
            if f.actor_of(*actor).actions[*action as usize] == flow::EVENT_TALK.get())
}

/// Whether event `e` of `f` only shows the scene, `kept` being the lines
/// that stay.
pub(crate) fn shows(f: &Flowchart, e: u16, kept: &BTreeSet<u16>) -> bool {
    match &f.events[e as usize].kind {
        EventKind::Action { actor, action, .. } => {
            let actor = f.actor_of(*actor);
            let (who, act) = (
                actor.name.as_str(),
                actor.actions[*action as usize].as_str(),
            );
            if act == flow::EVENT_TALK {
                return !kept.contains(&e);
            }
            act == flow::EVENT_WAIT
                || act == flow::EVENT_TRIGGER_CONTROLLER_RUMBLE
                || STAGING.iter().any(|s| who == s.get())
                // The fairy goes offstage at the start and the end: that stays.
                || (FAIRIES.iter().any(|s| who == s.get()) && act != flow::EVENT_GO_OFFSTAGE_FOR_USER)
        }
        EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        } => {
            flowchart == flow::COMMON_CAMERA_PLN.get()
                || (flowchart == flow::TRI_FORCE_POINT.get()
                    && entry_point == flow::REMAIN_NUMBER.get())
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every event `f` runs, from any entry.
    fn reach(f: &Flowchart) -> BTreeSet<u16> {
        (f.entry_points.iter())
            .flat_map(|ep| flows::reachable_from(f, ep.main))
            .collect()
    }

    /// Whether `e` of `f` must stay: an action the trim keeps (a set, the
    /// payment, a kept line, the music, the skip markers), a call into
    /// another flow than the fountains (the gift, the heal), or the offering.
    fn effect(f: &Flowchart, e: u16, kept: &BTreeSet<u16>) -> bool {
        if shows(f, e, kept) {
            return false;
        }
        match &f.events[e as usize].kind {
            EventKind::Action { .. } => true,
            EventKind::SubFlow { flowchart, .. } => {
                !flowchart.is_empty() && !FOUNTAINS.iter().any(|n| flowchart == n.get())
            }
            EventKind::Switch { actor, query, .. } => {
                f.actor_of(*actor).queries[*query as usize] == flow::EVENT_QUERY_TALK_CHOICE2.get()
            }
            _ => false,
        }
    }

    #[test]
    fn a_visit_keeps_the_offering_and_the_gift_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::new();
        trim(&romfs, &mut rewrites).unwrap();
        let mut wrong = Vec::new();
        for name in FOUNTAINS {
            let vanilla = flows::current(&romfs, &Rewrites::new(), name).unwrap();
            let f = flows::current(&romfs, &rewrites, name).unwrap();
            let kept = lines(&vanilla);
            let (before, after) = (reach(&vanilla), reach(&f));
            assert!(after.is_subset(&before), "{name} runs something new");
            let shown = after.iter().filter(|&&e| shows(&vanilla, e, &kept));
            wrong.extend(shown.map(|e| format!("{name} #{e} still shows the scene")));
            let lost = before
                .iter()
                .filter(|&&e| effect(&vanilla, e, &kept) && !after.contains(&e));
            wrong.extend(lost.map(|e| format!("{name} #{e} lost an effect")));
            let gift = after.iter().any(|&e| {
                matches!(&f.events[e as usize].kind,
                    EventKind::SubFlow { flowchart, .. } if flowchart == scene::SY_GET_IN_EVENT.get())
            });
            assert!(gift, "{name} lost its gift");
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

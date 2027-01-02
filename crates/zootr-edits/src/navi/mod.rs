//! Quiet Navi: the talks Navi starts on her own, stepped over. See
//! `docs/superpowers/specs/2026-11-11-quiet-navi-design.md`.

mod forced;
mod kept;

pub use forced::FORCED;
pub use kept::{ASKED, ASKED_FLOW, ASKED_PREFIX};

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Link};

use crate::flows::{self, Rewrites};
use crate::known::{EntryName, actor, entry, flow};

/// Entry points of `flow` that reach a Navi talk in it.
pub fn nagging(flow: &Flowchart) -> Vec<String> {
    flow.entry_points
        .iter()
        .filter(|ep| {
            reached(flow, &[ep.name.as_str()])
                .unwrap_or_default()
                .into_iter()
                .any(|e| is_talk(flow, e))
        })
        .map(|ep| ep.name.clone())
        .collect()
}

/// Steps over every Navi talk the `FORCED` entries reach, and the camera
/// moves that frame them.
pub fn quiet(rewrites: &mut Rewrites) -> Result<()> {
    for (flow, entries) in FORCED {
        rewrites.edit(flow, |f| silence(f, entries))?;
    }
    Ok(())
}

fn silence(flow: &mut Flowchart, entries: &[&EntryName]) -> Result<()> {
    let others: Vec<&str> = flow
        .entry_points
        .iter()
        .map(|ep| ep.name.as_str())
        .filter(|n| !entries.iter().any(|e| *e == *n))
        .collect();
    let kept = reached(flow, &others)?;
    let talks: BTreeSet<u16> = reached(flow, entries)?
        .into_iter()
        .filter(|&e| is_talk(flow, e) || (is_framing(flow, e) && !kept.contains(&e)))
        .collect();
    // With none found she'd still talk.
    let talking = talks.iter().any(|&e| is_talk(flow, e));
    ensure!(talking, "{} has no Navi talk to quiet", flow.name);
    for &at in &talks {
        let to = past(flow, at, &talks)?;
        for link in flow.links_to(at) {
            match (link, to) {
                // Another talk, itself stepped over.
                (Link::Next(i), _) if talks.contains(&i) => {}
                (Link::Branch(..), None) => {
                    // A flow that ends only on its own talk has no quiet
                    // event to end on: take its own, or fade in and end.
                    let end =
                        flows::ending_or_new(flow).unwrap_or_else(|| flows::fade_in(flow, None));
                    flow.link(link, Some(end))?;
                }
                _ => flow.link(link, to)?,
            }
        }
    }
    // A Yes/No she asks went with her talk: take its first answer.
    for at in reached(flow, entries)? {
        if !kept.contains(&at) && asks(flow, at) {
            flow.settle(at, EventKind::YES)?;
        }
    }
    Ok(())
}

/// Whether `e` asks which answer Link chose in a talk.
fn asks(flow: &Flowchart, e: u16) -> bool {
    let EventKind::Switch { actor, query, .. } = &flow.events[e as usize].kind else {
        return false;
    };
    let query = &flow.actor_of(*actor).queries[*query as usize];
    [
        entry::EVENT_QUERY_TALK_CHOICE2,
        entry::EVENT_QUERY_TALK_CHOICE3,
        entry::EVENT_QUERY_TALK_CHOICE4,
    ]
    .iter()
    .any(|n| ***n == **query)
}

/// Every event `entries` can run, through calls into the flow's own
/// entries.
fn reached(flow: &Flowchart, entries: &[impl AsRef<str>]) -> Result<BTreeSet<u16>> {
    let runs = entries.iter().map(|e| flows::reachable(flow, e.as_ref()));
    Ok(runs
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect())
}

/// Whether `entry` is one of `talk`'s Navi entries (`talk` then `Navi`).
fn navis(entry: &str, talk: &str) -> bool {
    entry
        .strip_prefix(talk)
        .is_some_and(|rest| rest.starts_with("Navi"))
}

/// Navi saying something, flying in to say it, or the tutorial screen
/// after.
fn is_talk(flow: &Flowchart, e: u16) -> bool {
    match &flow.events[e as usize].kind {
        EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        } => {
            (flowchart == flow::NAVI_EVENT_COMMON && navis(entry_point, "EventTalk_"))
                || navis(entry_point, "InitTalk_")
                || entry_point == entry::INIT_TALK_NAVI_HELP
                || flowchart == flow::ACTION_GUIDE
        }
        EventKind::Action { actor, action, .. } => {
            let actor = flow.actor_of(*actor);
            actor.name == actor::NPC_NAVI
                && actor.actions[*action as usize].starts_with(entry::EVENT_TALK.get())
        }
        _ => false,
    }
}

/// A camera move that frames Navi's talk, short of the flow's end. Kept
/// where an entry left alone reaches it too.
fn is_framing(flow: &Flowchart, e: u16) -> bool {
    let EventKind::Action {
        actor,
        action,
        next: Some(_),
        ..
    } = &flow.events[e as usize].kind
    else {
        return false;
    };
    let actor = flow.actor_of(*actor);
    actor.name == actor::EVENT_CAMERA
        && actor.actions[*action as usize] == entry::EVENT_MOVE_TO_TARGET_POS_CAMERA
}

/// Where to go instead of talk `at`: its next event, past any further
/// talks. `None` is the end of the flow.
fn past(flow: &Flowchart, mut at: u16, talks: &BTreeSet<u16>) -> Result<Option<u16>> {
    for _ in 0..flow.events.len() {
        let next = flows::next_of(&flow.events[at as usize].kind)
            .with_context(|| format!("talk {at} has no next"))?;
        match next {
            Some(n) if talks.contains(&n) => at = n,
            _ => return Ok(next),
        }
    }
    bail!("talks loop back on themselves")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{FlagName, field, flag, flow, scene};
    use ounce_romfs::Romfs;

    fn quieted(romfs: &Romfs) -> Rewrites<'_> {
        let mut rewrites = Rewrites::new(romfs);
        quiet(&mut rewrites).unwrap();
        rewrites
    }

    fn parse(rewrites: &Rewrites, flow: &str) -> Flowchart {
        Flowchart::parse(&rewrites[&flows::rel(flow)])
            .unwrap()
            .unwrap()
    }

    fn talks(flow: &Flowchart, entries: &[impl AsRef<str>]) -> usize {
        let reached = reached(flow, entries).unwrap();
        reached.into_iter().filter(|&e| is_talk(flow, e)).count()
    }

    #[test]
    fn forced_entries_reach_no_navi_talk() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        for (name, entries) in FORCED {
            let before = flows::load(&romfs, name).unwrap().unwrap();
            assert!(talks(&before, entries) > 0, "{name} had nothing to quiet");
            assert_eq!(talks(&parse(&rewrites, name), entries), 0, "{name}");
        }
    }

    /// A Yes/No Navi asks is stepped over with her talk, so nothing may ask
    /// for its answer after (the training ground's exit).
    #[test]
    fn forced_entries_ask_no_choice() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        for (name, entries) in FORCED {
            let flow = parse(&rewrites, name);
            let asked: Vec<u16> = reached(&flow, entries)
                .unwrap()
                .into_iter()
                .filter(|&e| asks(&flow, e))
                .collect();
            assert!(asked.is_empty(), "{name} asks at {asked:?}");
        }
    }

    /// Quieting answers a question for Link, so a menu he opened goes dead or
    /// always picks its first row (the bed, Farore's Wind). Only these two
    /// may be: leaving the training ground, and reading a note he checked.
    #[test]
    fn only_these_questions_are_answered_for_link() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let asking: BTreeSet<&str> = FORCED
            .iter()
            .filter(|(name, entries)| {
                let flow = flows::load(&romfs, name).unwrap().unwrap();
                let reached = reached(&flow, entries).unwrap();
                reached.into_iter().any(|e| asks(&flow, e))
            })
            .map(|(name, _)| name.get())
            .collect();
        let answered = [flow::SAGE_OF_SPIRIT.get(), flow::HRL_FIELD_NOTE_00.get()];
        assert_eq!(asking, BTreeSet::from(answered));
    }

    #[test]
    fn a_flow_with_no_talk_left_to_quiet_is_refused() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        for (name, entries) in FORCED {
            let err = silence(&mut parse(&rewrites, name), entries).unwrap_err();
            assert!(err.to_string().contains("no Navi talk"), "{name}: {err}");
        }
    }

    /// The skips rewrite these flows first, and leave each a talk.
    #[test]
    fn every_forced_flow_still_talks_after_the_skips() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flows = crate::events::Flows::shared(&romfs).unwrap();
        let skips = crate::settings::Skips::every();
        let (mut rewrites, _) = crate::cutscenes::skip(&romfs, &flows, &skips).unwrap();
        quiet(&mut rewrites).unwrap();
    }

    #[test]
    fn kept_entries_still_talk() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        let door = parse(&rewrites, flow::DOOR_OF_TIME);
        assert!(talks(&door, &[flow::CHECK_SPIRIT_STONE_BASE]) > 0);
        assert!(!rewrites.contains_key(&flows::rel(flow::FIELD_PLANT_MAGIC_BEAN)));
        let soil = flows::load(&romfs, flow::FIELD_PLANT_MAGIC_BEAN)
            .unwrap()
            .unwrap();
        assert!(talks(&soil, &[entry::CHECK_SOIL]) > 0);
    }

    #[test]
    fn the_deku_tree_arrival_keeps_the_camera_still() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        let flow = parse(&rewrites, flow::NAVI_HINT);
        let reached = reached(&flow, &[entry::HINT_DUNGEON_TUTORIAL_EVENT]).unwrap();
        assert!(!reached.into_iter().any(|e| is_framing(&flow, e)));
    }

    #[test]
    fn every_forced_entry_exists() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (name, entries) in FORCED {
            let flow = flows::load(&romfs, name).unwrap().unwrap();
            for e in entries {
                assert!(flow.entry(e).is_some(), "{name}::{e}");
            }
        }
    }

    #[test]
    fn the_lost_woods_arrival_keeps_its_flags() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = quieted(&romfs);
        const FLAG: &FlagName =
            flag::HAVE_TALKED_SPECIAL_DM_SY_BANC_CHANGE_ARRIVE_GET_STONE_OF_FIRE_ARRIVE_FROM_KOKIRI_EVENT312;
        let flow = parse(&rewrites, scene::SY_BANC_CHANGE_ARRIVE);
        let sets = reached(&flow, &[flow::GET_STONE_OF_FIRE_ARRIVE_FROM_KOKIRI])
            .unwrap()
            .into_iter()
            .any(|e| match &flow.events[e as usize].kind {
                EventKind::Action { params, .. } => params.iter().any(|(k, v)| {
                    k == field::GAME_DATA_NAME && v.as_str().is_some_and(|v| v == FLAG)
                }),
                _ => false,
            });
        assert!(sets);
    }
}

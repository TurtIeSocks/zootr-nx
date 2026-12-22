//! A skipped scene's wrapper in its caller. Some callers fade to black
//! before a scene, warp Link onto his mark, wait and fade back in after
//! it. With the scene swapped for its played flag (`cut::swap`) that
//! wrapper was all that stayed: a blink, as child Link first walks up to
//! Darunia. Its fades go, and what they covered: waits, Link's and Navi's
//! warps, camera moves. Flags, quest steps, talks and grants stay. A caller
//! that instead fades out right after a scene that ended on black, to set
//! the next moment up unseen, holds a black screen just the same (Zelda,
//! once she has given the letter): that hold goes too. A caller that fades
//! out before a scene and never back in, since the scene faded back in as
//! it ended, loses that fade-out alone (the Master Sword's discovery). And
//! a camera swing straight after a scene, which brought the camera back
//! from the scene's last shot, goes: with no scene it swung the camera
//! away from Link and back (the owl's, as Link first enters the field).

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart, Link, Value};
use ounce_romfs::Romfs;

use crate::cut::CHOICE;
use crate::cutscenes::{TRANSITION, transition};
use crate::events::Flows;
use crate::events::PLAYER_WARP;
use crate::flags::played_flag;
use crate::flows::{self, GAME_DATA, Rewrites, param};
use crate::known::{actor, field, flow};
use crate::prune::{after, remove};

/// How many events back from the flag its fade-out may stand.
const BACK: usize = 8;
/// How many events on from the flag its fade-in may stand.
const ON: usize = 24;

/// What an event is to a wrapper.
#[derive(PartialEq)]
enum Role {
    FadeOut,
    FadeIn,
    /// Something only a fade hid: a wait, a warp, a camera move.
    Cover,
    /// Something a wrapper can't reach past: a choice, a talk, another
    /// scene, a map change.
    Stop,
    Pass,
}

fn role(f: &Flowchart, e: u16) -> Role {
    match &f.events[e as usize].kind {
        EventKind::Action { actor, action, .. } => {
            let actor = f.actor_of(*actor);
            let (who, act) = (
                actor.name.as_str(),
                actor.actions[*action as usize].as_str(),
            );
            if who == field::UI_SYSTEM_ACTOR && act == flow::EVENT_EVENT_FADE_OUT {
                Role::FadeOut
            } else if who == field::UI_SYSTEM_ACTOR && act == flow::EVENT_EVENT_FADE_IN {
                Role::FadeIn
            } else if act == TRANSITION
                || act == flow::EVENT_TALK
                || act == flow::EVENT_RESERVE_BANC_CHANGE
            {
                Role::Stop
            } else if covers(who, act) {
                Role::Cover
            } else {
                Role::Pass
            }
        }
        EventKind::SubFlow { flowchart, .. } if flowchart == flow::COMMON_CAMERA_PLN => Role::Cover,
        EventKind::Switch { actor, query, .. } => {
            let chooses = f.actor_of(*actor).queries[*query as usize].contains(CHOICE);
            if chooses { Role::Stop } else { Role::Pass }
        }
        EventKind::SubFlowSwitch { .. } | EventKind::Return { .. } => Role::Stop,
        EventKind::SubFlow { .. } | EventKind::Fork { .. } | EventKind::Join { .. } => Role::Pass,
    }
}

/// Whether `who`'s `act` only matters behind a fade.
fn covers(who: &str, act: &str) -> bool {
    act == flow::EVENT_WAIT
        || act.starts_with(PLAYER_WARP)
        || who == flow::EVENT_CAMERA
        || (who == actor::NPC_NAVI
            && (act == flow::EVENT_WARP_TO_TARGET_ACTOR
                || act == flow::EVENT_NAVI_WARP_TO_PLAYER_HOME_POSITION))
        || (who == field::POST_PROCESSING_ACTOR
            && act == flow::EVENT_RESET_TO_IN_GAME_PARAMETERS_DO_F)
}

/// Once every skip is in `rewrites`: each transition of `all`'s flows that
/// a skip swapped for its played flag loses its wrapper. After all of them,
/// so a chain of skipped scenes (Zelda's) is swapped whole before its
/// wrapper is looked for. A swap rewrites the transition in place, so the
/// vanilla flow's transitions name the events to look at.
pub(crate) fn pass(romfs: &Romfs, all: &Flows, rewrites: &mut Rewrites) -> Result<()> {
    let names: Vec<String> = (rewrites.keys())
        .filter_map(|rel| flows::name_of(rel))
        .map(str::to_owned)
        .collect();
    for name in names {
        let Some(vanilla) = all.charts.get(&name) else {
            continue;
        };
        let played: Vec<(u16, &str)> = (0u16..)
            .zip(&vanilla.events)
            .filter_map(|(i, e)| Some((i, transition(vanilla, &e.kind)?)))
            .collect();
        if played.is_empty() {
            continue;
        }
        flows::edit(romfs, rewrites, &name, |f| {
            for (at, scene) in played {
                if swapped(f, at, scene) {
                    unwrap(f, at)?;
                    for e in swings(f, at) {
                        remove(f, e)?;
                    }
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Whether event `at` of `f` sets `scene`'s played flag.
pub(crate) fn swapped(f: &Flowchart, at: u16, scene: &str) -> bool {
    matches!(&f.events[at as usize].kind,
        EventKind::Action { params, .. } if param(params, GAME_DATA) == Some(&played_flag(scene)))
}

/// Whether `flag` still stands inside a wrapper.
#[cfg(test)]
pub(crate) fn wrapped(f: &Flowchart, flag: u16) -> bool {
    wrapper(f, flag).is_some()
}

/// Whether event `e` fades back in.
#[cfg(test)]
pub(crate) fn fades_in(f: &Flowchart, e: u16) -> bool {
    role(f, e) == Role::FadeIn
}

/// Removes the wrapper around `flag`, the played flag a skipped scene's
/// transition became, see [`wrapper`].
pub(crate) fn unwrap(f: &mut Flowchart, flag: u16) -> Result<()> {
    for e in wrapper(f, flag).into_iter().flatten() {
        remove(f, e)?;
    }
    Ok(())
}

/// The wrapper around `flag`: its fade-out (`wrap`), the first fade-in on
/// each way on from it, and every cover between. With no fade-in on any
/// way, the scene faded back in as it ended, and only a fade-out the caller
/// waited on before it is left to go, once every way on ends: what follows
/// stays, Link's warp to where the scene left him included. A flow without
/// a fade-out, with a stop between it and the flag, or with a way on that
/// stops before any fade-in, has none.
fn wrapper(f: &Flowchart, flag: u16) -> Option<Vec<u16>> {
    let (out, from) = wrap(f, flag)?;
    let on = on_from(f, from);
    if !on.ins.is_empty() {
        return Some(on.covered.into_iter().chain(on.ins).chain([out]).collect());
    }
    (from == flag && !on.stopped && waited(f, out)).then(|| vec![out])
}

/// The camera swings right after `flag`: timed moves of the event camera on
/// its way on, or heading a branch of a fork there, before anything that
/// isn't a flag, a step or a cover. An instant move is a cut, not a swing,
/// and stays.
fn swings(f: &Flowchart, flag: u16) -> Vec<u16> {
    let mut out = Vec::new();
    for e in chain(f, flag).skip(1).take(BACK) {
        if let EventKind::Fork { branches, .. } = &f.events[e as usize].kind {
            out.extend(branches.iter().copied().filter(|&b| swing(f, b)));
        } else if swing(f, e) {
            out.push(e);
        } else if !matches!(role(f, e), Role::Pass | Role::Cover) {
            break;
        }
    }
    out
}

/// Whether event `e` moves the event camera over some time.
fn swing(f: &Flowchart, e: u16) -> bool {
    let EventKind::Action {
        actor,
        action,
        params,
        ..
    } = &f.events[e as usize].kind
    else {
        return false;
    };
    let actor = f.actor_of(*actor);
    actor.name == flow::EVENT_CAMERA
        && actor.actions[*action as usize] == flow::EVENT_MOVE_TO_TARGET_POS_CAMERA
        && params.iter().any(|(k, v)| {
            k == field::MOVE_TIME && matches!(v, Value::Int(t) if t.iter().any(|&t| t > 0))
        })
}

/// Whether the flow waits on event `e` to end before going on.
fn waited(f: &Flowchart, e: u16) -> bool {
    matches!(&f.events[e as usize].kind,
    EventKind::Action { params, .. } if params.iter().any(|(k, v)| {
        k == field::IS_WAIT_END && *v == Value::Bool(vec![true])
    }))
}

/// The fade-out that wraps `flag`, and where its fade-ins are looked for
/// from: the nearest fade-out before the flag, or else one right after it,
/// holding the black the scene used to end on.
fn wrap(f: &Flowchart, flag: u16) -> Option<(u16, u16)> {
    (fade_out(f, flag).map(|out| (out, flag))).or_else(|| hold(f, flag).map(|out| (out, out)))
}

/// A fade-out right after `flag`, past nothing but flags and steps: the
/// caller keeping the screen black while it sets the next moment up, as
/// after Zelda's last scene.
fn hold(f: &Flowchart, flag: u16) -> Option<u16> {
    (chain(f, flag).skip(1).take(BACK))
        .find(|&e| role(f, e) != Role::Pass)
        .filter(|&e| role(f, e) == Role::FadeOut)
}

/// The fade-out before `flag`: on its one way back, or as a branch of a fork
/// that way passes, before anything stops it.
fn fade_out(f: &Flowchart, flag: u16) -> Option<u16> {
    let mut at = flag;
    for _ in 0..BACK {
        let before = match f.links_to(at)[..] {
            [Link::Next(before)] => before,
            [Link::Branch(switch, _)]
                if matches!(f.events[switch as usize].kind, EventKind::Switch { .. }) =>
            {
                switch
            }
            _ => return None,
        };
        match role(f, before) {
            Role::FadeOut => return Some(before),
            Role::Stop => return None,
            _ => {}
        }
        if let EventKind::Join { .. } = f.events[before as usize].kind {
            let fork = fork_of(f, before)?;
            let EventKind::Fork { branches, .. } = &f.events[fork as usize].kind else {
                unreachable!()
            };
            let mut found = branches
                .iter()
                .filter_map(|&b| chain(f, b).find(|&e| role(f, e) == Role::FadeOut));
            if let Some(out) = found.next() {
                return Some(out);
            }
            at = fork;
        } else {
            at = before;
        }
    }
    None
}

/// The fork whose join is `join`.
fn fork_of(f: &Flowchart, join: u16) -> Option<u16> {
    (0u16..).zip(&f.events).find_map(|(i, e)| match e.kind {
        EventKind::Fork { join: j, .. } if j == join => Some(i),
        _ => None,
    })
}

/// The events from `e` along each one's `next`.
fn chain(f: &Flowchart, e: u16) -> impl Iterator<Item = u16> + '_ {
    std::iter::successors(Some(e), |&e| match f.events[e as usize].kind {
        EventKind::Action { next, .. } | EventKind::SubFlow { next, .. } => next,
        _ => None,
    })
    .take(ON)
}

/// What lies on from a wrapper's fade-out.
#[derive(Debug, Default, PartialEq)]
struct On {
    /// The fade-ins reached.
    ins: Vec<u16>,
    /// The covers passed.
    covered: Vec<u16>,
    /// Whether a way stopped, or went past [`ON`] events, before any
    /// fade-in.
    stopped: bool,
}

/// On from `from`, up to a fade-in, a stop or the end on every way.
fn on_from(f: &Flowchart, from: u16) -> On {
    let (mut on, mut seen) = (On::default(), Vec::new());
    let mut todo: Vec<_> = (after(&f.events[from as usize].kind).into_iter())
        .map(|e| (e, 1))
        .collect();
    while let Some((e, depth)) = todo.pop() {
        if depth > ON {
            on.stopped = true;
            continue;
        }
        if seen.contains(&e) {
            continue;
        }
        seen.push(e);
        match role(f, e) {
            Role::FadeIn => {
                on.ins.push(e);
                continue;
            }
            Role::Stop | Role::FadeOut => {
                on.stopped = true;
                continue;
            }
            Role::Cover => on.covered.push(e),
            Role::Pass => {}
        }
        todo.extend(
            after(&f.events[e as usize].kind)
                .into_iter()
                .map(|to| (to, depth + 1)),
        );
    }
    on
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::cutscenes;
    use crate::known::scene;
    use crate::settings::Skips;

    /// Every skip's rewrites, before and after the wrappers go.
    fn skipped(romfs: &Romfs, all: &Flows) -> (Rewrites, Rewrites) {
        let (before, _) = cutscenes::skip(romfs, all, &Skips::every()).unwrap();
        let mut after = before.clone();
        pass(romfs, all, &mut after).unwrap();
        (before, after)
    }

    fn chart(rewrites: &Rewrites, name: &str) -> Flowchart {
        Flowchart::parse(&rewrites[&flows::rel(name)])
            .unwrap()
            .unwrap()
    }

    /// Where `all`'s `flow` played `scene`.
    fn played(all: &Flows, flow: &str, scene: &str) -> Vec<u16> {
        let vanilla = &all.charts[flow];
        (0u16..)
            .zip(&vanilla.events)
            .filter(|(_, e)| transition(vanilla, &e.kind) == Some(scene))
            .map(|(i, _)| i)
            .collect()
    }

    /// What runs from `at` on that a wrapper can't hold: flags, steps,
    /// talks, grants.
    fn kept(f: &Flowchart, at: u16) -> BTreeSet<u16> {
        let (mut seen, mut todo) = (BTreeSet::new(), vec![at]);
        while let Some(e) = todo.pop() {
            if seen.insert(e) {
                todo.extend(after(&f.events[e as usize].kind));
            }
        }
        // A fork left with no branch is passed over with them.
        seen.retain(|&e| {
            let shape = matches!(
                f.events[e as usize].kind,
                EventKind::Fork { .. } | EventKind::Join { .. }
            );
            !shape && matches!(role(f, e), Role::Pass | Role::Stop)
        });
        seen
    }

    #[test]
    fn no_skipped_scene_keeps_its_wrapper_or_loses_anything_else() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let (before, after) = skipped(&romfs, &all);
        let mut unwrapped = BTreeSet::new();
        for rel in after.keys() {
            let Some(name) = flows::name_of(rel) else {
                continue;
            };
            let (old, new) = (chart(&before, name), chart(&after, name));
            for (at, scene) in (0u16..)
                .zip(&all.charts[name].events)
                .filter_map(|(i, e)| Some((i, transition(&all.charts[name], &e.kind)?)))
            {
                if !swapped(&new, at, scene) {
                    continue;
                }
                assert!(
                    !wrapped(&new, at),
                    "{name} #{at} ({scene}) is still wrapped"
                );
                assert_eq!(
                    kept(&old, at),
                    kept(&new, at),
                    "{name} #{at} ({scene}) lost more than its wrapper"
                );
                if wrapped(&old, at) {
                    unwrapped.insert(scene.to_owned());
                }
            }
        }
        // The others' fade-in is the gifts grant's, which the skip alone
        // doesn't add (`generate::tests::skips`).
        let expected = [
            scene::GORON_0020,
            scene::TIME_TEMPLE_0010,
            scene::TIME_TEMPLE_0020,
            scene::HRL_CASTLE_0060,
        ];
        for scene in expected {
            assert!(unwrapped.contains(scene.get()), "{scene} lost no wrapper");
        }
    }

    /// The Master Sword's discovery fades out before its scene and never
    /// back in: the scene did, as it ended. The fade-out goes, and Link is
    /// still set on his mark after it (#910).
    #[test]
    fn the_swords_discovery_loses_its_fade_out_and_keeps_links_mark() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let (before, after) = skipped(&romfs, &all);
        let (old, new) = (
            chart(&before, flow::DOOR_OF_TIME),
            chart(&after, flow::DOOR_OF_TIME),
        );
        let [at] = played(&all, flow::DOOR_OF_TIME, scene::TIME_TEMPLE_0020)[..] else {
            panic!("the discovery plays its scene other than once");
        };
        assert!(fade_out(&old, at).is_some() && on_from(&old, at).ins.is_empty());
        assert!(fade_out(&new, at).is_none(), "its fade-out stayed");
        // What ran after the flag still does: Link's warp onto his mark,
        // Navi's, the camera's reset.
        let on = on_from(&new, at);
        assert_eq!(on, on_from(&old, at));
        assert!(!on.covered.is_empty() && !on.stopped);
    }

    /// The owl's scene as Link first enters the field ended on the camera
    /// behind him, and the field swung it back there from the scene's last
    /// shot. With the scene skipped the swing only turned the camera away
    /// and back: it goes, and nothing else after the owl's flag does (#910).
    #[test]
    fn the_fields_first_entry_swings_no_camera() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let (before, after) = skipped(&romfs, &all);
        let (old, new) = (
            chart(&before, flow::GOTO_HYRULE_CASTLE),
            chart(&after, flow::GOTO_HYRULE_CASTLE),
        );
        let [at] = played(&all, flow::GOTO_HYRULE_CASTLE, scene::HRL_FIELD_0010)[..] else {
            panic!("the field plays the owl's scene other than once");
        };
        let gone = swings(&old, at);
        assert_eq!(gone.len(), 1, "{gone:?}");
        assert!(swings(&new, at).is_empty(), "the camera still swings");
        assert!(new.links_to(gone[0]).is_empty());
        let count = |f: &Flowchart| chain(f, at).count();
        assert_eq!(count(&old), count(&new), "more than the swing went");
    }

    #[test]
    fn darunia_meets_link_with_no_fade_warp_or_wait() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let (_, after) = skipped(&romfs, &all);
        let f = chart(&after, flow::GET_STONE_OF_FIRE);
        for at in played(&all, flow::GET_STONE_OF_FIRE, scene::GORON_0020) {
            assert!(
                fade_out(&f, at).is_none(),
                "the fade-out before #{at} stayed"
            );
            let on = on_from(&f, at);
            assert!(
                on.ins.is_empty() && on.covered.is_empty(),
                "a fade or cover after #{at} stayed"
            );
            // The fork that ran Link's stop beside the fade-out runs only the stop.
            for e in &f.events {
                if let EventKind::Fork { branches, .. } = &e.kind {
                    assert!(
                        branches.iter().all(|&b| role(&f, b) != Role::FadeOut),
                        "{}",
                        e.name
                    );
                }
            }
        }
    }
}

//! Fast Songs. Once a song's last note is in, the ocarina's flow replays it
//! beside Link's pose and the song's name, then waits a time per song for
//! the replay to end before the song does anything. The replay and the waits
//! go. The frogs run the same replay, with waits of their own.
//!
//! Two things beside the replay end only once it has played, so with none
//! Link would be stuck. The staff it's written on, a talk with no text, goes,
//! and the song's name comes up without it. Link's pose stays, and nothing
//! waits for it.

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Value};

use crate::flows::{self, Rewrites};
use crate::known::{ActorName, EntryName, FlowName, actor, entry, field, flow, scene};

const OCARINA: &FlowName = scene::SY_OCARINA;
/// The ocarina flow's entry that replays the song.
const REPLAY: &EntryName = entry::PLAY_AUTO;
const TUNE: (&ActorName, &EntryName) = (
    actor::GAME_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_PLAY_AUTO_FIXED_TUNE,
);
const POSE: (&ActorName, &EntryName) = (
    actor::PLAYER_EVENT,
    entry::EVENT_PLAYER_PLAY_OCARINA_SUCCESS,
);
/// Mutes the music before a warp song's wait.
const MUTE: &EntryName = entry::EVENT_SOUND_REQUEST_DUCKING;
const WAITS: [&EntryName; 2] = [entry::EVENT_WAIT, entry::EVENT_WAIT_FRAME_OR_SKIP];

pub(super) fn flow(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(OCARINA, |f| {
        no_tune(f)?;
        no_staff(f)?;
        no_pose_wait(f)?;
        no_waits(f)
    })?;
    rewrites.edit(flow::MINI_GAME_FROG_TENORS, no_waits)
}

/// Take the replay's tune, and the wait before it, out of what runs beside
/// Link's pose.
fn no_tune(f: &mut Flowchart) -> Result<()> {
    let tunes: BTreeSet<u16> = flows::running(f, TUNE).into_iter().collect();
    let fork = f.entry(REPLAY).and_then(|e| e.main);
    let fork = fork.with_context(|| format!("no {REPLAY}"))? as usize;
    let mut kind = f.events[fork].kind.clone();
    let EventKind::Fork { branches, .. } = &mut kind else {
        bail!("{REPLAY} doesn't start with a fork");
    };
    let all = branches.len();
    branches.retain(|&b| flows::runs_itself(f, Some(b)).is_disjoint(&tunes));
    ensure!(branches.len() + 1 == all, "{REPLAY} plays no one tune");
    f.events[fork].kind = kind;
    Ok(())
}

/// The one of `found` the replay runs, `what` naming several of them.
fn in_replay(f: &Flowchart, mut found: Vec<u16>, what: &str) -> Result<u16> {
    let replay = flows::runs_itself(f, f.entry(REPLAY).and_then(|e| e.main));
    found.retain(|e| replay.contains(e));
    flows::one(f, found, format_args!("{what} in the replay"))
}

/// Link's pose in the replay.
fn pose(f: &Flowchart) -> Result<u16> {
    in_replay(f, flows::running(f, POSE), "poses")
}

/// The staff the replay is written on.
fn staff(f: &Flowchart) -> Result<u16> {
    in_replay(f, flows::talking(f, str::is_empty), "staffs")
}

/// Step over the staff, to the song's name.
fn no_staff(f: &mut Flowchart) -> Result<()> {
    let staff = staff(f)?;
    flows::step_over(f, staff)
}

/// Have nothing wait for Link's pose.
fn no_pose_wait(f: &mut Flowchart) -> Result<()> {
    let pose = pose(f)?;
    let params = flows::params_mut(&mut f.events[pose as usize].kind);
    flows::set(params, field::IS_WAIT_END, Value::Bool(vec![false]))
}

/// Step over the waits that follow each call to the replay.
fn no_waits(f: &mut Flowchart) -> Result<()> {
    let waits = waits(f);
    ensure!(!waits.is_empty(), "{} never waits for {REPLAY}", f.name);
    waits.into_iter().try_for_each(|w| flows::step_over(f, w))
}

/// The first wait on each path from a call to the replay, through questions
/// and [`MUTE`] alone.
fn waits(f: &Flowchart) -> BTreeSet<u16> {
    let replays = |e: &EventKind| {
        matches!(e, EventKind::SubFlow { flowchart, entry_point, .. }
            if entry_point == REPLAY.get() && flows::callee(&f.name, flowchart) == OCARINA.get())
    };
    let mut todo: Vec<u16> = (f.matching(replays).into_iter())
        .flat_map(|call| f.events[call as usize].kind.after())
        .collect();
    let (mut seen, mut waits) = (BTreeSet::new(), BTreeSet::new());
    while let Some(e) = todo.pop() {
        if !seen.insert(e) {
            continue;
        }
        let kind = &f.events[e as usize].kind;
        match kind {
            EventKind::Action { actor, action, .. } => {
                let runs = &f.actor_of(*actor).actions[*action as usize];
                if WAITS.iter().any(|w| runs == w.get()) {
                    waits.insert(e);
                } else if runs == MUTE.get() {
                    todo.extend(kind.after());
                }
            }
            EventKind::Switch { .. } => todo.extend(kind.after()),
            _ => {}
        }
    }
    waits
}

#[cfg(test)]
mod tests {
    use ounce_romfs::Romfs;

    use super::super::tests::{on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::settings::Setting;

    /// The songs, Zelda's Lullaby to the Scarecrow's.
    const SONGS: std::ops::Range<u32> = 0..13;
    const SONG: &EntryName = entry::EVENT_QUERY_MELODY_TYPE_FOR_NORMAL;

    /// Every way Link plays a song by himself.
    const PLAYED: [&EntryName; 4] = [
        entry::PLAY_OCARINA_FREE,
        entry::PLAY_OCARINA_SEQUENCE,
        entry::PLAY_OCARINA_SEQUENCE_NPC_BEGINNING_TALK,
        entry::PLAY_OCARINA_SEQUENCE_NPC_BEGINNING_TALK_NOT_CREATE_SENSOR,
    ];

    /// What `flow` runs from `entry` when Link plays `song`, asked for at a
    /// spot or not, where Pierre can come or not.
    fn ran(flow: &Flowchart, entry: &str, song: u32, asked: bool, pierre: bool) -> Vec<u16> {
        let mut walk = Walk::new(flow);
        walk.answers = vec![
            (SONG.get(), song),
            (
                entry::EVENT_QUERY_IS_RECOMMENDED_MELODY.get(),
                EventKind::answer(asked),
            ),
            (
                entry::EVENT_QUERY_CHECK_CONTACT_AREA_CAN_CALL_PIERRE.get(),
                pierre.into(),
            ),
        ];
        walk.run(entry);
        walk.ran
    }

    /// Whether event `e` only holds a song back: the tune, the staff it's
    /// written on, or a wait longer than Navi's flight to her place beside
    /// the ocarina.
    fn holds(flow: &Flowchart, e: u16) -> bool {
        let EventKind::Action {
            actor,
            action,
            params,
            ..
        } = &flow.events[e as usize].kind
        else {
            return false;
        };
        let runs = &flow.actor_of(*actor).actions[*action as usize];
        runs == TUNE.1.get()
            || e == staff(flow).unwrap()
            || WAITS.iter().any(|w| runs == w.get())
                && flows::int(params, field::FRAMES).is_some_and(|n| n > 20)
    }

    fn both(romfs: &Romfs, name: &FlowName) -> (Flowchart, Flowchart) {
        let was = Rewrites::new(romfs).flow(name).unwrap();
        (was, written(romfs, &on(&[Setting::FastSongs]), name))
    }

    #[test]
    fn a_song_does_all_it_did_with_no_replay_and_no_wait() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (was, now) = both(&romfs, OCARINA);
        for entry in PLAYED {
            for song in SONGS {
                for (asked, pierre) in [(false, false), (false, true), (true, false)] {
                    let old = ran(&was, entry, song, asked, pierre);
                    let new = ran(&now, entry, song, asked, pierre);
                    let held = old.iter().filter(|&&e| holds(&was, e)).count();
                    let rest: Vec<u16> = old.into_iter().filter(|&e| !holds(&was, e)).collect();
                    assert!(held >= 2, "{entry} with song {song} waited for nothing");
                    assert_eq!(new, rest, "{entry} with song {song}");
                }
            }
        }
    }

    #[test]
    fn nothing_waits_for_the_pose() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (was, now) = both(&romfs, OCARINA);
        let pose = pose(&was).unwrap();
        let held = |f| flows::held_at(f, pose, field::IS_WAIT_END).cloned();
        assert_eq!(held(&was), Some(Value::Bool(vec![true])));
        assert_eq!(held(&now), Some(Value::Bool(vec![false])));
    }

    #[test]
    fn a_lesson_plays_as_it_did() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (was, now) = both(&romfs, OCARINA);
        for entry in [
            entry::LEARNING_OCARINA_PLAY_EXAMPLE,
            entry::LEARNING_OCARINA_FOLLOW_EXAMPLE,
            entry::LEARNING_OCARINA_PLAY_AUTO,
            entry::LEARNING_OCARINA_PLAY_AUTO_FOR_SEEK,
        ] {
            for song in SONGS {
                let old = ran(&was, entry, song, false, false);
                assert_eq!(ran(&now, entry, song, false, false), old, "{entry} {song}");
            }
        }
    }

    #[test]
    fn the_frogs_answer_a_song_with_no_wait() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (was, now) = both(&romfs, flow::MINI_GAME_FROG_TENORS);
        let held = waits(&was);
        assert_eq!(held.len(), 2);
        assert!(held.iter().all(|&w| now.links_to(w).is_empty()));
        assert!(waits(&now).is_empty());
    }
}

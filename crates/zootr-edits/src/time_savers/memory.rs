//! One round of Skull Kid's memory game. A session is three rounds, each a
//! note longer: a round won asks whether it had all the session's notes, and
//! if not plays the next. Its "no" goes where its "yes" does, so the first
//! round won wins the session.
//!
//! A won session asks how many notes it had: 5 gives a Blue Rupee and moves
//! on to 6, 6 a Red Rupee and moves on to 8, and 8 asks whether the heart
//! piece is given yet. The 5-note win goes where the 8-note one does: its
//! rally count back to one, then the heart piece, or a Blue Rupee once it's
//! given. The notes stay at 5, so every later session is the short one.
//!
//! The staff counts the rounds over a GameData total of 3, so each session
//! starts by setting it to 1.

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart, Value};

use super::valued;
use crate::flows::{self, EQUAL, GAME_DATA, IS_INT, LESS, Model, Rewrites};
use crate::known::{ActorName, EntryName, FlagName, actor, entry, field, flag};

/// Whether the round just won had all the notes of its session.
const ALL_NOTES: (&ActorName, &EntryName) = (
    actor::GAME_SYSTEM_ACTOR,
    entry::EVENT_QUERY_IS_PLAYED_CURRENT_GRADE_SOUND_NUM_FOR_SESSION,
);
const SET_INT: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_TRIGGER_SET_GAME_DATA_INT,
);
/// The rounds of a session, as the staff counts them: 1/3.
const ROUNDS: &FlagName = flag::MINIGAME_SKULL_KID_SESSION_MAX_RALLY_COUNT;
/// The notes of the second session and the last.
const SECOND: i32 = 6;
const LAST: i32 = 8;

pub(super) fn flow(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(actor::NPC_SKULL_KID_CHILD_02, one_round)
}

fn one_round(f: &mut Flowchart) -> Result<()> {
    let notes = flag::MINIGAME_SKULL_KID_SESSION_CURRENT_GRADE_SOUND_NUM_FOR_SESSION;
    let last = valued(f, IS_INT, notes, LAST);
    let last = flows::one(f, last, "questions on the last session")?;
    let win = f.case(last, EQUAL)?;
    let mut firsts = valued(f, IS_INT, notes, SECOND);
    firsts.retain(|&q| f.case(q, EQUAL).is_ok_and(|to| to == last));
    let first = flows::one(f, firsts, "questions on which session was won")?;
    f.reroute(first, LESS, win)?;
    let all = flows::only(f, ALL_NOTES)?;
    let won = f.case(all, EventKind::YES)?;
    f.reroute(all, EventKind::NO, won)?;
    let start = f.entry(entry::SESSION_START).and_then(|e| e.main);
    let sets = [
        (GAME_DATA, flows::string(ROUNDS)),
        (field::VALUE, Value::Int(vec![1])),
    ];
    let one = Model::first(f, SET_INT)?.push(f, sets, start)?;
    f.set_start(entry::SESSION_START, Some(one))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{dealt, fake, on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::known::{ItemName, item};
    use crate::settings::Setting;

    /// What each of `wins` won sessions gives, of `items`. A session is won
    /// on its first round, which had `all` its notes or fewer.
    fn won(flow: &Flowchart, all: u32, wins: usize, items: &[&ItemName]) -> Vec<Vec<ItemName>> {
        let mut walk = Walk::new(flow);
        walk.answers.push((ALL_NOTES.1.get(), all));
        let notes = flag::MINIGAME_SKULL_KID_SESSION_CURRENT_GRADE_SOUND_NUM_FOR_SESSION;
        walk.ints.insert(notes.get().into(), 5);
        // No to "play again?": the next session is the next walk's.
        walk.answers
            .push((entry::EVENT_QUERY_TALK_CHOICE2.get(), EventKind::NO));
        (0..wins)
            .map(|_| {
                walk.ran.clear();
                walk.run(entry::SESSION_START);
                let given = items.iter().filter(|i| !walk.given(i).is_empty());
                given.map(|i| **i).collect()
            })
            .collect()
    }

    #[test]
    fn the_first_round_won_gives_the_heart_piece_and_repeats_a_blue_rupee() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (heart, blue, red) = (
            item::OBJ_HEART_PIECE,
            item::OBJ_RUPEE_BLUE,
            item::OBJ_RUPEE_RED,
        );
        let items = [heart, blue, red];
        let name = actor::NPC_SKULL_KID_CHILD_02;
        let flow = written(&romfs, &on(&[Setting::MemoryGameOneRound]), name);
        assert_eq!(won(&flow, EventKind::NO, 2, &items), [[heart], [blue]]);
        let mut walk = Walk::new(&flow);
        walk.run(entry::SESSION_START);
        assert_eq!(walk.ints[ROUNDS.get()], 1, "the staff counts to 3");
        let vanilla = flows::timeline(&romfs, name).unwrap();
        assert_eq!(
            won(&vanilla, EventKind::YES, 3, &items),
            [[blue], [red], [heart]]
        );
        let flow = dealt(
            &romfs,
            &on(&[Setting::MemoryGameOneRound]),
            "Skull Kid's Memory Game",
        );
        assert_eq!(won(&flow, EventKind::NO, 1, &[&fake()]), [[fake()]]);
    }
}

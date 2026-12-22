//! One round of Skull Kid's memory game. A won session asks how many notes
//! it had: 5 gives a Blue Rupee and moves on to 6, 6 a Red Rupee and moves
//! on to 8, and 8 asks whether the heart piece is given yet. The 5-note
//! win goes where the 8-note one does: its rally count back to one, then
//! the heart piece, or a Blue Rupee once it's given. The notes stay at 5,
//! so every later session is the short one.

use anyhow::{Result, bail};
use ounce_formats::{EventKind, Flowchart, Link};
use ounce_romfs::Romfs;

use super::{EQUAL, LESS, case, valued};
use crate::flows::{self, IS_INT, Rewrites};
use crate::known::{actor, flag};

/// The notes of the second session and the last.
const SECOND: i32 = 6;
const LAST: i32 = 8;

pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, actor::NPC_SKULL_KID_CHILD_02, one_round)
}

fn one_round(f: &mut Flowchart) -> Result<()> {
    let notes = flag::MINIGAME_SKULL_KID_SESSION_CURRENT_GRADE_SOUND_NUM_FOR_SESSION;
    let [last] = valued(f, IS_INT, notes, LAST)[..] else {
        bail!("{} doesn't ask once for the last session", f.name);
    };
    let win = case(f, last, EQUAL)?;
    let firsts: Vec<u16> = (valued(f, IS_INT, notes, SECOND).into_iter())
        .filter(|&q| case(f, q, EQUAL).is_ok_and(|to| to == last))
        .collect();
    let [first] = firsts[..] else {
        bail!(
            "{} asks which session was won {} times",
            f.name,
            firsts.len()
        );
    };
    let n = match &f.events[first as usize].kind {
        EventKind::Switch { cases, .. } => cases.iter().position(|c| c.0 == LESS),
        _ => None,
    };
    let Some(n) = n else {
        bail!("{} event {first} has no case for fewer notes", f.name);
    };
    f.link(Link::Branch(first, n), Some(win))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{FAKE, dealt, on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::known::{actor, flow};
    use crate::settings::Setting;

    /// What each of `wins` won sessions gives, of `items`.
    fn won(flow: &Flowchart, wins: usize, items: &[&str]) -> Vec<Vec<String>> {
        let mut walk = Walk::new(flow);
        let notes = flag::MINIGAME_SKULL_KID_SESSION_CURRENT_GRADE_SOUND_NUM_FOR_SESSION;
        walk.ints.insert(notes.get().into(), 5);
        // No to "play again?": the next session is the next walk's.
        walk.answers.push((flow::EVENT_QUERY_TALK_CHOICE2.get(), 1));
        (0..wins)
            .map(|_| {
                walk.ran.clear();
                walk.run(flow::SESSION_START);
                let given = items.iter().filter(|i| !walk.given(i).is_empty());
                given.map(|i| (*i).to_owned()).collect()
            })
            .collect()
    }

    #[test]
    fn the_first_session_won_gives_the_heart_piece_and_repeats_a_blue_rupee() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (heart, blue, red) = (
            actor::OBJ_HEART_PIECE.get(),
            actor::OBJ_RUPEE_BLUE.get(),
            actor::OBJ_RUPEE_RED.get(),
        );
        let items = [heart, blue, red];
        let name = actor::NPC_SKULL_KID_CHILD_02;
        let flow = written(&romfs, &on(&[Setting::MemoryGameOneRound]), name);
        assert_eq!(won(&flow, 2, &items), [[heart], [blue]]);
        let vanilla = flows::timeline(&romfs, name).unwrap();
        assert_eq!(won(&vanilla, 3, &items), [[blue], [red], [heart]]);
        let flow = dealt(
            &romfs,
            &on(&[Setting::MemoryGameOneRound]),
            "Skull Kid's Memory Game",
        );
        assert_eq!(won(&flow, 1, &[FAKE]), [[FAKE]]);
    }
}

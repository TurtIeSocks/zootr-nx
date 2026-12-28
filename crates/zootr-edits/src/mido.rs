//! Mido's Kokiri Sword hint at any point of the story. The line it takes
//! over is said once, before he asks for a sword and shield, and never where
//! a seed starts past that. So each of his other talks says a line of ours
//! too, right after he greets Link.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use anyhow::{Result, ensure};
use ounce_formats::{EventKind, Flowchart, Link};

use crate::flows::{Model, Rewrites, string};
use crate::known::{ActorName, EntryName, actor, entry, field, flag};
use crate::text::{Copies, CopyLine, Says};

/// The line his other talks say, which the hint fills in.
pub const HINT: &str = "Rando_SwordHint";
/// The line it copies, for his voice in it.
const SOURCE: &str = "Talk_08";

const MIDO: &ActorName = actor::NPC_KOKIRI_MIDO_CHILD;
const TALK: (&ActorName, &EntryName) = (MIDO, entry::EVENT_TALK);

/// His message file.
static TEXT: LazyLock<String> = LazyLock::new(|| format!("EventFlowMsg/{MIDO}"));

/// His talks, in the story's order: while he blocks the way, once Link is let
/// by, once the forest's stone is Link's, and past Hyrule Castle.
const TALKS: [&EntryName; 4] = [
    entry::TALK,
    entry::MEET_DEKU_TREE_IS_AFTER_STEP02_EXP_TALK,
    flag::GET_STONE_OF_FOREST_COMPLETE_MIDO_TALK_END.entry(),
    entry::DOOR_OF_TIME_IS_AFTER_STEP01_EXP_TALK,
];

/// Each of his talks names the sword's place. Only for a seed with an answer:
/// the line says nothing of its own.
pub fn ask(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(MIDO.flow(), tell)
}

fn tell(f: &mut Flowchart) -> Result<()> {
    let says = Model::first(f, TALK)?;
    let mut greetings = BTreeSet::new();
    for talk in TALKS {
        let found = greeted(f, f.start(talk)?);
        ensure!(!found.is_empty(), "Mido never greets Link in {talk}");
        greetings.extend(found);
    }
    for at in greetings {
        let id = string(&format!("{}:{HINT}", *TEXT));
        let hint = says.push(f, [(field::MESSAGE_ID, id)], f.next(at))?;
        f.link(Link::Next(at), Some(hint))?;
    }
    Ok(())
}

/// The first call on each way on from `start`, which turns him to Link. The
/// way to the game's own line for the hint forks before its call, so it has
/// none.
fn greeted(f: &Flowchart, start: u16) -> BTreeSet<u16> {
    let (mut found, mut todo) = (BTreeSet::new(), vec![start]);
    while let Some(at) = todo.pop() {
        match &f.events[at as usize].kind {
            EventKind::SubFlow { .. } => {
                found.insert(at);
            }
            EventKind::Fork { .. } => {}
            kind => todo.extend(kind.after()),
        }
    }
    found
}

/// The line, for the hint to take over.
pub fn captions() -> Copies<'static> {
    Copies {
        file: &TEXT,
        new: vec![CopyLine {
            label: HINT.into(),
            sources: vec![SOURCE.into()],
            says: Says::Source,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows;
    use crate::game::dev_dump;

    /// Whichever way a talk goes, it says the hint before anything else he
    /// says: our line, or the game's own that the hint takes over.
    #[test]
    fn every_talk_opens_with_the_hint() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        ask(&mut rewrites).unwrap();
        let f = rewrites.flow(MIDO.flow().get()).unwrap();
        let hints = |line: &str| {
            let id = format!("{}:{line}", *TEXT);
            flows::talking(&f, |says| says == id)
        };
        let (ours, own) = (hints(HINT), hints("Talk_00"));
        assert_eq!(ours.len(), 7);
        let told: BTreeSet<u16> = ours.into_iter().chain(own).collect();
        let talks: BTreeSet<u16> = flows::talking(&f, |_| true).into_iter().collect();
        for talk in TALKS {
            let (mut seen, mut todo) = (BTreeSet::new(), vec![f.start(talk).unwrap()]);
            while let Some(at) = todo.pop() {
                if told.contains(&at) || !seen.insert(at) {
                    continue;
                }
                assert!(!talks.contains(&at), "{talk} says #{at} with no hint");
                todo.extend(f.events[at as usize].kind.after());
            }
        }
    }
}

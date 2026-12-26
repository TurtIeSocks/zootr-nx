//! The boss quests' fight steps, once Link can leave a boss alive (boss
//! entrances spec). The game marks them as it marks a minigame: while the
//! quest stands on one, the game doesn't save. Every load reads the step again.
//!
//! Vanilla never shows it, since Link can't leave a boss alive. [`leavable`]
//! says what lets him, and a shuffled boss door also takes him to another
//! boss with his own quest at the hall before its door. The game then
//! stopped saving at the next load, wherever he stood, until that boss was
//! beaten (live, 2026-12-17, and #1816 with Return to Start). So the steps
//! lose the mark. What guards the fight itself is the boss door's shutter,
//! which [`super::leave`] ends at a shuffled door.
//!
//! The minibosses' steps and the Shadow Temple ship's lose it too. Meg and
//! the ship start over whenever Link comes back, and an edit has Dark Link
//! and Big Octo do so (`left_alive`).

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::ModBuilder;

use crate::known::{FlowName, Name, field, flow};
use crate::rsdb;
use crate::settings::{NewGame, Setting};
use crate::steps::{self, CHALLENGES};

use super::Shuffle;

/// The eight dungeon bosses' quests.
const QUESTS: [&FlowName; 8] = [
    flow::GET_STONE_OF_FOREST,
    flow::GET_STONE_OF_FIRE,
    flow::GET_STONE_OF_WATER,
    flow::SAGE_OF_FOREST,
    flow::SAGE_OF_FIRE,
    flow::SAGE_OF_WATER,
    flow::SAGE_OF_SHADOW,
    flow::SAGE_OF_SPIRIT,
];

/// The safety setting a step names in its quest's place, empty for none.
const SETTING: &Name = field::REPLACE_GAME_SAFETY_SETTING;

/// Whether Link can leave a boss alive: Return to Start, a Try Again that
/// keeps his progress and a shuffled boss door are each a way out of a live
/// boss fight.
pub fn leavable(new_game: &NewGame) -> bool {
    new_game.returns() || new_game.on.has(Setting::KeepProgress) || Shuffle::of(new_game).bosses
}

/// The quest table with no fight's step marked, when `new_game` lets Link
/// leave a boss alive.
pub fn write(builder: &mut ModBuilder, new_game: &NewGame) -> Result<()> {
    if !leavable(new_game) {
        return Ok(());
    }
    let rel = rsdb::path(CHALLENGES);
    let mut doc = BymlDoc::parse(&builder.read(&rel)?)?;
    unmark(&mut doc.root)?;
    builder.write(&rel, &doc.to_binary())
}

fn unmark(table: &mut Byml) -> Result<()> {
    for quest in QUESTS {
        let mut found = false;
        for step in steps::of(table, quest)? {
            let step = step.as_mut_map()?;
            if marked(step)? {
                step.insert(field::IS_MINI_GAME.get().into(), Byml::Bool(false));
                step.insert(SETTING.get().into(), Byml::String("".into()));
                found = true;
            }
        }
        ensure!(found, "{quest} marks no step at its boss");
    }
    Ok(())
}

/// Whether `step` is marked as a minigame.
fn marked(step: &BymlMap) -> Result<bool> {
    let marked = step.get(field::IS_MINI_GAME.get());
    let marked = marked.context("a step doesn't say if it's a minigame")?;
    Ok(marked.as_bool()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Words;

    /// How many steps each quest marks.
    fn marks(table: &mut Byml) -> Vec<usize> {
        let count = |quest: &FlowName| {
            let steps = steps::of(table, quest).unwrap().iter();
            let marked = |s: &&Byml| super::marked(s.as_map().unwrap()).unwrap();
            steps.filter(marked).count()
        };
        QUESTS.map(count).into()
    }

    #[test]
    fn no_fight_stops_the_saving() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = rsdb::path(CHALLENGES);
        let mut doc = BymlDoc::parse(&romfs.read(&rel).unwrap()).unwrap();
        assert_eq!(marks(&mut doc.root), [3, 2, 3, 4, 2, 4, 4, 4]);
        unmark(&mut doc.root).unwrap();
        assert_eq!(marks(&mut doc.root), [0; 8]);
    }

    /// Return to Start and a Try Again that keeps his progress leave a boss
    /// behind as a shuffled door does (#1816).
    #[test]
    fn the_steps_lose_the_mark_wherever_link_can_leave_a_boss_alive() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-boss-steps");
        let writes = |on: &[Setting]| {
            let new_game = NewGame {
                on: Words::of(on.iter().copied()),
                ..NewGame::default()
            };
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            write(&mut builder, &new_game).unwrap();
            !builder.written().is_empty()
        };
        assert!(!writes(&[]));
        assert!(writes(&[Setting::ReturnToStart]));
        assert!(writes(&[Setting::KeepProgress]));
    }
}

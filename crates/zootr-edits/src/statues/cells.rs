//! The carpenters' cells open only for someone to free. Each door asks its
//! carpenter's soul, and the last one the Gerudo's too: one of them hands
//! Link the card as he frees it, and comes only that once.

use anyhow::{Context, Result};

use super::waits;
use crate::carpenters::start::LEFT;
use crate::carpenters::{CELLS, Cell};
use crate::flows::{self, GAME_DATA, IS_BOOL, IS_EXP, Model, Rewrites, string};
use crate::gamedata::Op;
use crate::known::ours::name;
use crate::known::{EntryName, ItemName, flow};
use crate::settings::NewGame;
use crate::{living, shows};
use ounce_formats::murmur3;

/// Where each cell's door starts to open, in [`CELLS`]' order.
const DOORS: [&EntryName; CELLS.len()] = [
    flow::GERUDO_FORTRESS_OPEN_DOOR_CHAIN_LOCK_NPC_HYLIA_013.entry(),
    flow::GERUDO_FORTRESS_OPEN_DOOR_CHAIN_LOCK_NPC_HYLIA_014.entry(),
    flow::GERUDO_FORTRESS_OPEN_DOOR_CHAIN_LOCK_NPC_HYLIA_015.entry(),
    flow::GERUDO_FORTRESS_OPEN_DOOR_CHAIN_LOCK_NPC_HYLIA_016.entry(),
];

/// The BoolExp `cell`'s door opens on.
fn opens(cell: &Cell) -> String {
    format!("Rando_SoulCell_{}", cell.n)
}

fn soul(cell: &Cell) -> Result<&'static ItemName> {
    let his = living::SOULS.iter().find(|s| s.word == cell.soul);
    Ok(his.context("a carpenter with no soul")?.actor)
}

pub fn exps(new_game: &NewGame) -> Result<Vec<(String, Vec<Op>)>> {
    if !waits(new_game, name::SOUL_GERUDO) {
        return Ok(Vec::new());
    }
    (CELLS.iter())
        .map(|cell| {
            let more = vec![Op::IntAbove(murmur3(LEFT), 1)];
            let card = shows::or(more, shows::owned(name::SOUL_GERUDO.get()));
            let program = shows::and(shows::owned(soul(cell)?.get()), card);
            Ok((opens(cell), program))
        })
        .collect()
}

/// Have each door ask before anything: with no one to free it stays shut,
/// and the key stays Link's.
pub fn doors(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if !waits(new_game, name::SOUL_GERUDO) {
        return Ok(());
    }
    // The shutter's flow asks nothing of the save.
    let asking = flows::timeline(rewrites.romfs(), flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER)?;
    let asks = Model::first(&asking, IS_BOOL)?.asking(IS_EXP);
    rewrites.edit(flow::COMMON_DUNGEON_OPEN_DOOR_CHAIN_LOCK_MOVE, |f| {
        let end = flows::ending(f).context("no quiet end")?;
        for (cell, door) in CELLS.iter().zip(DOORS) {
            let main = f.start(door)?;
            let ask = asks.ask(f, [(GAME_DATA, string(&opens(cell)))], main, end)?;
            f.set_start(door, Some(ask))?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::settings::Words;
    use ounce_formats::EventKind;

    #[test]
    fn each_door_asks_for_its_own_carpenter_and_else_does_nothing() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of(zootr_ids::npcs::SETTINGS),
            ..Default::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        doors(&mut rewrites, &new_game).unwrap();
        let name = flow::COMMON_DUNGEON_OPEN_DOOR_CHAIN_LOCK_MOVE;
        let was = flows::load(&romfs, name).unwrap().unwrap();
        let now = rewrites.flow(name.get()).unwrap();
        for (cell, door) in CELLS.iter().zip(DOORS) {
            // The entry and the cell name the same man.
            assert!(
                door.get()
                    .ends_with(cell.carpenter.get().trim_end_matches("_Adult"))
            );
            let ask = now.start(door).unwrap();
            let on = flows::running_on(&now, IS_EXP, GAME_DATA, &opens(cell));
            assert_eq!(on, [ask]);
            let open = was.start(door).unwrap();
            assert_eq!(now.case(ask, EventKind::YES).unwrap(), open);
            assert_eq!(now.next(now.case(ask, EventKind::NO).unwrap()), None);
        }
        let exps = exps(&new_game).unwrap();
        let gerudo = shows::owned(name::SOUL_GERUDO.get());
        for ((_, program), cell) in exps.iter().zip(&CELLS) {
            let his = shows::owned(soul(cell).unwrap().get());
            assert!(program.starts_with(&his));
            assert!(program.windows(gerudo.len()).any(|w| w == gerudo));
        }
        assert_eq!(exps.len(), CELLS.len());
    }
}

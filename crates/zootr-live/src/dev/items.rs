//! The dev panel's Items tab: the save editor's grid, filled from the
//! running game's GameData, a click written to the game at once.

use std::collections::HashMap;

use anyhow::{Result, ensure};

use ounce_formats::murmur3;

use zootr_edits::carpenters::{CARD, CLEARED, guards};
use zootr_edits::inventory::{Intent, Inventory, Move};
use zootr_game::known::ItemName;
use zootr_ids::pouch::Pouch;
use zootr_ids::steps;
use zootr_services::save_editor::{self, ItemsView};

use super::give::Grant;
use super::{Dev, Request};
use crate::live::{self, Memory};

impl<M: Memory> Dev<M> {
    /// The grid as the game holds it now. `inv` is the grid with nothing
    /// loaded, which this fills.
    pub fn items(&self, inv: &Inventory, pouch: &Pouch) -> Result<ItemsView> {
        let (inv, texts) = self.loaded(inv)?;
        Ok(save_editor::grid(&inv, pouch, &texts))
    }

    /// Makes what a click on cell `at` changes, then reads the grid again:
    /// each tier Link comes to own or loses through the game's own give or
    /// take, so what follows from owning it follows, then the grid's writes
    /// for the rest (counts, `IsGet`, a bag's cap, the lift grade).
    pub fn click(
        &self,
        inv: &Inventory,
        pouch: &Pouch,
        at: usize,
        intent: Intent,
    ) -> Result<ItemsView> {
        let (loaded, texts) = self.loaded(inv)?;
        let edits = loaded.edits(pouch, &texts, at, intent)?;
        // Before the first move: a refusal changes nothing.
        ensure!(
            edits.iter().all(|e| e.index == 0),
            "the grid wrote an array element"
        );
        for change in loaded.moves(at, &edits) {
            match change {
                Move::Give(item) => {
                    self.grant(vec![Grant::Game(*item, false)], false)?;
                    if item == CARD {
                        self.card_follows()?;
                    }
                }
                Move::Take(item) => self.take_item(item)?,
            }
        }
        for edit in edits {
            live::set(self.game(), self.global(), edit.hash, &edit.value)?;
        }
        self.items(inv, pouch)
    }

    /// Take one of `item` from Link with the game's own take, and wait for
    /// its event to end.
    pub fn take_item(&self, item: &ItemName) -> Result<()> {
        self.ask_run(&Request::Take(item.to_string()))?;
        self.settle()
    }

    /// What the fortress's own get of the card brings beside it, for a card
    /// the grid gives: the guards' quest moved on while they're still on
    /// watch, and the Haunted Wasteland's gate open. A take leaves both.
    fn card_follows(&self) -> Result<()> {
        let saved = self.value(&steps::saved(guards::CHALLENGE))?;
        let at = u32::from_le_bytes(saved[..4].try_into()?);
        if CLEARED.still_before(at) {
            self.step(guards::CHALLENGE.get(), CLEARED.name())?;
        }
        live::set(self.game(), self.global(), murmur3(guards::GATE), "true")
    }

    /// `inv` filled from the game's values, and its String64s by hash.
    fn loaded(&self, inv: &Inventory) -> Result<(Inventory, HashMap<u32, String>)> {
        let values = live::snapshot(self.game(), self.global())?;
        let words = live::words(&values);
        let mut inv = inv.clone();
        inv.load(|h| words.get(&h).copied());
        Ok((inv, live::texts(&values)))
    }
}

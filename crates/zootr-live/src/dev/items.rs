//! The dev panel's Items tab: the save editor's grid, filled from the
//! running game's GameData, a click written to the game at once.

use std::collections::HashMap;

use anyhow::{Result, ensure};

use crate::inventory::{Intent, Inventory, Pouch};
use crate::save_editor::{self, ItemsView};

use super::Dev;
use crate::live::{self, Memory};

impl<M: Memory> Dev<M> {
    /// The grid as the game holds it now. `inv` is the grid with nothing
    /// loaded, which this fills.
    pub fn items(&self, inv: &Inventory, pouch: &Pouch) -> Result<ItemsView> {
        let (inv, texts) = self.loaded(inv)?;
        Ok(save_editor::grid(&inv, pouch, &texts))
    }

    /// Writes what a click on cell `at` changes, then reads the grid again.
    pub fn click(
        &self,
        inv: &Inventory,
        pouch: &Pouch,
        at: usize,
        intent: Intent,
    ) -> Result<ItemsView> {
        let (loaded, texts) = self.loaded(inv)?;
        for edit in loaded.edits(pouch, &texts, at, intent)? {
            ensure!(edit.index == 0, "the grid wrote an array element");
            live::set(self.game(), self.global(), edit.hash, &edit.value)?;
        }
        self.items(inv, pouch)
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

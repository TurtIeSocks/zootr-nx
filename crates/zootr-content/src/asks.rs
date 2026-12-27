//! The questions a door's level logic asks, copied from a graph of the
//! game's that asks them all.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};
use ounce_romfs::Romfs;

use crate::gamedata::got_flag;
use crate::graphs::logic;
use crate::known::{ItemName, Name, field, module};

/// A flag question's output, and an inverter's.
pub(crate) const BOOL: &str = "Bool";

/// A graph with a flag's question, an AND and an inverter.
pub(crate) struct Asks(File);

impl Asks {
    pub fn load(romfs: &Romfs) -> Result<Self> {
        let graph = romfs.read(&logic(module::OBJ_DOOR_SHOP_HIT_TARGET_F80F))?;
        File::parse(&graph).map(Self)
    }

    /// A copy in `f` of the question `class`.
    pub fn copy(&self, f: &mut File, class: &Name) -> Result<usize> {
        let at = (self.0.find(class)).with_context(|| format!("no {class} to copy"))?;
        f.copy_node(&self.0, at)
    }

    /// The question in `f` whether Link holds `item`. It answers [`BOOL`].
    pub fn held(&self, f: &mut File, item: &ItemName) -> Result<usize> {
        self.on(f, &got_flag(item))
    }

    /// The question in `f` whether the save's `flag` is on. It answers
    /// [`BOOL`].
    pub fn on(&self, f: &mut File, flag: &str) -> Result<usize> {
        let asked = self.copy(f, field::HOLD_GAME_DATA_GET_BOOL_SIMPLE)?;
        let flag = Value::String(flag.to_owned());
        f.set_input(asked, field::GAME_DATA_NAME_BOOL, &flag)?;
        Ok(asked)
    }

    /// The opposite in `f` of what node `of` says in `output`. It answers
    /// [`BOOL`].
    pub fn not(&self, f: &mut File, of: usize, output: &str) -> Result<usize> {
        let not = self.copy(f, field::OPERATE_INVERT_BOOL)?;
        f.link(not, BOOL, of, output)?;
        Ok(not)
    }
}

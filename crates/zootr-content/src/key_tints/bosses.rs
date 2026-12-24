//! Which boss key copies a seed makes, and Ganon's Castle's alone for its
//! goal to give.

use anyhow::{Context, Result};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::{BOSS_LOOK, copy, key_color, uncounted};
use crate::actors::Tables;
use crate::copies::AnswersTo;
use crate::dungeon::Dungeon;
use crate::keys::{BOSS, KeyPlace, boss_copy};
use crate::paint::Host;

/// Ganon's Castle's boss key copy alone, for its goal to give
/// (`goal_key`): its model and its pouch row, nothing else repainted.
pub fn write_castle(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let castle = KeyPlace::from(Dungeon::GanonsCastle);
    let tint = key_color(castle).context("no color for Ganon's Castle")?;
    let model = Host::read(romfs, &BOSS_LOOK)?.paint(builder, castle.number(), tint)?;
    copy(
        builder,
        tables,
        &ActorPack::load(romfs, BOSS)?,
        &boss_copy(Dungeon::GanonsCastle),
        &model,
        AnswersTo::Itself,
    )?;
    uncounted(tables, Bosses::Castle, false, false)
}

/// Which dungeons' boss key copies a seed makes: none, Ganon's Castle's
/// alone where only its goal gives it, or every one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bosses {
    None,
    Castle,
    All,
}

impl Bosses {
    /// Whether `dungeon`'s copy is made.
    pub fn has(self, dungeon: Dungeon) -> bool {
        dungeon.boss_key()
            && match self {
                Self::None => false,
                Self::Castle => dungeon == Dungeon::GanonsCastle,
                Self::All => true,
            }
    }
}

impl From<bool> for Bosses {
    fn from(all: bool) -> Self {
        match all {
            true => Self::All,
            false => Self::None,
        }
    }
}

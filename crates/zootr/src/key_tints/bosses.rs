//! Which boss key copies a seed makes, and Ganon's Castle's alone for its
//! goal to give.

use anyhow::{Context, Result};
use ounce_formats::{ActorPack, ModBuilder, Romfs};

use super::{BOSS_LOOK, Host, color, copy, dungeon, has_boss, uncounted};
use crate::keys::BOSS;
use crate::standins::Tables;

/// Ganon's Castle's boss key copy alone, for its goal to give
/// (`goal_key`): its model and its pouch row, nothing else repainted.
pub fn write_castle(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let n = crate::keys::castle();
    let tint = color(dungeon(n).name).context("no color for Ganon's Castle")?;
    let name = Host::read(romfs, &BOSS_LOOK)?.paint(builder, n, tint)?;
    copy(
        builder,
        tables,
        &ActorPack::load(romfs, BOSS)?,
        &name,
        &name,
        true,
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
    /// Whether dungeon `n`'s copy is made.
    pub fn has(self, n: usize) -> bool {
        has_boss(n)
            && match self {
                Self::None => false,
                Self::Castle => n == crate::keys::castle(),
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

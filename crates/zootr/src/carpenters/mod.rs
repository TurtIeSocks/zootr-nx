//! The carpenters quest in the Gerudo Fortress: four carpenters jailed in
//! four cells, each behind a thief who carries the key to his door. Beating
//! her and opening the door frees him, and the fourth freed plays the clear
//! event: the card, the guards standing down, the valley bridge.
//!
//! [`CELLS`] is the one table every part reads. A mode (`GerudoFortress`)
//! decides which cells start jailed; every other cell starts as
//! the vanilla rescue leaves it ([`start`]).
//!
//! - [`rescue`]: the carpenters take part in every quest step, so a jailed
//!   one is rescued at any step (issue #550).
//! - [`start`]: the new game's state for each freed cell.
//! - [`guards`]: the card stands the guards down however Link gets it.
//! - [`valley`]: the bridge and the valley follow the clear event.
//! - [`keys`]: the thieves' keys as checks, and as copies.
//! - `logic::carpenters`: what each cell's checks need.

use anyhow::Result;
use ounce_romfs::{ModBuilder, Romfs};

use crate::checks::Drop;
use crate::flows::Rewrites;

pub mod guards;
pub(crate) mod keys;
mod rescue;
pub(crate) mod start;
pub(crate) mod valley;

pub use crate::holders::carpenters::*;

/// The flow edits a seed makes once they're [`apart`]: the card stands the guards down, the
/// valley's talk follows the clear event, and the head carpenter's intro
/// never puts the guards back on watch. The intro's ask comes after the
/// valley's, which points his flow's every read of the quest elsewhere.
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites, drops: &DropMap) -> Result<()> {
    guards::stand_down(romfs, rewrites, drops)?;
    valley::flows(romfs, rewrites)?;
    guards::never_back(romfs, rewrites)
}

/// The files a seed writes once they're [`apart`], beside the flows and maps: the carpenters
/// in every quest step, and the valley's bridge, navmesh, schedule and map
/// picture.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    rescue::write(builder)?;
    valley::write(romfs, builder)
}

type DropMap = std::collections::HashMap<u64, Drop>;

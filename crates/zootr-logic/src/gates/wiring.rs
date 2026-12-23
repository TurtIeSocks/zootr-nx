//! The scene logic as the flag map reads it: every logic graph, and each
//! place a graph is placed with the placements its actor nodes name.

use anyhow::Result;
use ounce_romfs::Romfs;
pub use zootr_raw::wiring::{Placed, Wiring, path};

use super::World;

/// Every graph the levels place, and every copy of each.
pub fn wiring(romfs: &Romfs) -> Result<Wiring> {
    Ok(World::load(romfs)?.wiring())
}

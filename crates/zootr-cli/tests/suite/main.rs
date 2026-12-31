//! What only the whole of it can show, in one test binary, so its tests
//! share what they make. What one function decides is tested beside it.

mod ages;
mod archipelago;
mod benches;
mod cards;
mod clears;
mod copies;
mod cosmetics;
mod flags;
mod formats;
mod gates;
mod item_kinds;
mod keys;
mod ledger;
mod listed;
mod looks;
mod map;
mod memory;
mod merged;
mod mods;
mod names;
mod navi;
// It measures with `zootr-derive`, which a player's build leaves out.
#[cfg(feature = "developer")]
mod narrow;
mod pictures;
mod port;
mod report;
mod saves;
mod seeds;
mod stones;
mod sweep;
mod touch;
mod unshuffled;
mod vanilla;
mod ways;
mod worlds;
mod written;

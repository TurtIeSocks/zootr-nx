//! The library's upper layer: what reads or drives a running game, and
//! what is built on that (the navmesh, the room derive, the sweeps).

// Every module of the library at the name the code here already calls it
// by, so a file that moves up from the library needs no edit. `ap` and
// `map` are in both crates: the ones below re-export the library's.
#[allow(unused_imports)]
use zootr::*;
// The library's test macros, by their bare names.
#[cfg(test)]
#[macro_use]
extern crate zootr;

// The vendored FxHash the nav's grids and corner maps go by.
mod fx;

pub mod ap;
pub mod around;
pub mod derive;
pub mod dev;
pub mod find;
pub mod game_window;
pub mod gear;
pub mod live;
pub mod look;
pub mod map;
pub mod nav;
pub mod play;
pub mod recorder;
pub mod sweep;
pub mod target;
pub mod timeline;

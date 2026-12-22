//! What a map's files say of getting around it: its navmesh and routes, the
//! rooms and links derived from them, and the map's drawings. Nothing here
//! reads a running game: `zootr-live` does, on top of this.

// Every module of the library at the name the code here already calls it
// by. `map` is in both crates: the one below re-exports the library's.
#[allow(unused_imports)]
use zootr::*;
// The library's test macros, by their bare names.
#[cfg(test)]
#[macro_use]
extern crate zootr;

// The vendored FxHash the nav's grids and corner maps go by.
mod fx;

pub mod derive;
pub mod map;
pub mod nav;

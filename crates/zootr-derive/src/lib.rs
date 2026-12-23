//! What a map's files say of getting around it: its navmesh and routes, the
//! rooms and links derived from them, and the map's drawings. Nothing here
//! reads a running game: `zootr-live` does, on top of this.

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

// The vendored FxHash the nav's grids and corner maps go by.
mod fx;

pub mod derive;
pub mod map;
pub mod nav;

//! The library's upper layer: what reads or drives a running game, and
//! what is built on that (the sweeps, the recorder).

// Every module of the library at the name the code here already calls it
// by, so a file that moves up from the library needs no edit. `ap` is
// in both crates: the one below re-exports the library's.
#[allow(unused_imports)]
use zootr::*;
// The library's test macros, by their bare names.
#[cfg(test)]
#[macro_use]
extern crate zootr;
// An enum said in plain words, by its bare name.
#[macro_use(said)]
extern crate zootr_derive;

pub use zootr_derive::{derive, map};

pub mod ap;
pub mod around;
pub mod dev;
pub mod find;
pub mod game_window;
pub mod gear;
pub mod live;
pub mod look;
pub mod nav;
pub mod play;
pub mod recorder;
pub mod sweep;
pub mod target;
pub mod timeline;

//! What reads or drives a running game, and what is built on that (the
//! sweeps, the recorder).

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;
// An enum said in plain words, by its bare name.
#[macro_use(said)]
extern crate zootr_derive;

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
pub mod quick_report;
pub mod recorder;
pub mod sweep;
pub mod target;
mod time;
pub mod timeline;

//! The Archipelago client's upper half: its real game, read and written
//! through `dev` and `live`, and the bench that times it there. The rest is the
//! library's, at the same paths.

pub use zootr::ap::*;

pub mod bench_live;
pub mod live;

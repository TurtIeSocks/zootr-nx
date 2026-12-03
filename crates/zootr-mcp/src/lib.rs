//! The MCP server player agents drive the game through: the `zootr`
//! server's tools, the frame each runs in, the run, and the stream it
//! speaks over.

mod check;
mod end;
#[cfg(test)]
mod fake;
#[cfg(test)]
mod fake_world;
mod frame;
mod run;
mod said;
mod server;
mod slot;
mod start;
pub mod stream;
pub mod timings;
mod world;

pub use check::{Checked, check};
pub use end::{End, Finished};
pub use frame::{Play, Reach, Run, SENSE};
pub use said::{Clock, Kind, Said};
pub use server::Server;
pub use slot::Slot;
pub use start::{Question, Setup, Start};
pub use stream::{Ended, serve};
pub use world::{Times, World};

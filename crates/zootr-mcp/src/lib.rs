//! The MCP server player agents drive the game through: the `zootr`
//! server's tools, the frame each runs in, and the stream it speaks over.

mod check;
#[cfg(test)]
mod fake;
mod frame;
mod said;
mod server;
mod start;
pub mod stream;

pub use check::{Checked, check};
pub use frame::{Play, Reach, Run, SENSE};
pub use said::{Clock, Kind, Said};
pub use server::Server;
pub use start::{Question, Setup, Start};
pub use stream::{Ended, serve};

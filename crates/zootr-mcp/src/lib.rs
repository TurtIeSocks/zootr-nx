//! The MCP server player agents drive the game through: the `zootr`
//! server's tools, the frame each runs in, and the stream it speaks over.

#[cfg(test)]
mod fake;
mod frame;
mod said;
mod server;

pub use frame::{Play, Reach, Run, SENSE};
pub use said::{Kind, Said};
pub use server::Server;

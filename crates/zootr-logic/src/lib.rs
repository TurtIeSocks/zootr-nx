//! Logic: the parser, which reads the logic data under `data/` into plain
//! Rust values, and the [`engine`], which plays a world. What's between
//! them, a world built from the rules for a seed, is the library's (`zootr`).
//!
//! It knows no game names, no dump and no settings: a rule is an [`Expr`]
//! of words and a rule file is plain values, an `era` among them a word.
//! The files are built in by [`build.rs`](../build.rs) and read the same
//! from disk, each entry keeping its [`data::Origin`].

pub mod data;
pub mod engine;
pub mod files;
pub mod lang;

pub use data::{BUILT_IN, LOGIC_DIR, Origin};
pub use lang::{Expr, flag_hash, parse};

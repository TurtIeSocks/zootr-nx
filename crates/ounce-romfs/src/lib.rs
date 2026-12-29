//! Opens the game's romfs, an extracted folder over the package it came
//! from, and builds a mod over it.
//!
//! `ounce-formats` reads and writes a file's bytes and never opens one.
//! What finds, reads and writes the files is here.

mod builder;
mod mod_dir;
mod pack;
mod romfs;
mod walk;

pub use builder::ModBuilder;
pub use mod_dir::{copy_mod, is_generated};
pub use pack::{
    ActorPack, COMPONENTS, PACKS, PARENT, actor_memory, actor_of, actor_path, actor_ref, pack_file,
    pack_of, pack_path, work,
};
pub use romfs::{Package, Romfs, stamped};
pub use walk::files_with_suffix;

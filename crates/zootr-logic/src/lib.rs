//! Logic: what Link can reach, and with what.
//!
//! Three parts, the lowest first:
//! - The parser ([`lang`], [`data`], [`rule_shapes`]) reads the logic data
//!   under `data/` into plain Rust values. It knows no dump and no settings,
//!   and of the game's names only the sets `N of` counts ([`lang::GROUPS`]):
//!   a rule is an [`Expr`] of words, an `era` one of them. A release
//!   build holds the files ([`build.rs`](../build.rs)), any other reads them
//!   from the checkout, each entry keeping its [`data::Origin`].
//! - The [`engine`] plays a world of places, edges and needs. It knows
//!   nothing of this game but its two ages.
//! - The rest builds a seed's world for it: the [`rules`] and their words,
//!   the doors ([`entrances`]), what holds a check ([`holders`]), the
//!   [`keys`], the [`goals`], and the world itself ([`logic`]).

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

use zootr_game::{
    actors, breakables, checks, copies, events, flags, flows, game, gamedata, graphs, items, known,
    n, names, ocarina, per_dump, per_seed, placed, rng, rsdb, saved, savefile, start_pos, world,
};
#[cfg(test)]
use zootr_ids::{ammo, buildings};
use zootr_ids::{
    areas, bottles, dungeon, english, foes, grid, npcs, prices, progressive, settings, shows,
    starting, steps, vocab,
};

pub mod area_volumes;
pub mod check_names;
pub mod cited;
pub mod damage;
pub mod data;
pub mod dog_spots;
pub mod engine;
pub mod entrances;
pub mod flagmap;
pub mod gates;
pub mod goals;
pub mod holders;
pub mod impossible;
pub mod key_rooms;
pub mod keys;
pub mod lang;
pub mod logic;
pub mod melody;
pub mod return_start;
pub mod rule_shapes;
pub mod rules;
pub mod shape;
pub mod tools;
mod walk;

pub use data::{LOGIC_DIR, Origin};
pub use lang::{Expr, flag_hash, parse};

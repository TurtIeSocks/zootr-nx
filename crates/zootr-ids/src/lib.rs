//! Our own words and plain types: the settings and what a new game starts
//! with, the items, places and events a rule can name, and the tables the
//! features share. Nothing here knows how a feature works.

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

use zootr_game::{
    actors, checks, copies, flags, flows, gamedata, joined, known, nearest, paths, rng, rsdb,
    saved, savefile, world,
};
#[cfg(test)]
use zootr_game::{game, items};

pub mod ammo;
pub mod areas;
pub mod bottles;
pub mod buildings;
pub mod dogs;
pub mod dungeon;
pub mod english;
pub mod foes;
pub mod grid;
pub mod keys;
pub mod living;
pub mod low;
pub mod npcs;
pub mod packs;
pub mod pouch;
pub mod prices;
pub mod progressive;
pub mod settings;
pub mod shows;
pub mod starting;
pub mod steps;
pub mod typed;
pub mod vocab;

//! What the randomizer invents: the items, events and notices the game never
//! had, and the menu they show in.
//!
//! A thing here is described whole, from its row in the game's tables to its
//! model and its words, and knows no seed: which check holds it, and what a
//! setting turns on, is a crate above.

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

#[cfg(test)]
use zootr_game::flags;
use zootr_game::{
    actors, checks, copies, events, flows, game, gamedata, graphs, items, known, made_once, n,
    names, nearest, ocarina, paths, per_dump, pictures, placed, rng, rsdb, saved, shown, textures,
    world,
};
use zootr_ids::{
    ammo, buildings, dungeon, english, living, npcs, packs, pouch, progressive, settings, starting,
    steps, vocab,
};
use zootr_logic::{gates, holders, keys, shape};

pub mod ageless;
pub mod ageless_items;
mod asks;
pub mod beans;
pub mod bombchu_bags;
pub mod boss_doors;
pub mod bronze_scale;
pub mod check_point;
pub mod collected;
pub mod counter;
pub mod counts;
pub mod dog_coat;
pub mod door_keys;
pub mod feathers;
pub mod filler;
pub mod foreign;
pub mod get_window;
pub mod ghosts;
pub mod goal_key;
pub mod grant;
pub mod heights;
pub mod held;
pub mod hook_event;
pub mod hunt;
pub mod ice_traps;
pub mod key_tints;
mod layouts;
pub mod made;
pub mod magic;
pub mod map_copies;
pub mod marks;
pub mod menu_slots;
pub mod notes;
pub mod notice;
pub mod opening;
pub mod overlay;
mod own_graph;
pub mod pack_rows;
pub mod paint;
pub mod power_bracelet;
pub mod seed_names;
pub mod silver_items;
mod small;
pub mod songbook;
pub mod souls;
pub mod standins;
pub mod starter_bags;
pub mod text;
pub mod trial_doors;
pub mod twins;
pub mod znx_menu;

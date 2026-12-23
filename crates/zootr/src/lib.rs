//! Randomizer generator for Ocarina of Time on Switch 2.

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

// What moved down to `zootr-game`, at the names it had here.

#[cfg(any(test, feature = "fixture"))]
pub use zootr_game::needs_names;
pub use zootr_game::{
    actors, breakables, checks, events, flags, flows, game, gamedata, graphs, items, known, labels,
    logging, n, names, nearest, ocarina, paths, per_dump, pictures, placed, plain, platform,
    progress, rails, rng, rsdb, savefile, shown, soils, textures, value, vision, warp, world,
};
use zootr_game::{copies, durable, foliage, per_seed, prune, start_pos, zip};

// What moved down to `zootr-ids`.

pub use zootr_ids::{
    ammo, areas, buildings, dungeon, grid, packs, pouch, prices, progressive, settings, starting,
    steps, vocab,
};
use zootr_ids::{bottles, english, low, shows};

pub mod adult_jabu;
mod ageless;
pub mod ageless_items;
pub mod ap;
#[cfg(test)]
mod api_lock;
pub mod area_volumes;
pub mod arrivals;
pub mod asked;
pub mod audio;
pub mod autosave;
pub mod bare;
pub mod beans;
mod blue_fire_arrows;
mod blue_warps;
pub mod bombchu_bags;
mod bombchus;
mod bombs;
pub mod boots;
mod boss_rewards;
mod bow_ring;
mod bridge;
pub mod bronze_scale;
pub mod build;
mod bushes;
pub mod carpenters;
pub mod check_names;
mod chest_levels;
pub mod chest_looks;
mod chest_size;
mod chest_twins;
pub mod colors;
pub mod config;
pub mod course;
pub mod cows;
pub mod cut;
pub mod cutscenes;
pub mod damage;
mod dampe;
mod day_skulltulas;
mod difficulty;
mod dig;
mod door;
pub mod door_keys;
mod dream;
mod drops;
pub mod enemies;
pub mod entrances;
pub mod fairies;
pub mod fill;
pub mod filler;
mod fire_arrows;
pub mod fish;
mod fishing;
pub mod flagmap;
pub mod foreign;
mod fountain;
mod full_wallets;
mod ganon_refill;
mod gate_letter;
pub mod gates;
pub mod generate;
pub mod gifts;
mod goal_key;
pub mod goals;
mod goron_door;
mod goron_pot;
mod grant;
pub mod hearts;
pub mod heights;
mod held;
pub mod hints;
pub mod history;
pub mod holders;
mod hook_event;
pub mod hunt;
pub mod ice_traps;
mod icons;
pub mod impossible;
pub mod inventory;
mod jabu_body;
mod jabu_mood;
mod jabu_mouth;
mod jabu_wall;
pub mod kept;
pub mod key_rooms;
pub mod key_tints;
pub mod keys;
mod lake;
pub mod ledger;
mod lizalfos;
pub mod logic;
pub mod made;
pub mod magic;
pub mod map;
pub mod map_copies;
pub mod marks;
mod masks;
mod menu_slots;
pub mod model;
pub mod narrowing;
mod navi;
pub mod notes;
pub mod notice;
mod opening;
pub mod overlay;
mod pack_rows;
pub mod paint;
pub mod patch;
mod picked;
pub mod pickups;
pub mod places;
pub mod playthroughs;
mod pool;
pub mod port;
pub mod power_bracelet;
pub mod presets;
pub mod report_bundle;
pub mod rescue;
mod retry;
mod return_prompt;
mod return_start;
pub mod rocs_feather;
mod rolled_warps;
pub mod roster;
pub mod rules;
mod running_man;
pub mod save_editor;
mod scrub_drops;
pub mod scrubs;
pub mod seed_names;
pub mod shape;
pub mod share;
mod sheik_crater;
pub mod shops;
mod shortcuts;
pub mod shuffle;
pub mod signs;
pub mod silver;
pub mod silver_items;
mod song_events;
mod songbook;
pub mod souls;
pub mod spawn;
pub mod sprites;
pub mod standing;
pub mod standins;
mod start_card;
pub mod start_edits;
pub mod starter_bags;
pub mod text;
mod thaw;
mod time_savers;
pub mod tools;
pub mod tracker;
mod trade_chain;
mod trap_chests;
pub mod turn;
mod twins;
mod water_temple;
mod woods_tunnel;
mod wrapper;
mod znx_data;
mod znx_menu;

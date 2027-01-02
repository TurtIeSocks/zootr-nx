//! The shuffles and the time savers: what a seed's settings change in the game.
//!
//! Each module is one feature, off until its setting is on. It says which files
//! it edits and gives them edited, for the generator to write as a mod. What
//! holds a check is `zootr-logic`'s `holders`: a feature here puts the seed's
//! item in it. [`spots`] has a seed's rows, and [`start_edits`] turns the
//! settings into a new game's edits.

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

use zootr_content::{
    ageless, ageless_items, beans, bombchu_bags, bronze_scale, check_point, dog_coat, door_keys,
    feathers, foreign, get_window, ghosts, grant, heights, hunt, ice_traps, key_tints, made, magic,
    map_copies, marks, menu_slots, notes, opening, paint, power_bracelet, seed_names, silver_items,
    souls, standins, starter_bags, text,
};
use zootr_game::{
    actors, banks, checks, copies, events, flags, flows, foliage, game, gamedata, graphs, known,
    made_once, names, nearest, ocarina, paths, per_dump, pictures, placed, prune, rsdb, saved,
    savefile, shown, start_pos, textures, value, world,
};
#[cfg(test)]
use zootr_game::{items, rng};
use zootr_ids::{
    ammo, areas, bottles, buildings, dungeon, english, foes, grid, living, low, packs, pouch,
    prices, progressive, settings, shows, starting, steps, vocab,
};
use zootr_logic::logic;
use zootr_logic::{
    entrances, flagmap, gates, goals, holders, keys, return_start, rules, shape, tools,
};

pub mod adult_jabu;
pub mod altar;
pub mod ammo_copies;
pub mod arrivals;
pub mod autosave;
pub mod blue_fire_arrows;
pub mod blue_warps;
pub mod bombchus;
pub mod bombs;
pub mod boot_pack;
pub mod bow_ring;
pub mod bridge;
pub mod bushes;
pub mod carpenters;
pub mod castle_sheik;
pub mod chest_fairies;
pub mod chest_levels;
pub mod chest_looks;
pub mod chest_size;
pub mod chest_twins;
pub mod course;
pub mod cows;
pub mod cut;
pub mod cutscenes;
pub mod dampe;
pub mod day_skulltulas;
pub mod difficulty;
pub mod dig;
pub mod dogs;
pub mod door;
pub mod dream;
pub mod drops;
pub mod enemies;
pub mod fairies;
pub mod fire_arrows;
pub mod fish;
pub mod fishing;
pub mod foe_drops;
pub mod fountain;
pub mod full_wallets;
pub mod ganon_refill;
pub mod gate_letter;
pub mod gifts;
pub mod goron_door;
pub mod goron_pot;
pub mod holder_steps;
pub mod inventory;
pub mod item_names;
pub mod jabu_body;
pub mod jabu_mood;
pub mod jabu_mouth;
pub mod jabu_wall;
pub mod lake;
pub mod left_alive;
pub mod lizalfos;
pub mod masks;
pub mod mido;
pub mod moat;
pub mod narrowing;
pub mod navi;
pub mod picked;
pub mod pickups;
pub mod pool;
pub mod presets;
pub mod rescue;
pub mod retry;
pub mod return_prompt;
pub mod rolled_warps;
pub mod running_man;
pub mod sages;
pub mod scrubs;
pub mod sheik_crater;
pub mod shops;
pub mod shortcuts;
pub mod signs;
pub mod silver;
pub mod song_events;
pub mod spawn;
pub mod spots;
pub mod sprites;
pub mod start_card;
pub mod start_edits;
pub mod statues;
pub mod story_mutes;
pub mod sun_door;
pub mod thaw;
pub mod time_savers;
pub mod trade_chain;
pub mod trap_chests;
pub mod water_temple;
pub mod woods_tunnel;
pub mod wrapper;

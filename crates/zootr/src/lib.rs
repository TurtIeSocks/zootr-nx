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

// What moved down to `zootr-patch`.

pub use zootr_patch::{patch, port};

// What moved down to `zootr-cosmetics`.

pub use zootr_cosmetics::{audio, colors, model};

// What moved down to `zootr-content`.

use zootr_content::{
    ageless, goal_key, grant, held, hook_event, menu_slots, opening, pack_rows, songbook, twins,
    znx_menu,
};
pub use zootr_content::{
    ageless_items, beans, bombchu_bags, bronze_scale, door_keys, filler, foreign, heights, hunt,
    ice_traps, key_tints, made, magic, map_copies, marks, notes, notice, overlay, paint,
    power_bracelet, rocs_feather, seed_names, silver_items, souls, standins, starter_bags, text,
};

// What moved down to `zootr-logic`.

use zootr_logic::return_start;
pub use zootr_logic::{
    area_volumes, check_names, damage, entrances, flagmap, gates, goals, holders, impossible,
    key_rooms, keys, logic, rules, shape, tools,
};

// What moved down to `zootr-ids`.

pub use zootr_ids::{
    ammo, areas, buildings, dungeon, grid, packs, pouch, prices, progressive, settings, starting,
    steps, vocab,
};
use zootr_ids::{bottles, english, low, shows};

pub mod adult_jabu;
pub mod ap;
#[cfg(test)]
mod api_lock;
pub mod arrivals;
pub mod asked;
pub mod autosave;
pub mod bare;
mod blue_fire_arrows;
mod blue_warps;
mod bombchus;
mod bombs;
pub mod boots;
mod boss_rewards;
mod bow_ring;
mod bridge;
pub mod build;
mod bushes;
pub mod carpenters;
mod chest_levels;
pub mod chest_looks;
mod chest_size;
mod chest_twins;
pub mod config;
pub mod course;
pub mod cows;
pub mod cut;
pub mod cutscenes;
mod dampe;
mod day_skulltulas;
mod difficulty;
mod dig;
mod door;
mod dream;
mod drops;
pub mod enemies;
pub mod fairies;
pub mod fill;
mod fire_arrows;
pub mod fish;
mod fishing;
mod fountain;
mod full_wallets;
mod ganon_refill;
mod gate_letter;
pub mod generate;
pub mod gifts;
mod goron_door;
mod goron_pot;
pub mod hearts;
pub mod hints;
pub mod history;
mod icons;
pub mod inventory;
pub mod item_names;
mod jabu_body;
mod jabu_mood;
mod jabu_mouth;
mod jabu_wall;
pub mod kept;
mod lake;
pub mod ledger;
mod lizalfos;
pub mod map;
mod masks;
pub mod narrowing;
mod navi;
mod picked;
pub mod pickups;
pub mod places;
pub mod playthroughs;
mod pool;
pub mod presets;
pub mod report_bundle;
pub mod rescue;
mod retry;
mod return_prompt;
mod rolled_warps;
mod running_man;
pub mod save_editor;
pub mod scrubs;
pub mod share;
mod sheik_crater;
pub mod shops;
mod shortcuts;
pub mod shuffle;
pub mod signs;
pub mod silver;
mod song_events;
pub mod spawn;
pub mod spots;
pub mod sprites;
pub mod standing;
mod start_card;
pub mod start_edits;
mod thaw;
mod time_savers;
pub mod tracker;
mod trade_chain;
mod trap_chests;
pub mod turn;
mod water_temple;
mod woods_tunnel;
mod wrapper;
mod znx_data;

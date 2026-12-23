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
use zootr_game::{copies, durable, per_seed, start_pos, zip};

// What moved down to `zootr-edits`.

pub use zootr_edits::{
    adult_jabu, arrivals, autosave, carpenters, chest_looks, course, cows, cut, cutscenes, enemies,
    fairies, fish, gifts, inventory, item_names, narrowing, pickups, presets, rescue, scrubs,
    shops, signs, silver, spawn, spots, sprites, start_edits,
};
use zootr_edits::{
    blue_fire_arrows, blue_warps, bombchus, bombs, bow_ring, bridge, bushes, chest_levels,
    chest_size, chest_twins, dampe, day_skulltulas, difficulty, dig, door, dream, drops,
    fire_arrows, fishing, fountain, ganon_refill, gate_letter, goron_door, goron_pot, jabu_body,
    jabu_mood, jabu_mouth, jabu_wall, lizalfos, masks, navi, picked, pool, retry, return_prompt,
    rolled_warps, running_man, sheik_crater, shortcuts, start_card, thaw, time_savers, trade_chain,
    trap_chests, water_temple, woods_tunnel, wrapper,
};

// What moved down to `zootr-patch`.

pub use zootr_patch::{patch, port};

// What moved down to `zootr-cosmetics`.

pub use zootr_cosmetics::{audio, colors, model};

// What moved down to `zootr-content`.

use zootr_content::{
    ageless, goal_key, held, hook_event, menu_slots, opening, pack_rows, songbook, twins, znx_menu,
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

#[cfg(test)]
use zootr_ids::shows;
pub use zootr_ids::{
    ammo, areas, buildings, dungeon, grid, packs, pouch, prices, progressive, settings, starting,
    steps, vocab,
};
use zootr_ids::{bottles, english, low};

pub mod ap;
pub mod ap_seed;
#[cfg(test)]
mod api_lock;
pub mod asked;
pub mod bare;
pub mod boots;
mod boss_rewards;
pub mod build;
pub mod config;
pub mod fill;
pub mod generate;
pub mod hearts;
pub mod hints;
pub mod history;
mod icons;
pub mod install;
pub mod kept;
pub mod ledger;
pub mod map;
pub mod places;
pub mod playthroughs;
pub mod report_bundle;
pub mod save_editor;
pub mod share;
pub mod shuffle;
pub mod standing;
pub mod tracker;
pub mod turn;
mod znx_data;

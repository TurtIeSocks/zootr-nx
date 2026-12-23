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
use zootr_game::{durable, per_seed, zip};

// What moved down to `zootr-seed`.

pub use zootr_seed::{
    ap_seed, bare, fill, generate, hearts, hints, ledger, map, places, share, shuffle, standing,
    tracker,
};
use zootr_seed::{boss_rewards, icons};

// What moved down to `zootr-edits`.

pub use zootr_edits::{
    adult_jabu, arrivals, autosave, carpenters, chest_looks, course, cows, cut, cutscenes, enemies,
    fairies, fish, gifts, inventory, item_names, narrowing, pickups, presets, rescue, scrubs,
    shops, signs, silver, spawn, spots, sprites, start_edits,
};
use zootr_edits::{goron_pot, pool};

// What moved down to `zootr-patch`.

pub use zootr_patch::{patch, port};

// What moved down to `zootr-cosmetics`.

pub use zootr_cosmetics::{audio, colors, model};

// What moved down to `zootr-content`.

pub use zootr_content::{
    ageless_items, beans, bombchu_bags, bronze_scale, door_keys, filler, foreign, heights, hunt,
    ice_traps, key_tints, made, magic, map_copies, marks, notes, notice, overlay, paint,
    power_bracelet, rocs_feather, seed_names, silver_items, souls, standins, starter_bags, text,
};

// What moved down to `zootr-logic`.

pub use zootr_logic::{
    area_volumes, check_names, damage, entrances, flagmap, gates, goals, holders, impossible,
    key_rooms, keys, logic, rules, shape, tools,
};

// What moved down to `zootr-ids`.

pub use zootr_ids::{
    ammo, areas, buildings, dungeon, grid, packs, pouch, prices, progressive, settings, starting,
    steps, vocab,
};
use zootr_ids::{bottles, english};

pub mod ap;
#[cfg(test)]
mod api_lock;
pub mod asked;
pub mod boots;
pub mod build;
pub mod config;
pub mod history;
pub mod install;
pub mod kept;
pub mod playthroughs;
pub mod report_bundle;
pub mod save_editor;
pub mod turn;

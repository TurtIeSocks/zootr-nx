//! A seed: what lands where, whether it can be won, and the mod it makes.
//!
//! [`generate`] is the way in. It shuffles the items ([`shuffle`], [`fill`]),
//! picks the hints, writes the mod's files and gives back a report. [`ap_seed`]
//! is a seed Archipelago dealt instead. What reads a finished seed is here
//! too: the [`tracker`], the [`ledger`], the [`map`] and the share code
//! ([`share`]). Where a seed is put, and what's kept of it, is a crate above.

// Its test macro, by its bare name.
#[cfg(test)]
#[macro_use]
extern crate zootr_game;

use zootr_content::{
    ageless, beans, boss_doors, bronze_scale, check_point, collected, counter, counts, door_keys,
    feathers, filler, foreign, get_window, goal_key, held, hook_event, hunt, ice_traps, key_tints,
    made, magic, map_copies, marks, menu_slots, notes, notice, opening, overlay, pack_rows,
    seed_names, silver_items, songbook, souls, standins, starter_bags, text, trial_doors, twins,
    znx_menu,
};
use zootr_cosmetics::{audio, colors, lights, season};
use zootr_edits::{
    adult_jabu, altar, ammo_copies, arrivals, blue_fire_arrows, blue_warps, bombchus, bombs,
    bow_ring, bridge, bushes, carpenters, castle_sheik, chest_fairies, chest_levels, chest_looks,
    chest_size, chest_twins, course, cows, cutscenes, dampe, day_skulltulas, difficulty, dig, dogs,
    door, dream, drops, enemies, fairies, fire_arrows, fish, fishing, foe_drops, fountain,
    ganon_refill, gate_letter, gifts, goron_door, goron_pot, inventory, item_names, jabu_body,
    jabu_mood, jabu_mouth, jabu_wall, left_alive, lizalfos, masks, mido, moat, narrowing, navi,
    picked, pickups, pool, presets, rescue, retry, return_prompt, rolled_warps, running_man, sages,
    scrubs, sheik_crater, shops, shortcuts, signs, silver, spawn, spots, start_card, start_edits,
    statues, story_mutes, sun_door, thaw, time_savers, trade_chain, trap_chests, water_temple,
    woods_tunnel, wrapper,
};
use zootr_game::{
    actors, checks, copies, events, flows, game, gamedata, known, logging, names, per_dump,
    per_seed, pictures, placed, plain, platform, progress, rng, rsdb, saved, savefile, start_pos,
    world, zip,
};
use zootr_ids::{
    ammo, bottles, dungeon, english, grid, living, low, packs, pouch, prices, progressive,
    settings, starting, steps, vocab,
};
use zootr_logic::{
    area_volumes, check_names, dog_spots, entrances, gates, goals, holders, impossible, key_rooms,
    keys, logic, return_start, rules,
};
use zootr_patch::patch;
// What only the tests ask.
#[cfg(test)]
use zootr_content::{bombchu_bags, power_bracelet};

pub mod ap_seed;
pub mod bare;
pub mod boss_rewards;
pub mod carried;
pub mod cleared;
pub mod dog_list;
pub mod fill;
pub mod generate;
pub mod hearts;
pub mod hints;
pub mod icons;
pub mod key_counts;
pub mod layouts;
pub mod ledger;
pub mod links;
pub mod map;
pub mod places;
pub mod share;
pub mod shuffle;
pub mod standing;
pub mod summed;
pub mod tracker;
pub mod unshuffled;
pub mod znx_data;

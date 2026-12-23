//! Randomizer generator for Ocarina of Time on Switch 2: its crates, under
//! one name. The code is in them, and this holds none.

// `zootr-game`: what the vanilla game has.

#[cfg(feature = "fixture")]
pub use zootr_game::needs_names;
pub use zootr_game::{
    actors, breakables, checks, durable, events, flags, flows, game, gamedata, graphs, items,
    known, labels, logging, n, names, nearest, ocarina, paths, per_dump, pictures, placed, plain,
    platform, progress, rails, rng, rsdb, savefile, shown, soils, textures, value, vision, warp,
    world,
};

// `zootr-services`: what outlives a seed.

pub use zootr_services::{
    asked, boots, build, config, history, install, kept, playthroughs, report_bundle, save_editor,
    tracking, turn,
};

// `zootr-ap`: Archipelago.

pub use zootr_ap as ap;

// `zootr-seed`: making a seed, and what reads one.

pub use zootr_seed::{
    ap_seed, bare, carried, fill, generate, hearts, hints, ledger, map, places, share, shuffle,
    standing, summed, tracker,
};

// `zootr-edits`: the shuffles and the time savers.

pub use zootr_edits::{
    adult_jabu, arrivals, autosave, carpenters, chest_looks, course, cows, cut, cutscenes, enemies,
    fairies, fish, gifts, inventory, item_names, narrowing, pickups, presets, rescue, scrubs,
    shops, signs, silver, spawn, spots, sprites, start_edits,
};

// `zootr-patch`: the hook patch.

pub use zootr_patch::{patch, port};

// `zootr-cosmetics`: how the game sounds and looks.

pub use zootr_cosmetics::{audio, colors, model};

// `zootr-content`: what we invented.

pub use zootr_content::{
    ageless_items, beans, bombchu_bags, bronze_scale, door_keys, filler, foreign, heights, hunt,
    ice_traps, key_tints, made, magic, map_copies, marks, notes, notice, overlay, paint,
    power_bracelet, rocs_feather, seed_names, silver_items, souls, standins, starter_bags, text,
};

// `zootr-logic`: the rules and the world they play in.

pub use zootr_logic::{
    area_volumes, check_names, damage, entrances, flagmap, gates, goals, holders, impossible,
    key_rooms, keys, logic, rules, shape, tools,
};

// `zootr-ids`: our words and plain types.

pub use zootr_ids::{
    ammo, areas, buildings, dungeon, grid, packs, pouch, prices, progressive, settings, starting,
    steps, vocab,
};

#[cfg(test)]
mod api_lock;

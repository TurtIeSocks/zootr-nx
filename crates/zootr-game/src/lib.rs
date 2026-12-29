//! What the vanilla game has: its dump, its names, its flags, its flows, its
//! actors and its saves, each read from the game's own files. Nothing here
//! knows what a seed does with them.

/// Returns from a test early without the dev dump, which is where tests
/// read the game's names. See `game::no_names`.
#[cfg(any(test, feature = "fixture"))]
#[macro_export]
macro_rules! needs_names {
    () => {
        if $crate::game::no_names() {
            return;
        }
    };
}

pub mod actors;
pub mod banks;
pub mod breakables;
pub mod by_line;
pub mod checks;
pub mod clock;
pub mod copies;
pub mod doors;
pub mod durable;
pub mod events;
pub mod flags;
pub mod flows;
pub mod foliage;
pub mod game;
pub mod gamedata;
pub mod graphs;
pub mod items;
pub mod joined;
#[macro_use]
pub mod known;
pub mod labels;
pub mod logging;
pub mod made_once;
pub mod names;
pub mod nearest;
pub mod ocarina;
pub mod paths;
pub mod per_dump;
pub mod per_seed;
pub mod pictures;
pub mod placed;
pub mod plain;
pub mod platform;
pub mod progress;
pub mod prune;
pub mod rails;
pub mod rng;
pub mod rsdb;
pub mod saved;
pub mod savefile;
pub mod shown;
pub mod soils;
pub mod start_pos;
pub mod textures;
pub mod value;
pub mod vision;
pub mod warp;
pub mod worded;
pub mod world;
pub mod zip;

/// `held`, locked, taken as a panic left it when one poisoned it.
pub fn lock<T>(held: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

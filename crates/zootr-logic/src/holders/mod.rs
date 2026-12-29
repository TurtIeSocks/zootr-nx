//! What holds the checks: every kind of thing the game places or an event
//! hands out, how each is found, what it holds in the vanilla game, and which
//! of them a new game deals. Nothing here writes: what a seed changes at one
//! is its feature's (`cows`, `shops`).

use zootr_hook::Spot;

pub mod carpenters;
pub mod cows;
pub mod dream;
pub mod enemies;
pub mod fairies;
pub mod fish;
pub mod gifts;
pub mod goron_pot;
pub mod links;
pub mod over_water;
pub mod pickups;
pub mod roster;
pub mod scrubs;
pub mod shops;
pub mod signs;
pub mod silver;
pub mod vanilla;

/// The hook's spot for a check known by its placement `hash`, drawn as
/// `name` at `pos` in the banc file `file`, which sets `flag`.
fn placed_spot(flag: u32, name: &str, file: &str, pos: [f32; 3], hash: u64) -> Spot {
    Spot {
        flag,
        name: Spot::name_hash(name.as_bytes()),
        at: pos.map(|v| v.round() as i16),
        placed: hash,
        twin: 0,
        held: 0,
        far: 0,
        open: false,
        follows: false,
        known: 0,
        map: Spot::map_hash(crate::placed::map_of(file).as_bytes()),
    }
}

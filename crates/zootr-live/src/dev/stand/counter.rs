//! Where a shop's customer stands, across the counter from its keeper.

use anyhow::Result;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use zootr_game::known::{ActorName, MapName, actor};
use zootr_game::placed;
use zootr_game::placed::Placement;

/// Every shopkeeper's actor name has this, like a Goron shopkeeper's.
const KEEPER: &str = "_Shop_";
/// And starts with this: the Bombchu Shop's music emitter,
/// the market Bombchu shop's background music, stands nearer its shelf than its keeper.
const PERSON: &str = "Npc_";
/// The anchor a keeper links where his customers stand.
const CUSTOMER: &ActorName = actor::DESTINATION_ANCHOR;
/// How far a [`CUSTOMER`] spot may be from its keeper, in m: A reached the
/// Goron keeper from 2.2 (live, 2026-11-14), his spot is 2.0 off. The
/// Kokiri keeper's link, 5.4 off, is something else.
const COUNTER: f32 = 2.5;

/// Whether the actor `name` keeps a shop.
pub fn is_keeper(name: &str) -> bool {
    name.starts_with(PERSON) && name.contains(KEEPER)
}

/// Where a customer of the keeper placed in `map` as `hash` stands: the
/// [`CUSTOMER`] his placement links within [`COUNTER`] of him at `at`.
pub fn customer(romfs: &Romfs, map: &MapName, hash: u64, at: [f32; 3]) -> Result<Option<[f32; 3]>> {
    let links = placed::linked(romfs, map, hash, None)?;
    let placed = placed::placements_in(romfs, map)?;
    Ok((placed.into_iter())
        .filter(|p| p.name == CUSTOMER && p.hash.is_some_and(|h| links.contains(&h)))
        .map(|p| p.pose.at)
        .find(|spot| dist(*spot, at) < COUNTER))
}

/// [`customer`] of `placed` in `map`: none for anyone but a shopkeeper.
pub fn customer_of(romfs: &Romfs, map: &MapName, placed: &Placement) -> Result<Option<[f32; 3]>> {
    match placed.hash.filter(|_| is_keeper(&placed.name)) {
        Some(hash) => customer(romfs, map, hash, placed.pose.at),
        None => Ok(None),
    }
}

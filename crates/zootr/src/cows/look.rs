//! A cow holding a check stands as a gold copy of itself until its song is
//! played, then as its plain twin, placed beside it under a new hash. Both
//! run a song event of their own that gives the same item once.
//!
//! The song sets the cow's Bool, and its [`held`] Bool too, which the game
//! clears on each load: until then the gold cow stays, since the event
//! still plays around it. The twin stands from the next map load.

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::Cow;
use crate::checks::{self, hash_of};
use crate::gamedata::{GameData, Op};
use crate::shows;

/// The unsaved Bool the song sets beside `cow`'s, which keeps the gold
/// cow standing until the next load.
pub fn held(cow: &Cow) -> String {
    format!("Rando_CowHeld_{:02}", cow.index)
}

/// The BoolExp `cow` has given by, from the next load on: its Bool, and
/// not [`held`].
fn grown(cow: &Cow) -> String {
    format!("Rando_CowGrown_{:02}", cow.index)
}

/// The gold copy of [`Cow::plain_look`] it stands as until then.
pub fn gold_look(cow: &Cow) -> Result<String> {
    crate::marks::marked(&cow.plain_look())
}

/// The BoolExp the gold cow placed as `hash` stands by.
fn gold(hash: u64) -> String {
    format!("Rando_CowGold_{hash}")
}

/// The BoolExp the plain twin of the cow placed as `hash` stands by.
fn plain(hash: u64) -> String {
    format!("Rando_CowPlain_{hash}")
}

/// The placement hash of the plain twin of the cow placed as `hash`.
pub fn twin(hash: u64) -> u64 {
    crate::known::hash(&format!("Rando_CowTwin_{hash}"))
}

/// Each cow's [`held`] Bool.
pub fn held_flags(cows: &[Cow]) -> Vec<String> {
    cows.iter().map(held).collect()
}

/// Each cow's [`grown`], then each placement's gates: the gold cow's and
/// its twin's, each also needing the placement's own gate, if any.
pub fn exps(cows: &[Cow], gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    let mut out = Vec::new();
    for cow in cows {
        let given = shows::by_name(&cow.flag(), Op::Bool);
        let held = shows::not(shows::by_name(&held(cow), Op::Bool));
        out.push((grown(cow), shows::and(given, held)));
        let grown = shows::by_name(&grown(cow), Op::Exp);
        for p in &cow.placements {
            let own = p.presence.as_ref();
            let standing = shows::not(grown.clone());
            out.push((gold(p.hash), shows::within(own, standing, gd)?));
            out.push((plain(p.hash), shows::within(own, grown.clone(), gd)?));
        }
    }
    Ok(out)
}

/// Place each of `cows`' twins in `root`, a Banc file's doc, beside its
/// cow, and gate both, eagerly as a placement's own gate was: the cow
/// stands gold until it has given, the twin after. Whether it changed.
pub fn place(root: &mut Byml, cows: &[Cow]) -> Result<bool> {
    let hashes: Vec<u64> = (cows.iter())
        .flat_map(|c| c.placements.iter().map(|p| p.hash))
        .collect();
    let mut twins = Vec::new();
    for actor in checks::actors_mut(root)? {
        let Some(hash) = hash_of(actor).filter(|h| hashes.contains(h)) else {
            continue;
        };
        actor.as_mut_map()?.remove("Presence");
        let mut copy = actor.clone();
        crate::checks::rehash(&mut copy, twin(hash))?;
        checks::gate_eager(actor, &gold(hash), false)?;
        checks::gate_eager(&mut copy, &plain(hash), false)?;
        twins.push(copy);
    }
    if twins.is_empty() {
        return Ok(false);
    }
    let list = (root.as_mut_map()?)
        .get_mut("Actors")
        .context("no actors")?
        .as_mut_array()?;
    list.extend(twins);
    Ok(true)
}

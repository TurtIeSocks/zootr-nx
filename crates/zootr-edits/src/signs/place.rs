//! A dealt sign's placements: each reads by its own row, and stands as its
//! marked copy until its Bool is set. Its vanilla twin, placed beside it
//! under a new hash, stands from then, from the next load. A sign a quest
//! puts up or takes down does so in either look, but for those that would
//! be missed for good ([`TAKEN_DOWN`]), which stay up until they're read.
//! One a logic module drives ([`DRIVEN`]) swaps with its twin at once.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use oot_api::Check;
use ounce_formats::{Byml, BymlMap};

use super::{OWN_ROW, Sign, USE_OWN};
use crate::checks::{self, DYNAMIC, hash_of};
use crate::gamedata::{GameData, Op};
use crate::known::{ActorName, actor};
use crate::shows;

/// The signs a quest takes down for good, each on a door it opens. Each
/// would be missed for good.
pub(super) const TAKEN_DOWN: [Check; 2] = [Check::LLRSign, Check::MarketBombchuBowlingSign];

/// Whether `sign` is one of [`TAKEN_DOWN`].
fn taken_down(sign: &Sign) -> bool {
    TAKEN_DOWN.iter().any(|c| *c == sign.hash)
}

/// The signs a logic module does more to than make: it turns their prompt
/// on, or reads where Link pushed them. Their twins need the module too
/// ([`driven`]), and two at one spot couldn't be pushed.
const DRIVEN: [&ActorName; 4] = [
    actor::OBJ_LAKE_HRL_STONE_TABLET_A_01,
    actor::OBJ_SHADOW_TEMPLE_STATUE_A_01,
    actor::OBJ_TIME_TEMPLE_SPIRIT_STONE_BASE_A_01,
    actor::OBJ_TOMBSTONE_A_02,
];

fn is_driven(sign: &Sign) -> bool {
    DRIVEN.iter().any(|a| **a == sign.actor)
}

/// Each driven sign's hash and its twin's, for the modules to run both
/// ([`crate::pickups::nodes`]).
pub fn driven(signs: &[Sign]) -> impl Iterator<Item = (u64, u64)> {
    let driven = signs.iter().filter(|s| is_driven(s));
    driven.map(|s| (s.hash, twin(s)))
}

/// The BoolExp the twin of a sign with a gate of its own stands by.
pub(super) fn plain(sign: &Sign) -> String {
    format!("Rando_SignPlain_{}", sign.hash)
}

/// The BoolExp a sign with a gate of its own stands marked by.
pub fn shown(hash: u64) -> String {
    format!("Rando_SignShown_{hash}")
}

/// Each gated sign's [`shown`] and [`plain`]: its own gate holds, and it
/// isn't read yet or is.
pub fn exps(signs: &[Sign], gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    let mut out = Vec::new();
    for sign in signs.iter().filter(|s| s.gate.is_some()) {
        let own = sign.gate.as_ref();
        let read = shows::by_name(&sign.flag(), Op::Bool);
        if !taken_down(sign) {
            let unread = shows::not(read.clone());
            out.push((shown(sign.hash), shows::within(own, unread, gd)?));
        }
        out.push((plain(sign), shows::within(own, read, gd)?));
    }
    Ok(out)
}

/// The signs that never move but aren't marked [`checks::BAKED`]: their
/// maps' tiles hold their solid parts all the same.
const STILL: [&ActorName; 3] = [
    actor::OBJ_GERUDO_STONE_TABLET_A_01,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_01,
    actor::OBJ_KOKIRI_MESSAGE_BOARD_A_02,
];

/// Whether `sign`, placed as `actor`, stands in one look or the other for
/// good, on a solid part its map's tiles hold.
fn stays(sign: &Sign, actor: &Byml) -> bool {
    let baked = actor.as_map().is_ok_and(|a| a.contains_key(checks::BAKED));
    sign.gate.is_none() && (baked || STILL.iter().any(|a| **a == sign.actor))
}

/// The hash sign `hash`'s marked look is placed under when it [`stays`].
pub fn marked(hash: u64) -> u64 {
    crate::known::hash(&format!("Rando_SignMarked_{hash}"))
}

/// Leave the solid part of each of `signs` that [`stays`] in `root` for
/// both its looks. The part goes by its placement's hash, and goes with it:
/// the twin alone let Link walk through (played, 2026-12-28). One whose
/// hash the map places nowhere stays for good (research: entrances), so the
/// marked look takes a hash of its own too. Run last: every other edit
/// knows the sign by its own. Returns how many it changed.
pub fn leave_solid(root: &mut Byml, signs: &HashMap<u64, &Sign>) -> Result<usize> {
    let staying: HashMap<u64, u64> = checks::actors(root)?
        .iter()
        .filter_map(|a| signs.get(&hash_of(a)?).filter(|s| stays(s, a)))
        .map(|s| (s.hash, marked(s.hash)))
        .collect();
    checks::rename(root, &staying)?;
    Ok(staying.len())
}

/// The hash a sign's twin is placed under.
pub(super) fn twin(sign: &Sign) -> u64 {
    crate::known::hash(&format!("Rando_SignTwin_{}", sign.hash))
}

/// Hyrule Field's sign for Talon's return: the game stands it deep under
/// the ground, where Link neither sees nor reads it.
pub const SUNK: Check = Check::HFNorthSign4;

/// How far [`SUNK`] goes up to stand on the ground, in m.
const RISE: f32 = 3.0;

/// Stand [`SUNK`] on the ground, with what the game sets on its spot: the
/// actor that asks for its read, and its anchor.
fn raise(root: &mut Byml) -> Result<()> {
    let actors = checks::actors_mut(root)?;
    let sunk = actors
        .iter()
        .find(|a| hash_of(a).is_some_and(|h| SUNK == h));
    let Some(from) = sunk.and_then(|a| checks::vec3(a, checks::TRANSLATE)) else {
        return Ok(());
    };
    let to = checks::triple([from[0], from[1] + RISE, from[2]]);
    for actor in actors {
        if checks::vec3(actor, checks::TRANSLATE) == Some(from) {
            (actor.as_mut_map()?).insert(checks::TRANSLATE.into(), to.clone());
        }
    }
    Ok(())
}

/// Point each of `signs` placed in `root`, a Banc file's doc, at its own
/// row, with its twin beside it. Returns how many it changed.
pub fn place(root: &mut Byml, signs: &HashMap<u64, &Sign>) -> Result<usize> {
    if signs.contains_key(&SUNK.hash()) {
        raise(root)?;
    }
    let mut twins = Vec::new();
    let mut changed = 0;
    for actor in checks::actors_mut(root)? {
        let Some(&sign) = hash_of(actor).and_then(|h| signs.get(&h)) else {
            continue;
        };
        changed += 1;
        let at_once = taken_down(sign) || is_driven(sign);
        let gated = actor.as_mut_map()?.remove("Presence").is_some();
        let mut copy = actor.clone();
        crate::checks::rehash(&mut copy, twin(sign))?;
        let read = if gated { plain(sign) } else { sign.flag() };
        checks::gate_eager(&mut copy, &read, false)?;
        match (gated, at_once) {
            // Eager, so a read one leaves its door, or its twin the room to
            // move, without a load.
            (_, true) => checks::gate_eager(actor, &sign.flag(), true)?,
            (true, false) => checks::gate(actor, &shown(sign.hash), false)?,
            (false, false) => checks::gate(actor, &sign.flag(), true)?,
        }
        twins.push(copy);
        crate::marks::mark(actor)?;
        reads_by(actor, &sign.event())?;
    }
    if twins.is_empty() {
        return Ok(changed);
    }
    let list = checks::actor_list(root)?.context("no actors")?;
    for t in &twins {
        let hash = hash_of(t).context("a twin without a hash")?;
        ensure!(
            !list.iter().any(|a| hash_of(a) == Some(hash)),
            "sign twin {hash} is already placed"
        );
    }
    list.extend(twins);
    Ok(changed)
}

/// Make `actor`'s read run `row`.
fn reads_by(actor: &mut Byml, row: &str) -> Result<()> {
    let map = actor.as_mut_map()?;
    let dynamic = map
        .entry(DYNAMIC.into())
        .or_insert_with(|| Byml::Map(BymlMap::default()))
        .as_mut_map()?;
    dynamic.insert(OWN_ROW.get().into(), Byml::String(row.into()));
    dynamic.insert(USE_OWN.get().into(), Byml::Bool(true));
    Ok(())
}

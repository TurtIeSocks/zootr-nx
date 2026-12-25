//! A dealt sign's placements: each reads by its own row, and stands as its
//! marked copy until its Bool is set. Its vanilla twin, placed beside it
//! under a new hash, stands from then, from the next load. A sign a quest
//! takes down ([`TAKEN_DOWN`]) stays up until it's read all the same.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use oot_api::Check;
use ounce_formats::{Byml, BymlMap};

use super::{OWN_ROW, Sign, USE_OWN};
use crate::checks::{self, DYNAMIC, hash_of};
use crate::gamedata::Op;
use crate::known::{FlagName, flag};
use crate::shows;

/// The signs a quest takes down for good, each on a door it opens, and the
/// BoolExp that does. Each would be missed for good.
pub(super) const TAKEN_DOWN: [(Check, &FlagName); 2] = [
    (
        Check::LLRSign,
        flag::GOTO_HYRULE_CASTLE_IS_AFTER_STEP03_02_EXP,
    ),
    (
        Check::MarketBombchuBowlingSign,
        flag::GET_STONE_OF_FIRE_IS_COMPLETED_EXP,
    ),
];

/// What takes `sign` down, when it's one of [`TAKEN_DOWN`].
fn taken_down(sign: &Sign) -> Option<&'static FlagName> {
    let mut signs = TAKEN_DOWN.iter();
    signs
        .find(|(c, _)| *c == sign.hash)
        .map(|(_, quest)| *quest)
}

/// The BoolExp the twin of a sign in [`TAKEN_DOWN`] stands by.
pub(super) fn plain(sign: &Sign) -> String {
    format!("Rando_SignPlain_{}", sign.hash)
}

/// Each [`plain`] of `signs`: once it's read, until its quest is done.
pub fn exps(signs: &[Sign]) -> impl Iterator<Item = (String, Vec<Op>)> {
    signs.iter().filter_map(|s| {
        let quest = shows::by_name(taken_down(s)?.get(), Op::Exp);
        let read = shows::by_name(&s.flag(), Op::Bool);
        Some((plain(s), shows::and(read, shows::not(quest))))
    })
}

/// The hash a sign's twin is placed under.
pub(super) fn twin(sign: &Sign) -> u64 {
    crate::known::hash(&format!("Rando_SignTwin_{}", sign.hash))
}

/// Point each of `signs` placed in `root`, a Banc file's doc, at its own
/// row, with its twin beside it. Returns how many it changed.
pub fn place(root: &mut Byml, signs: &HashMap<u64, &Sign>) -> Result<usize> {
    let mut twins = Vec::new();
    let mut changed = 0;
    for actor in checks::actors_mut(root)? {
        let Some(&sign) = hash_of(actor).and_then(|h| signs.get(&h)) else {
            continue;
        };
        changed += 1;
        let down = taken_down(sign).is_some();
        if down {
            actor.as_mut_map()?.remove("Presence");
        }
        // Any other sign that stands only while something holds keeps its
        // own gate: it reads its own row, unmarked.
        let gated = actor.as_map()?.contains_key("Presence");
        if !gated {
            let mut copy = actor.clone();
            crate::checks::rehash(&mut copy, twin(sign))?;
            if down {
                checks::gate_eager(&mut copy, &plain(sign), false)?;
                // Eager, so a read one leaves its door without a load.
                checks::gate_eager(actor, &sign.flag(), true)?;
            } else {
                checks::gate_eager(&mut copy, &sign.flag(), false)?;
                checks::gate(actor, &sign.flag(), true)?;
            }
            twins.push(copy);
            crate::marks::mark(actor)?;
        }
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

//! A dealt sign's placements: each reads by its own row, and stands as its
//! marked copy until its Bool is set. Its vanilla twin, placed beside it
//! under a new hash, stands from then, from the next load.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlMap};

use super::{OWN_ROW, Sign, USE_OWN};
use crate::checks::{self, DYNAMIC, hash_of};

/// The hash a sign's twin is placed under.
pub(super) fn twin(sign: &Sign) -> u64 {
    crate::known::hash(&format!("Rando_SignTwin_{}", sign.hash))
}

/// Point each of `signs` placed in `root`, a Banc file's doc, at its own
/// row, with its twin beside it. Returns how many it changed.
pub fn place(root: &mut Byml, signs: &[Sign]) -> Result<usize> {
    let mut twins = Vec::new();
    let mut changed = 0;
    for actor in checks::actors_mut(root)? {
        let Some(sign) = hash_of(actor).and_then(|h| signs.iter().find(|s| s.hash == h)) else {
            continue;
        };
        changed += 1;
        // A sign that stands only while something holds keeps its own
        // gate: it reads its own row, unmarked.
        let gated = actor.as_map()?.contains_key("Presence");
        if !gated {
            let mut copy = actor.clone();
            crate::checks::rehash(&mut copy, twin(sign))?;
            checks::gate_eager(&mut copy, &sign.flag(), false)?;
            twins.push(copy);
            checks::gate(actor, &sign.flag(), true)?;
            crate::marks::mark(actor, crate::marks::Look::Marked)?;
        }
        reads_by(actor, &sign.event())?;
    }
    if twins.is_empty() {
        return Ok(changed);
    }
    let list = (root.as_mut_map()?.get_mut("Actors"))
        .context("no actors")?
        .as_mut_array()?;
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

//! The edits a map's actor list takes for a holder that stands in steps:
//! each step's placement copied past its holder's own, named apart, gated on
//! its own BoolExp, or pointed at its own flag. [`crate::shows`] says what each step
//! gives as Link's pouch grows; this is where each one stands. A holder's own
//! placement is placed by its feature (`picked`, `holders`); this only works
//! on the copies past it, each named by its hash.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, Fields};

use crate::checks;
use crate::known::field;
use crate::shows;

/// Copy in each step's placement past its holder's own, `copies` by the
/// placement each copies. Whether `root`, a map's doc, gained any.
pub fn copy_in(root: &mut Byml, copies: &[(u64, u64)]) -> Result<bool> {
    let Some(list) = checks::actor_list(root)? else {
        return Ok(false);
    };
    let mut new = Vec::new();
    for &(of, hash) in copies {
        if let Some(actor) = list.iter().find(|a| checks::hash_of(a) == Some(of)) {
            let mut copy = actor.clone();
            checks::rehash(&mut copy, hash)?;
            new.push(copy);
        }
    }
    let gained = !new.is_empty();
    list.extend(new);
    Ok(gained)
}

/// Give each step's placement in `steps` (its step, by hash) its own
/// instance name. Whether `root`, a map's doc, changed.
pub fn name_apart(root: &mut Byml, steps: &HashMap<u64, usize>) -> Result<bool> {
    each_placed(root, steps, |actor, _, &k| {
        let map = actor.as_mut_map()?;
        let name = map.text(shows::NAME);
        let name = shows::instance(name.context("a named step has no Name")?, k);
        map.insert(shows::NAME.into(), Byml::String(name.into()));
        Ok(())
    })
}

/// Gate each step's placement on its BoolExp, `gates` by its hash, in place
/// of any gate it had. Read eagerly: the get of a lying step turns its own
/// gate off (the rung's IsGet, the stand-in's take), and a lazy gate then
/// took the actor away mid-get and froze Link (#1769). Eager still swaps
/// live. A step whose actor `lazy` names is read lazily all the same.
/// Whether `root`, a map's doc, changed.
pub fn gate(
    root: &mut Byml,
    gates: &HashMap<u64, String>,
    lazy: impl Fn(&str) -> bool,
) -> Result<bool> {
    each_placed(root, gates, |actor, _, gate| {
        actor.as_mut_map()?.remove(checks::PRESENCE);
        let read = match checks::str_field(actor, checks::GYAML).is_some_and(&lazy) {
            true => checks::gate,
            false => checks::gate_eager,
        };
        read(actor, gate, false)
    })
}

/// Point each of `flags`' placements' presence at its flag, watched as
/// before. Whether `root`, a map's doc, changed.
pub fn repoint(root: &mut Byml, flags: &HashMap<u64, String>) -> Result<bool> {
    each_placed(root, flags, |actor, hash, flag| {
        let presence = actor.as_mut_map()?.get_mut(checks::PRESENCE);
        let presence = presence.with_context(|| format!("{hash} isn't gated"))?;
        let name = field::FLAG_NAME.get().into();
        (presence.as_mut_map()?).insert(name, Byml::String(flag.as_str().into()));
        Ok(())
    })
}

/// `edit` on each placement in `root`, a map's doc, that `by` names by its
/// hash. Whether it names any.
fn each_placed<T>(
    root: &mut Byml,
    by: &HashMap<u64, T>,
    mut edit: impl FnMut(&mut Byml, u64, &T) -> Result<()>,
) -> Result<bool> {
    let mut changed = false;
    for actor in checks::actors_mut(root)? {
        if let Some((hash, to)) = checks::hash_of(actor).and_then(|h| Some((h, by.get(&h)?))) {
            edit(actor, hash, to)?;
            changed = true;
        }
    }
    Ok(changed)
}

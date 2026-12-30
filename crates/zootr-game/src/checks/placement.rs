//! One placed actor's fields, changed or made anew. Reading them is
//! `zootr-raw`'s.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlMap};
pub use zootr_raw::placement::*;

use crate::known::field;

/// The Bool each placement [`take_out`] takes out waits on. Every seed adds
/// it to GameData and nothing sets it: a placement waiting on a flag the
/// game doesn't know stands (live, 2026-12-15).
pub const NEVER: &str = "ZootrNever";

/// The field a placement waits in to stand.
pub const PRESENCE: &str = "Presence";

/// Marks a placement whose collision is in its map's baked tiles.
pub const BAKED: &str = "Bakeable";

/// A logic group's entry: placement `hash` as its graph's node `id` at
/// `path`.
pub fn referring(id: &str, path: &str, hash: u64) -> Byml {
    Byml::from_iter([
        ("Id", Byml::from(id)),
        ("Path", path.into()),
        (field::REFERENCE.get(), Byml::U64(hash)),
    ])
}

/// Placement `from`'s link to `to`. An event finds an anchor by name only
/// among those its actor links.
pub fn linking(from: u64, to: u64) -> Byml {
    let reference = field::REFERENCE.get();
    Byml::from_iter([
        ("Dst", Byml::U64(to)),
        (GYAML, reference.into()),
        ("Name", reference.into()),
        ("Src", Byml::U64(from)),
    ])
}

/// Each logic group's references in the Banc `root`.
pub fn references_mut(root: &mut Byml) -> Result<impl Iterator<Item = &mut Vec<Byml>>> {
    let groups = root.as_mut_map()?.get_mut(field::AI_GROUPS.get());
    let groups = groups.context("no logic groups")?.as_mut_array()?;
    Ok(
        (groups.iter_mut()).filter_map(|g| match g.as_mut_map().ok()?.get_mut("References") {
            Some(Byml::Array(refs)) => Some(refs),
            _ => None,
        }),
    )
}

/// Adds `new` to each of `root`'s lists of placements that come and go
/// together holding `with`: the game's own maps list every placement a logic
/// group names with the rest of its group, and one left out hangs the map's
/// load.
pub fn stand_together(root: &mut Byml, with: u64, new: u64) -> Result<()> {
    for list in together_mut(root)? {
        let at = |h: u64| list.binary_search_by_key(&h, |b| b.as_int().unwrap_or(0));
        if let (Ok(_), Err(to)) = (at(with), at(new)) {
            list.insert(to, Byml::U64(new));
        }
    }
    Ok(())
}

/// `root`'s lists of placements that come and go together, each sorted.
fn together_mut(root: &mut Byml) -> Result<impl Iterator<Item = &mut Vec<Byml>>> {
    let keys = [field::SIMULTANEOUS_GROUPS, field::FAR_DELETE_GROUPS].map(|k| k.get());
    let lists = (root.as_mut_map()?.iter_mut()).filter(move |(k, _)| keys.contains(&k.as_str()));
    let lists = lists.filter_map(|(_, v)| v.as_mut_array().ok()).flatten();
    Ok(lists.filter_map(|l| l.as_mut_array().ok()))
}

/// `root`'s list `key`, made if it has none.
pub fn list_mut<'a>(root: &'a mut Byml, key: &str) -> Result<&'a mut Vec<Byml>> {
    let list = (root.as_mut_map()?.entry(key.into())).or_insert_with(|| Byml::Array(Vec::new()));
    Ok(list.as_mut_array()?)
}

/// [`actors`], to change.
pub fn actors_mut(root: &mut Byml) -> Result<&mut [Byml]> {
    Ok(actor_list(root)?.map_or(&mut [], Vec::as_mut_slice))
}

/// Swap every string value `from` in `map` for `to`, keys left as they
/// are. Returns how many.
pub fn swap_strings(map: &mut BymlMap, from: &str, to: &str) -> usize {
    fn walk(b: &mut Byml, from: &str, to: &str) -> usize {
        match b {
            Byml::String(s) if s.as_str() == from => {
                *s = to.into();
                1
            }
            Byml::Map(m) => m.values_mut().map(|v| walk(v, from, to)).sum(),
            Byml::Array(a) => a.iter_mut().map(|v| walk(v, from, to)).sum(),
            _ => 0,
        }
    }
    map.values_mut().map(|v| walk(v, from, to)).sum()
}

/// A point as `x,y,z`, to a tenth.
pub fn xyz(p: [f32; 3]) -> String {
    format!("{:.1},{:.1},{:.1}", p[0], p[1], p[2])
}

/// The placement of step `k` copied from placement `of`. Step 0 is the
/// placement itself.
pub const fn copy_hash(of: u64, k: usize) -> u64 {
    match k {
        0 => of,
        // splitmix64, so a copy landing on another placement's hash is
        // vanishingly unlikely.
        k => {
            let mut z = of ^ (k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }
    }
}

/// The most steps a holder is placed as, each a copy of its own.
const STEPS: usize = 16;

/// Every placement that may stand for `of`: its own, then each step's.
pub fn copies(of: u64) -> Vec<u64> {
    (0..STEPS).map(|k| copy_hash(of, k)).collect()
}

/// Give a copied placement its own hash, in each field that holds it.
pub fn rehash(actor: &mut Byml, hash: u64) -> Result<()> {
    let map = actor.as_mut_map()?;
    map.insert("Hash".into(), Byml::U64(hash));
    let phive = map.get_mut("Phive").and_then(|p| p.as_mut_map().ok());
    let placement = phive.and_then(|p| p.get_mut("Placement")?.as_mut_map().ok());
    if let Some(p) = placement.filter(|p| p.contains_key("ID")) {
        p.insert("ID".into(), Byml::U64(hash));
    }
    Ok(())
}

/// Swap each hash `to` names for its new one, wherever `root`, a map's doc,
/// holds it: the placement, what links to it, and the logic groups and
/// sorted lists that name it.
pub fn rename(root: &mut Byml, to: &HashMap<u64, u64>) -> Result<()> {
    fn walk(b: &mut Byml, to: &HashMap<u64, u64>) {
        match b {
            Byml::U64(h) => *h = to.get(h).copied().unwrap_or(*h),
            Byml::Map(m) => m.values_mut().for_each(|v| walk(v, to)),
            Byml::Array(a) => a.iter_mut().for_each(|v| walk(v, to)),
            _ => {}
        }
    }
    if to.is_empty() {
        return Ok(());
    }
    walk(root, to);
    for list in together_mut(root)? {
        list.sort_by_key(|b| b.as_int().unwrap_or(0));
    }
    Ok(())
}

/// Gives `actor` a Presence on `flag`, read lazily, so never mid-open.
/// Negated, it stands only while the flag is unset.
pub fn gate(actor: &mut Byml, flag: &str, negated: bool) -> Result<()> {
    presence(actor, flag, negated, true)
}

/// [`gate`], read eagerly: for a placement a logic module's group names
/// that may be away at load. A lazy gate read false there hangs the load
/// with Link nearby, and an eager one still swaps live (2026-12-16).
pub fn gate_eager(actor: &mut Byml, flag: &str, negated: bool) -> Result<()> {
    presence(actor, flag, negated, false)
}

fn presence(actor: &mut Byml, flag: &str, negated: bool, lazy: bool) -> Result<()> {
    let map = actor.as_mut_map()?;
    ensure!(!map.contains_key(PRESENCE), "{flag}: already gated");
    let mut presence = BymlMap::default();
    presence.insert(field::FLAG_NAME.get().into(), Byml::String(flag.into()));
    presence.insert(field::IS_CHECK_LAZY.get().into(), Byml::Bool(lazy));
    presence.insert(field::IS_NEGATION.get().into(), Byml::Bool(negated));
    map.insert(PRESENCE.into(), Byml::Map(presence));
    Ok(())
}

/// A new placement of `gyaml` at `at`, turned by `turn`, with `more`
/// fields beside. `hash`, which no placement of the game's has, is its
/// Phive id and its SRT hash too.
pub fn placement(gyaml: &str, hash: u64, at: Byml, turn: Byml, more: Vec<(&str, Byml)>) -> Byml {
    let id = Byml::from_iter([("ID", Byml::U64(hash))]);
    let own = [
        (GYAML, Byml::from(gyaml)),
        ("Hash", Byml::U64(hash)),
        ("Phive", Byml::from_iter([("Placement", id)])),
        ("SRTHash", Byml::U32(hash as u32)),
        (TRANSLATE, at),
        (ROTATE, turn),
    ];
    Byml::from_iter(own.into_iter().chain(more))
}

/// `[x, y, z]` as a placement's `Translate`, `Rotate` or `Scale`.
pub fn triple(v: [f32; 3]) -> Byml {
    Byml::Array(v.map(Byml::Float).to_vec())
}

/// Takes `actor` out of its map, whatever it stood on before. It stays
/// placed, since logic graphs, groups and links name it by hash.
pub fn take_out(actor: &mut Byml) -> Result<()> {
    actor.as_mut_map()?.remove(PRESENCE);
    gate(actor, NEVER, false)
}

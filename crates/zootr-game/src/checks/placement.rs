//! One placed actor's fields: read, changed, or made anew.

use anyhow::{Result, ensure};
use ounce_formats::{Byml, BymlMap, Fields};

use crate::known::field;

/// The actor a placement places.
pub const GYAML: &str = "Gyaml";
/// A placement's own params.
pub const DYNAMIC: &str = "Dynamic";
/// Where a placement stands, `[x, y, z]`.
pub const TRANSLATE: &str = "Translate";
/// How much a placement scales its model on each axis, `[x, y, z]`: none
/// where it's missing.
pub const SCALE: &str = "Scale";
/// The Bool each placement [`take_out`] takes out waits on. Every seed adds
/// it to GameData and nothing sets it: a placement waiting on a flag the
/// game doesn't know stands (live, 2026-12-15).
pub const NEVER: &str = "ZootrNever";

/// The placements of the map `root`.
pub fn actors(root: &Byml) -> Result<&[Byml]> {
    match root.as_map()?.get("Actors") {
        Some(actors) => Ok(actors.as_array()?),
        None => Ok(&[]),
    }
}

/// [`actors`], to change.
pub fn actors_mut(root: &mut Byml) -> Result<&mut [Byml]> {
    match root.as_mut_map()?.get_mut("Actors") {
        Some(actors) => Ok(actors.as_mut_array()?),
        None => Ok(&mut []),
    }
}

/// The text of `map`'s field `key`, if it has one.
pub fn str_field<'a>(map: &'a Byml, key: &str) -> Option<&'a str> {
    map.text(key)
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

/// The dungeon room `actor` names, if it names one.
pub fn room_of(actor: &Byml) -> Option<u32> {
    let room = actor
        .look(DYNAMIC)?
        .look(field::DEFAULT_DUNGEON_ROOM_INDEX)?;
    room.as_int().ok()
}

/// The hash that names a placement, or an entry of the save's tables.
pub fn hash_of(actor: &Byml) -> Option<u64> {
    actor.look("Hash")?.as_int::<u64>().ok()
}

/// A `[x, y, z]` field, like `Translate`.
pub fn vec3(actor: &Byml, key: &str) -> Option<[f32; 3]> {
    let v = actor.look(key)?.as_array().ok()?;
    let f = |i: usize| v.get(i)?.as_float().ok();
    Some([f(0)?, f(1)?, f(2)?])
}

/// A placement's links to others, or none.
pub fn links(actor: &Byml) -> &[Byml] {
    list(actor, "Links")
}

/// The placement a link leads to.
pub fn dst(link: &Byml) -> Option<u64> {
    link.look("Dst")?.as_int().ok()
}

/// The placements `actor` links to, in order.
pub fn linked(actor: &Byml) -> impl Iterator<Item = u64> {
    links(actor).iter().filter_map(dst)
}

/// What a logic group runs, or nothing.
pub fn references(group: &Byml) -> &[Byml] {
    list(group, "References")
}

/// The placement a group's reference `r` names.
pub fn reference(r: &Byml) -> Option<u64> {
    r.look("Reference")?.as_int().ok()
}

/// The list `key` of `map`, empty where it has none.
fn list<'a>(map: &'a Byml, key: &str) -> &'a [Byml] {
    let list = map.look(key).and_then(|l| l.as_array().ok());
    list.unwrap_or_default()
}

/// Distance on the ground plane, ignoring height.
pub fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Distance in space, height included.
pub fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    flat(a, b).hypot(a[1] - b[1])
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
    ensure!(!map.contains_key("Presence"), "{flag}: already gated");
    let mut presence = BymlMap::default();
    presence.insert(field::FLAG_NAME.get().into(), Byml::String(flag.into()));
    presence.insert(field::IS_CHECK_LAZY.get().into(), Byml::Bool(lazy));
    presence.insert(field::IS_NEGATION.get().into(), Byml::Bool(negated));
    map.insert("Presence".into(), Byml::Map(presence));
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
        ("Rotate", turn),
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
    actor.as_mut_map()?.remove("Presence");
    gate(actor, NEVER, false)
}

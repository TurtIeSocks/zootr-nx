//! One placed actor's fields, read.

use anyhow::Result;
use ounce_formats::{Byml, Fields};

use crate::key::Key;

/// The dungeon room a placement names.
const ROOM: Key = Key(0x09dc_969f_9e7e_e42d);

/// The actor a placement places.
pub const GYAML: &str = "Gyaml";
/// A placement's own params.
pub const DYNAMIC: &str = "Dynamic";
/// Where a placement stands, `[x, y, z]`.
pub const TRANSLATE: &str = "Translate";
/// How a placement is turned about each axis, `[x, y, z]`: unturned where
/// it's missing.
pub const ROTATE: &str = "Rotate";
/// How much a placement scales its model on each axis, `[x, y, z]`: none
/// where it's missing.
pub const SCALE: &str = "Scale";
/// A placement's own name field.
pub const LABEL: &str = "Name";

/// The placements of the map `root`.
pub fn actors(root: &Byml) -> Result<&[Byml]> {
    match root.as_map()?.get("Actors") {
        Some(actors) => Ok(actors.as_array()?),
        None => Ok(&[]),
    }
}

/// [`actors`], to add to or drop from: `None` where the map lists none.
pub fn actor_list(root: &mut Byml) -> Result<Option<&mut Vec<Byml>>> {
    match root.as_mut_map()?.get_mut("Actors") {
        Some(actors) => Ok(Some(actors.as_mut_array()?)),
        None => Ok(None),
    }
}

/// The text of `map`'s field `key`, if it has one.
pub fn str_field<'a>(map: &'a Byml, key: &str) -> Option<&'a str> {
    map.text(key)
}

/// The dungeon room `actor` names, if it names one.
pub fn room_of(actor: &Byml) -> Option<u32> {
    ROOM.of(actor.look(DYNAMIC)?)?.as_int().ok()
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

/// Whether `link` is a `Reference` one.
pub fn is_reference(link: &Byml) -> bool {
    str_field(link, LABEL) == Some("Reference")
}

/// The placements `actor`'s `Reference` links name, in link order.
pub fn referred(actor: &Byml) -> impl Iterator<Item = u64> {
    (links(actor).iter())
        .filter(|l| is_reference(l))
        .filter_map(dst)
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
pub fn list<'a>(map: &'a Byml, key: &str) -> &'a [Byml] {
    let list = map.look(key).and_then(|l| l.as_array().ok());
    list.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_with_no_actors_has_none() {
        assert!(actors(&Byml::Map(Default::default())).unwrap().is_empty());
        assert!(actors(&Byml::Bool(true)).is_err());
    }

    #[test]
    fn links_are_read_in_order_and_one_with_no_end_is_passed() {
        let to = |hash: u64| Byml::from_iter([("Dst", Byml::U64(hash))]);
        let list = Byml::Array(vec![to(7), Byml::Map(Default::default()), to(3)]);
        let actor = Byml::from_iter([("Links", list)]);
        assert_eq!(linked(&actor).collect::<Vec<_>>(), [7, 3]);
        assert_eq!(linked(&to(1)).count(), 0);
    }
}

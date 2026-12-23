//! Goron City's doors from Death Mountain Trail and from the crater, read as
//! plain as the city's other doors. `goron_door` writes them so.

use anyhow::{Context, Result};
use oot_api::{Holds, Placement};
use ounce_formats::Byml;

use crate::checks::{DYNAMIC, hash_of};
use crate::known::{Name, field, scene};

/// The doors into the city, in each age's trail map, then each age's
/// crater map.
pub const DOORS: [Placement; 4] = [
    Placement::DMTGoronCityChildDoor,
    Placement::DMTGoronCityAdultDoor,
    Placement::DMCGoronCityChildDoor,
    Placement::DMCGoronCityAdultDoor,
];

/// The fields that boot its first-visit scenes, which the other doors lack.
pub const SCENES: [&Name; 4] = [
    field::INIT_EVENT_NAME,
    field::INIT_EVENT_FLAG,
    field::ADD_EVENT_NAME,
    field::ADD_EVENT_FLAG,
];

/// `actor` made plain if it's one of [`DOORS`]: the generic leave, and no
/// first-visit scene. Returns whether it was.
pub fn plain(actor: &mut Byml) -> Result<bool> {
    if !hash_of(actor).is_some_and(|h| DOORS.holds(h)) {
        return Ok(false);
    }
    let dynamic = (actor.as_mut_map()?)
        .get_mut(DYNAMIC)
        .context("a door with no Dynamic")?
        .as_mut_map()?;
    for key in SCENES {
        let key: &str = key;
        dynamic.remove(key);
    }
    let leave = Byml::String(scene::SY_BANC_CHANGE_GO.get().into());
    dynamic.insert(field::FIRST_EVENT_NAME.get().into(), leave);
    Ok(true)
}

/// A plain copy of `actor` if it's one of the doors, so what reads the
/// vanilla maps reads them as the seed writes them.
pub fn plain_copy(actor: &Byml) -> Result<Option<Byml>> {
    if !hash_of(actor).is_some_and(|h| DOORS.holds(h)) {
        return Ok(None);
    }
    let mut copy = actor.clone();
    plain(&mut copy)?;
    Ok(Some(copy))
}

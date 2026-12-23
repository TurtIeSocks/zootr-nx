//! An actor's physics, read from its pack: the controller set that lists
//! its rigid bodies and its shapes.

use anyhow::Result;
use ounce_formats::{Byml, BymlMap};
use ounce_romfs::{ActorPack, Romfs, pack_file};

use crate::key::{Field, Key};
use crate::params::follow;

/// The physics an actor's params name.
const PHYSICS: Key = Key(0x9ff1_0857_ea87_b1ab);
/// The controller set a physics file names.
const CONTROLLER_SET: Key = Key(0xe70f_5724_3f31_deb0);
/// A set's rigid bodies, a name and a file each.
pub const RIGID_BODIES: Key = Key(0x7685_4625_4d51_17a3);
/// A set's shapes, a name and a file each.
pub const SHAPES: Key = Key(0x2705_cc13_aa09_9f34);
/// The file an entry of either names.
pub const FILE: Key = Key(0x539b_7326_5db7_2ca4);
/// The shape a rigid body's file names.
pub const BODY_SHAPE: Key = Key(0xceab_fe5e_d065_82a5);

/// An entry's own name in a controller set's lists.
pub const ENTRY_NAME: &str = "Name";

/// The entries of the array under `key`, none when there is none.
pub fn array<F: Field>(map: &BymlMap, key: F) -> impl Iterator<Item = &Byml> + use<'_, F> {
    (key.find(map).and_then(|v| v.as_array().ok()).into_iter()).flatten()
}

/// The maps among them.
pub fn maps<F: Field>(map: &BymlMap, key: F) -> impl Iterator<Item = &BymlMap> + use<'_, F> {
    array(map, key).filter_map(|v| v.as_map().ok())
}

/// An actor's pack, its actor param and its physics' controller set.
pub struct Physics {
    pub pack: ActorPack,
    pub param: BymlMap,
    pub set: BymlMap,
}

/// `actor`'s [`Physics`], or `None` when it has no pack, no physics or no
/// controller set in its pack.
pub fn physics_of(romfs: &Romfs, actor: &str) -> Result<Option<Physics>> {
    if !romfs.root().join(pack_file(actor)).exists() {
        return Ok(None);
    }
    let pack = ActorPack::load(romfs, actor)?;
    let Some(param) = pack.actor_param()? else {
        return Ok(None);
    };
    let Some(physics) = follow(&pack, &param, PHYSICS)? else {
        return Ok(None);
    };
    let Some(set) = CONTROLLER_SET.text(&physics) else {
        return Ok(None);
    };
    let set = pack.resolve(set)?;
    Ok(set.map(|set| Physics { pack, param, set }))
}

/// The file of the entry named `name` in the controller set's `list`.
pub fn entry<'a>(set: &'a BymlMap, list: Key, name: &str) -> Option<&'a str> {
    maps(set, list)
        .find(|e| ENTRY_NAME.text(e) == Some(name))
        .and_then(|e| FILE.text(e))
}

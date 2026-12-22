//! The packs of the items a seed makes. The dump has none of them: each
//! item's own module builds its pack, and a new item is a line here.

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};

use crate::keys::KeyModes;
use crate::settings::NewGame;
use crate::{
    beans, bombchu_bags, bronze_scale, door_keys, foreign, hunt, key_tints, magic, map_copies,
    power_bracelet, rocs_feather, silver, souls, starter_bags,
};

/// `item`'s pack, for a holder that shows or stands in for it: a key copy
/// or another player's item the seed builds, or the dump's.
pub(crate) fn item_pack(romfs: &Romfs, item: &str, new_game: &NewGame) -> Result<ActorPack> {
    let modes = new_game.key_modes();
    if let Some(pack) = made_pack(romfs, item, &modes)? {
        return Ok(pack);
    }
    match foreign::pack(romfs, item, &new_game.foreign, &modes)? {
        Some(pack) => Ok(pack),
        None => ActorPack::load(romfs, item),
    }
}

/// `item`'s pack as the seed writes it, if the seed builds it (a key or map
/// copy, a Bombchu Bag, a silver rupee copy, the Kokiri Wallet, a
/// boss's soul, a building's key, the Magic Meter): the dump doesn't have it.
pub fn made_pack(romfs: &Romfs, item: &str, modes: &KeyModes) -> Result<Option<ActorPack>> {
    if let Some(pack) = key_tints::copy_pack(romfs, item, modes)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = map_copies::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = bombchu_bags::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = silver::items::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = hunt::piece::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = starter_bags::wallet_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = beans::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = power_bracelet::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = bronze_scale::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = rocs_feather::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = souls::copy_pack(romfs, item, modes)? {
        return Ok(Some(pack));
    }
    if let Some(pack) = door_keys::copy_pack(romfs, item)? {
        return Ok(Some(pack));
    }
    magic::meter::copy_pack(romfs, item)
}

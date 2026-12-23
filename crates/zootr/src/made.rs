//! The packs of the items a seed makes. The dump has none of them: each
//! item's own module builds its pack, and a new item is a line here.

use std::ops::Deref;

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};

use crate::foreign::Foreign;
use crate::keys::KeyModes;
use crate::settings::NewGame;
use crate::{
    beans, bombchu_bags, bronze_scale, door_keys, foreign, hunt, key_tints, magic, map_copies,
    power_bracelet, rocs_feather, silver, souls, starter_bags,
};

/// What a seed's items are built from: its new game, and the items standing
/// in for other players' and the traps. It reads as its new game.
pub struct Items<'a> {
    new_game: &'a NewGame,
    foreign: &'a [Foreign],
}

impl<'a> Items<'a> {
    pub fn new(new_game: &'a NewGame, foreign: &'a [Foreign]) -> Self {
        Self { new_game, foreign }
    }

    /// `item`'s pack, for a holder that shows or stands in for it: a key
    /// copy or another player's item the seed builds, or the dump's.
    pub(crate) fn pack(&self, romfs: &Romfs, item: &str) -> Result<ActorPack> {
        let modes = KeyModes::of(self);
        if let Some(pack) = made_pack(romfs, item, &modes)? {
            return Ok(pack);
        }
        match foreign::pack(romfs, item, self.foreign, &modes)? {
            Some(pack) => Ok(pack),
            None => ActorPack::load(romfs, item),
        }
    }
}

impl Deref for Items<'_> {
    type Target = NewGame;

    fn deref(&self) -> &NewGame {
        self.new_game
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

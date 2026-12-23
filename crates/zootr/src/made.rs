//! The packs of the items a seed makes. The dump has none of them: each
//! item's own module builds its pack, and a new item is a line here.

use std::ops::Deref;

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};

use crate::foreign::Foreign;
use crate::keys::KeyModes;
use crate::known::Name;
use crate::paint::Look;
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

/// Every look whose copies keep their host's mesh, with the one copy it
/// paints where another look shares its prefix (`None`: any number). A
/// copy's model has no heights row of its own, so it measures as its host
/// ([`measured_as`]): on the ActorInfo box the copy's row carries, a key
/// sank a quarter metre into its plank and the Bronze Scale into the
/// ground. Roc's Feather and the Small Bombchu Bag carry meshes of their
/// own, which `probe heights` measures as the seed writes them.
static PAINTED: [(&Look, Option<usize>); 11] = [
    (&key_tints::SMALL_LOOK, None),
    (&key_tints::BOSS_LOOK, None),
    // A ring measures as the small key, as tall as the ring and centred
    // where it is ([`key_tints::rings`]).
    (&key_tints::RING_LOOK, None),
    (&bronze_scale::LOOK, None),
    (&power_bracelet::LOOK, None),
    (&magic::meter::LOOK, None),
    (&silver::items::LOOK, None),
    (&foreign::CLASS_LOOK, None),
    (&door_keys::LOOK, None),
    (&bombchu_bags::LOOKS[1], Some(2)),
    (&bombchu_bags::LOOKS[2], Some(3)),
];

/// The model a copy's model `model` measures as: the host it paints,
/// whose mesh it keeps. `None` for any other model.
pub(crate) fn measured_as(model: &str) -> Option<&'static Name> {
    let numbered = |n: &str| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit());
    (PAINTED.iter())
        .find(|(look, only)| match only {
            Some(n) => look.name(*n) == model,
            None => model.strip_prefix(look.copy).is_some_and(numbered),
        })
        .map(|(look, _)| look.host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::heights::{self, Kind, Role, Shown};

    /// Each painted copy measures as a host the heights table read from
    /// its mesh.
    #[test]
    fn every_painted_copy_measures_as_its_hosts_mesh() {
        let Some(_romfs) = dev_dump() else { return };
        for (look, only) in &PAINTED {
            let copy = look.name(only.unwrap_or(1));
            let host = measured_as(&copy).unwrap_or_else(|| panic!("{copy} measures as itself"));
            assert_eq!(host, look.host, "{copy}");
            let shown = Shown {
                model: format!("{host}.{host}"),
                archives: Vec::new(),
                role: Role::Rest,
            };
            let kind = heights::rows(&shown).0;
            assert!(
                matches!(kind, Some(Kind::Mesh | Kind::Skinned)),
                "{copy} as {host}: {kind:?}"
            );
        }
    }

    /// The bags share a prefix, and the Small's bomb is a Bombchu, a mesh
    /// of its own: only the Medium and Large measure as their bomb bags.
    #[test]
    fn only_the_bags_that_keep_their_mesh_measure_as_it() {
        let Some(_romfs) = dev_dump() else { return };
        let bags = &crate::bombchu_bags::LOOKS;
        assert_eq!(measured_as(&bags[0].name(1)), None);
        assert_eq!(measured_as(&bags[1].name(2)), Some(bags[1].host));
        assert_eq!(measured_as(&bags[2].name(3)), Some(bags[2].host));
    }
}

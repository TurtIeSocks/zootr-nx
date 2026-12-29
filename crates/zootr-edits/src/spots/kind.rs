//! What kind of thing holds a check, for the map's icons.

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::Spot;
use crate::checks::{self, ItemCheck};
use crate::settings::{At, DungeonRewards, Setting};
use crate::{cows, gifts, pickups, scrubs, shops};

/// What holds a check, as the map draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
pub enum CheckKind {
    Chest,
    Pot,
    Crate,
    Rock,
    Grass,
    Bush,
    Tree,
    Hive,
    /// A butterfly that turns into what it holds.
    Butterfly,
    /// A fairy that gives what it holds at a touch.
    Fairy,
    Cow,
    /// A sign Link reads.
    Sign,
    Scrub,
    Shop,
    /// A heart piece lying in the world.
    Heart,
    BossHeart,
    /// An enemy whose first defeat drops what it holds.
    Enemy,
    Skulltula,
    SilverRupee,
    /// A small key lying in the world, or a thief's.
    Key,
    Song,
    /// A dungeon's reward: a stone or a medallion.
    Reward,
    /// A minigame's prize.
    Prize,
    /// Something someone gives.
    Gift,
    /// Anything else lying in the world.
    Item,
}

/// The kind of `c`'s holder.
pub fn of(c: &ItemCheck) -> CheckKind {
    use pickups::*;
    if gifts::is_prize(c) {
        return CheckKind::Prize;
    }
    if scrubs::of(c).is_some() {
        return CheckKind::Scrub;
    }
    if shops::is_shop(c) {
        return CheckKind::Shop;
    }
    if cows::is_cow(c) {
        return CheckKind::Cow;
    }
    if crate::signs::is_sign(c) {
        return CheckKind::Sign;
    }
    if crate::fairies::is_fairy(c) {
        return CheckKind::Fairy;
    }
    if let Some(k) = kind_of(c) {
        return match k {
            k if *k == POTS || *k == FLYING_POTS => CheckKind::Pot,
            k if *k == CRATES => CheckKind::Crate,
            k if *k == ROCKS => CheckKind::Rock,
            k if *k == GRASS => CheckKind::Grass,
            k if *k == BUSHES => CheckKind::Bush,
            k if *k == TREES => CheckKind::Tree,
            k if *k == HIVES => CheckKind::Hive,
            k if *k == BUTTERFLIES => CheckKind::Butterfly,
            k if foes::all().any(|f| f == k) => CheckKind::Enemy,
            k if *k == SKULLTULAS => CheckKind::Skulltula,
            k if *k == FREESTANDING => CheckKind::Heart,
            k if *k == BOSS_HEARTS => CheckKind::BossHeart,
            k if *k == SILVER => CheckKind::SilverRupee,
            k if *k == LOOSE_KEYS || *k == FORTRESS_KEYS => CheckKind::Key,
            _ => CheckKind::Item,
        };
    }
    if let Some(g) = gifts::of(c) {
        return match g.setting {
            Some(At::On(Setting::Songs)) => CheckKind::Song,
            Some(at) if at == DungeonRewards::Anywhere.at() => CheckKind::Reward,
            _ => CheckKind::Gift,
        };
    }
    match checks::is_chest(&c.holder) {
        true => CheckKind::Chest,
        false => CheckKind::Item,
    }
}

/// Each of `spots` without a kind, from its check with every kind dealt:
/// a seed's from before kinds were kept.
pub fn fill(romfs: &Romfs, spots: &mut [Spot]) -> Result<()> {
    if spots.iter().all(|s| s.kind.is_some()) {
        return Ok(());
    }
    let new_game = crate::start_edits::new_game(&crate::settings::every_shuffle())?;
    let kinds: HashMap<u64, CheckKind> = (crate::holders::roster::dealt(romfs, &new_game)?.iter())
        .map(|c| (c.hash, of(c)))
        .collect();
    for s in spots.iter_mut().filter(|s| s.kind.is_none()) {
        s.kind = kinds.get(&s.hash).copied();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// With every kind of check dealt, every kind holds some.
    #[test]
    fn every_dealt_check_has_its_holder_s_kind() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = crate::start_edits::new_game(&crate::settings::every_shuffle()).unwrap();
        let mut count: BTreeMap<CheckKind, usize> = BTreeMap::new();
        for c in crate::holders::roster::dealt(&romfs, &new_game).unwrap() {
            *count.entry(of(&c)).or_default() += 1;
        }
        for kind in [
            CheckKind::Chest,
            CheckKind::Pot,
            CheckKind::Crate,
            CheckKind::Rock,
            CheckKind::Grass,
            CheckKind::Bush,
            CheckKind::Tree,
            CheckKind::Hive,
            CheckKind::Butterfly,
            CheckKind::Enemy,
            CheckKind::Fairy,
            CheckKind::Cow,
            CheckKind::Sign,
            CheckKind::Scrub,
            CheckKind::Shop,
            CheckKind::Song,
            CheckKind::Reward,
            CheckKind::Prize,
            CheckKind::Gift,
            CheckKind::Heart,
            CheckKind::BossHeart,
            CheckKind::Skulltula,
            CheckKind::SilverRupee,
            CheckKind::Key,
            CheckKind::Item,
        ] {
            assert!(count.contains_key(&kind), "no {kind:?}: {count:?}");
        }
    }
}

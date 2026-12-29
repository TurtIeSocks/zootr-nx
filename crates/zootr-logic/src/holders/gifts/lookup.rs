//! Which checks are gifts, and the gift behind a check.

use std::collections::HashMap;

use oot_api::Check;

use super::{GIFTS, Gift};
use crate::checks::{Filler, ItemCheck, event_check};
use crate::flows;
use crate::known::{ItemName, item};
use crate::settings::{At, DungeonRewards, Frogs, Setting};

/// The settings of the gifts whose pay is a [`Filler`].
const THANKS: [At; 3] = [
    At::On(Setting::Beggar),
    At::On(Setting::FishermansHat),
    Frogs::All.at(),
];

/// The gifts a scene hands over.
pub fn of_scene(scene: &str) -> Vec<&'static Gift> {
    GIFTS.iter().filter(|g| g.flow == scene).collect()
}

/// The first gift a flow or scene hands over.
pub fn first_of(flow: &str) -> Option<&'static Gift> {
    GIFTS.iter().find(|g| g.flow == flow)
}

/// The eight bosses' gifts and Rauru's: the three Spiritual Stones and the
/// six medallions.
pub fn dungeon_rewards() -> impl Iterator<Item = &'static Gift> {
    GIFTS.iter().filter(|g| g.is_dungeon_reward())
}

/// Whether `item` is a Spiritual Stone or a medallion.
pub fn is_dungeon_reward(item: &ItemName) -> bool {
    dungeon_rewards().any(|g| g.item == item)
}

impl Gift {
    /// Whether it's one of [`dungeon_rewards`].
    pub fn is_dungeon_reward(&self) -> bool {
        self.setting == Some(DungeonRewards::Anywhere.at())
    }
}

/// One check per gift.
pub fn checks() -> Vec<ItemCheck> {
    GIFTS
        .iter()
        .map(|g| ItemCheck {
            filler: g
                .setting
                .filter(|s| THANKS.contains(s))
                .map(|_| Filler::Thanks),
            ..event_check(flows::rel(g.flow), g.area, g.hash(), g.giver.into(), g.item)
        })
        .collect()
}

/// The gift behind `check`, if it is one.
pub fn of(check: &ItemCheck) -> Option<&'static Gift> {
    by_hash(check.hash)
}

/// The gift whose [`Gift::hash`] is `hash`. Indexed once: a gift's hash
/// spells out its flow, call and item, and the fill asks for every check of
/// every seed.
pub fn by_hash(hash: u64) -> Option<&'static Gift> {
    static INDEX: std::sync::LazyLock<HashMap<u64, &'static Gift>> =
        std::sync::LazyLock::new(|| GIFTS.iter().map(|g| (g.hash(), g)).collect());
    INDEX.get(&hash).copied()
}

/// The Treasure Chest Game's final prize chest, by placement hash.
const TREASURE_GAME_PRIZE_CHEST: Check = Check::MarketTreasureChestGameReward;

/// Dampe's chest that holds the Hookshot, then the one with the heart piece.
pub const HOOKSHOT_CHEST: Check = Check::GraveyardDampeRaceHookshotChest;
pub const HEART_CHEST: Check = Check::GraveyardDampeRaceHeartPieceChest;

/// The minigame chests that are checks, by placement hash: the Treasure
/// Chest Game's heart piece, then Dampe's two. Every other chest whose event
/// starts `MiniGame_` stays vanilla. Gifts in all but where they're placed,
/// since a chest of the game can't turn into a substitute one.
pub const PRIZE_CHESTS: [u64; 3] = [
    TREASURE_GAME_PRIZE_CHEST.hash(),
    HOOKSHOT_CHEST.hash(),
    HEART_CHEST.hash(),
];

/// Whether `check` is one of [`PRIZE_CHESTS`].
pub fn is_prize(check: &ItemCheck) -> bool {
    PRIZE_CHESTS.contains(&check.hash)
}

/// What the merchant check `hash` asks in the vanilla game, if it's one.
pub fn sale_price(hash: u64) -> Option<i32> {
    by_hash(hash)?.vanilla_price()
}

/// Weird Egg ✅, Malon's.
pub fn weird_egg() -> &'static Gift {
    (GIFTS.iter().find(|g| g.item == item::WEIRD_EGG)).expect("Malon's egg is a gift")
}

/// The item `check` holds in play when it's Weird Egg ✅: the cucco. Her
/// check is only in play with NPC gifts on, where nothing hatches.
pub fn in_play(check: &ItemCheck) -> Option<&'static ItemName> {
    of(check)
        .is_some_and(is_weird_egg)
        .then_some(item::ALARM_CUCCO)
}

/// Whether `gift` is Weird Egg ✅.
pub fn is_weird_egg(gift: &Gift) -> bool {
    gift.item == item::WEIRD_EGG
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// [`by_hash`] holds one gift per hash.
    #[test]
    fn no_two_gifts_share_a_hash() {
        needs_names!();
        let hashes: HashSet<u64> = GIFTS.iter().map(Gift::hash).collect();
        assert_eq!(hashes.len(), GIFTS.len());
    }
}

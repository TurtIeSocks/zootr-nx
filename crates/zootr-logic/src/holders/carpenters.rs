//! The carpenters' four cells in the Gerudo Fortress: who is jailed in each,
//! who guards him, and what each part of it sets. The card is what freeing
//! them earns. What a seed changes of the quest is `carpenters`', what each
//! cell's checks need `logic::carpenters`'.

use std::sync::LazyLock;

use oot_api::{Ability, Check, Placement, SageOfSpirit, Step};

use crate::checks::ItemCheck;
use crate::keys;
use crate::known::{ActorName, EntryName, FlagName, ItemName, actor, entry, field, flag, item};
use crate::settings::{self, GerudoFortress, NewGame, Setting, Words};

/// What the Gerudo give.
pub const CARD: &ItemName = item::TOKEN_GERUDO;

/// One cell: its carpenter, his thief and her key, the door and what lies
/// inside, and the flags the rescue sets.
pub struct Cell {
    /// The cell's number, 1 to 4, which its thief's call and key carry.
    pub n: usize,
    /// The carpenter jailed here, and his placement in the cell (which
    /// the table's test checks every other placement against).
    pub carpenter: &'static ActorName,
    /// The word that asks his soul.
    pub soul: Ability,
    #[cfg_attr(not(test), allow(dead_code))]
    pub placement: Placement,
    /// The thief guarding him, by placement, and the flow entry that runs
    /// as she falls and moves her key to her.
    pub thief: Placement,
    pub thief_call: &'static EntryName,
    /// Whether she also carries her key as a drop, which a seed moving the
    /// keys clears, so the one key she gives is the seed's.
    pub carries: bool,
    /// The key she carries, by actor.
    pub key: &'static ItemName,
    /// The door's shutter, whose placement keys the cell's door Bool in
    /// [`flag::IS_CHAIN_LOCK_DOOR_OPEN`].
    pub shutter: Placement,
    /// The pot inside the cell.
    pub pot: Check,
    /// True once he's freed; the cell's logic then deletes him, and the
    /// valley camp shows his escaped copy.
    pub saved: &'static FlagName,
    /// True once his thief is beaten; she never spawns again.
    pub beaten: &'static FlagName,
    /// True once his door first opens.
    pub opened: &'static FlagName,
    /// Whether reaching the cell takes the Hookshot. The 1 Torch Jail opens
    /// off the fortress floor; the other three are up on the walls.
    pub hookshot: bool,
}

impl Cell {
    /// The Bool the cell's key sets once taken.
    pub fn key_taken(&self) -> String {
        format!(
            "{}.{}{:02}",
            flag::IS_GET_SMALL_KEY_GERUDO_FORTRESS,
            field::SMALL_KEY,
            self.n
        )
    }
}

/// The four cells, numbered as their thieves' keys are.
pub const CELLS: [Cell; settings::CELLS] = [
    Cell {
        n: 1,
        carpenter: actor::NPC_HYLIA_013_ADULT,
        soul: Ability::SoulIchiro,
        placement: Placement::GFCell1Carpenter,
        thief: Placement::GFCell1Thief,
        thief_call: entry::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF01,
        carries: true,
        key: item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_01,
        shutter: Placement::GFCell1Shutter,
        pot: Check::GFHideout2TorchJailPot3,
        saved: flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_013_ADULT,
        beaten: flag::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF_NPC_HYLIA_013_ADULT,
        opened: flag::GERUDO_FORTRESS_IS_AFTER_HELP_CARPENTER_NPC_HYLIA_013_ADULT,
        hookshot: false,
    },
    Cell {
        n: 2,
        carpenter: actor::NPC_HYLIA_014_ADULT,
        soul: Ability::SoulJiro,
        placement: Placement::GFCell2Carpenter,
        thief: Placement::GFCell2Thief,
        thief_call: entry::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF02,
        carries: true,
        key: item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_02,
        shutter: Placement::GFCell2Shutter,
        pot: Check::GFHideout3TorchJailPot,
        saved: flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_014_ADULT,
        beaten: flag::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF_NPC_HYLIA_014_ADULT,
        opened: flag::GERUDO_FORTRESS_IS_AFTER_HELP_CARPENTER_NPC_HYLIA_014_ADULT,
        hookshot: true,
    },
    Cell {
        n: 3,
        carpenter: actor::NPC_HYLIA_015_ADULT,
        soul: Ability::SoulSabooro,
        placement: Placement::GFCell3Carpenter,
        thief: Placement::GFCell3Thief,
        thief_call: entry::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF03,
        carries: false,
        key: item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_03,
        shutter: Placement::GFCell3Shutter,
        pot: Check::GFHideout1TorchJailPot3,
        saved: flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_015_ADULT,
        beaten: flag::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF_NPC_HYLIA_015_ADULT,
        opened: flag::GERUDO_FORTRESS_IS_AFTER_HELP_CARPENTER_NPC_HYLIA_015_ADULT,
        hookshot: true,
    },
    Cell {
        n: 4,
        carpenter: actor::NPC_HYLIA_016_ADULT,
        soul: Ability::SoulShiro,
        placement: Placement::GFCell4Carpenter,
        thief: Placement::GFCell4Thief,
        thief_call: entry::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF04,
        carries: true,
        key: item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_04,
        shutter: Placement::GFCell4Shutter,
        pot: Check::GFHideout4TorchJailPot1,
        saved: flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_016_ADULT,
        beaten: flag::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF_NPC_HYLIA_016_ADULT,
        opened: flag::GERUDO_FORTRESS_IS_AFTER_HELP_CARPENTER_NPC_HYLIA_016_ADULT,
        hookshot: true,
    },
];

/// The Spirit quest's step once the four are free, which the clear event
/// moves it to: past it the guards stand down.
pub const CLEARED: Step = SageOfSpirit::Step02;

/// The cell whose thief carries `key`, a Fortress key actor.
pub fn cell_of_key(key: &str) -> Option<&'static Cell> {
    CELLS.iter().find(|c| *c.key == *key)
}

/// The thieves that carry their key, by placement hash. The third carries
/// none: its key is only the one the flow moves.
pub static CARRYING: LazyLock<Vec<u64>> = LazyLock::new(|| {
    CELLS
        .iter()
        .filter(|c| c.carries)
        .map(|c| c.thief.hash())
        .collect()
});

/// Whether `check` is a thief's own drop, which a seed with Fortress keys
/// clears and checks the placed key for instead.
pub fn is_carried(check: &ItemCheck) -> bool {
    CARRYING.contains(&check.hash) && keys::is_key(&check.item)
}

/// Whether `check` is the thief's of a cell `mode` frees, her drop or the
/// key the flow moves to her: she never stands, so neither is a check
/// (the maintainer's call, 2026-11-27).
pub fn freed_thief(check: &ItemCheck, mode: GerudoFortress) -> bool {
    let cell = CELLS.iter().find(|c| c.thief == check.hash);
    let cell = cell.or_else(|| cell_of_key(&check.item));
    cell.is_some_and(|c| !mode.jails(c.n))
}

/// Whether Link can hold the card with a carpenter still jailed, or free
/// the four and not get it: in a randomizer, or with the card from the
/// start. Otherwise the four and the card come together, and the fortress
/// and the valley are the game's own.
pub fn apart(new_game: &NewGame) -> bool {
    new_game.randomized || new_game.start.owned().contains(CARD)
}

/// Whether a new game with `on` starts with the card in hand: every cell
/// freed leaves nobody to earn it from. With the gifts shuffled it's in the
/// pool instead ([`pooled`]), as in Ship.
pub fn card_in_hand(on: &Words) -> bool {
    on.has(GerudoFortress::Freed) && !on.has(Setting::NpcGifts)
}

/// The card, when `on` shuffles it with no clear event to check: an item of
/// the pool with no check of its own.
pub fn pooled(on: &Words) -> Option<&'static ItemName> {
    (on.has(GerudoFortress::Freed) && on.has(Setting::NpcGifts)).then_some(CARD)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::scan;
    use crate::game::dev_dump;
    use crate::holders::pickups;
    use crate::known::area;
    use crate::placed::Map;
    use crate::vocab::Item;
    use ounce_formats::vec3::flat;

    #[test]
    fn the_card_and_the_carpenters_come_apart_in_a_randomizer_or_with_it_held() {
        needs_names!();
        let vanilla = NewGame::default();
        assert!(!apart(&vanilla));
        assert!(apart(&NewGame {
            randomized: true,
            ..NewGame::default()
        }));
        assert!(apart(&NewGame {
            start: crate::starting::Start::of(&[Item::GerudoCard]),
            ..NewGame::default()
        }));
    }

    #[test]
    fn each_mode_jails_its_cells() {
        let carpenters = |mode: GerudoFortress| -> Vec<&ActorName> {
            CELLS
                .iter()
                .filter(|c| mode.jails(c.n))
                .map(|c| c.carpenter)
                .collect()
        };
        assert_eq!(carpenters(GerudoFortress::Normal).len(), 4);
        assert_eq!(
            carpenters(GerudoFortress::Fast),
            [actor::NPC_HYLIA_013_ADULT]
        );
        assert!(carpenters(GerudoFortress::Freed).is_empty());
        assert_eq!(
            [
                GerudoFortress::Normal,
                GerudoFortress::Fast,
                GerudoFortress::Freed
            ]
            .map(GerudoFortress::jailed),
            [4, 1, 0]
        );
    }

    #[test]
    fn the_cells_are_numbered_in_order() {
        for (i, c) in CELLS.iter().enumerate() {
            assert_eq!(c.n, i + 1);
        }
    }

    /// Each placement in `CELLS` is what it says, in the adult fortress: the
    /// carpenter, the thief, the door and the pot, and the door and pot
    /// within a few metres of the carpenter.
    #[test]
    fn every_cell_names_its_own_placements() {
        let Some(romfs) = dev_dump() else { return };
        let placed = Map::open(&romfs, crate::known::map::GERUDO_FORTRESS_ADULT)
            .unwrap()
            .placements();
        let at = |hash: u64| {
            let p = placed.iter().find(|p| p.hash == Some(hash));
            p.unwrap_or_else(|| panic!("no placement {hash}"))
        };
        for c in &CELLS {
            let carpenter = at(c.placement.hash());
            assert_eq!(carpenter.name, c.carpenter.get(), "cell {}", c.n);
            assert!(
                at(c.thief.hash())
                    .name
                    .starts_with(actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF.get()),
                "{}",
                c.n
            );
            // Neither a door nor a pot has a known name of its own.
            assert!(
                at(c.shutter.hash()).name.contains("SwitchShutter"),
                "{}",
                c.n
            );
            assert!(at(c.pot.hash()).name.contains("Pot"), "{}", c.n);
            for near in [c.shutter.hash(), c.pot.hash()] {
                let d = flat(carpenter.pose.at, at(near).pose.at);
                assert!(d < 6.0, "cell {}: {} is {d} m from him", c.n, near);
            }
        }
    }

    #[test]
    fn four_keys_are_checks_and_three_thieves_carry_one() {
        let Some(romfs) = dev_dump() else { return };
        let found = pickups::FORTRESS_KEYS.checks(&romfs).unwrap();
        assert_eq!(found.len(), 4);
        for c in &found {
            assert_eq!(c.holder, pickups::THIEF);
            assert_eq!(c.area, area::GERUDO_FORTRESS);
            assert!(c.presence.is_none() && keys::is_key(&c.item));
            assert!(pickups::is_pickup(c));
        }
        let mut items: Vec<_> = found.iter().map(|c| c.item).collect();
        items.sort();
        items.dedup();
        assert_eq!(items.len(), 4);
        let carried: Vec<_> = scan(&romfs)
            .unwrap()
            .into_iter()
            .filter(is_carried)
            .collect();
        let mut hashes: Vec<_> = carried.iter().map(|c| c.hash).collect();
        hashes.sort();
        let mut all = CARRYING.clone();
        all.sort();
        assert_eq!(hashes, all);
        assert!(
            carried
                .iter()
                .all(|c| c.holder.contains(&**field::GERUDO_THIEF))
        );
    }
}

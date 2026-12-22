//! The carpenters quest in the Gerudo Fortress: four carpenters jailed in
//! four cells, each behind a thief who carries the key to his door. Beating
//! her and opening the door frees him, and the fourth freed plays the clear
//! event: the card, the guards standing down, the valley bridge.
//!
//! [`CELLS`] is the one table every part reads. A mode ([`GerudoFortress`])
//! decides which cells start jailed ([`jailed`]); every other cell starts as
//! the vanilla rescue leaves it ([`start`]).
//!
//! - [`rescue`]: the carpenters take part in every quest step, so a jailed
//!   one is rescued at any step (issue #550).
//! - [`start`]: the new game's state for each freed cell.
//! - [`guards`]: the card stands the guards down however Link gets it.
//! - [`valley`]: the bridge and the valley follow the clear event.
//! - [`keys`]: the thieves' keys as checks, and as copies.
//! - [`logic`]: what each cell's checks need.

use std::collections::BTreeSet;

use anyhow::Result;
use oot_api::{Check, Placement, SageOfSpirit, Step, placement};
use ounce_formats::{ModBuilder, Romfs};

use crate::checks::Drop;
use crate::flows::Rewrites;
use crate::known::{Name, actor, flag, flow};
use crate::settings::{FORTRESS_FREED, GerudoFortress, NPC_GIFTS, NewGame};

pub mod guards;
pub(crate) mod keys;
pub(crate) mod logic;
mod rescue;
pub(crate) mod start;
pub(crate) mod valley;

pub use guards::CARD;

/// One cell: its carpenter, his thief and her key, the door and what lies
/// inside, and the flags the rescue sets.
pub struct Cell {
    /// The cell's number, 1 to 4, which its thief's call and key carry.
    pub n: usize,
    /// The carpenter jailed here, and his placement in the cell (which
    /// the table's test checks every other placement against).
    pub carpenter: &'static Name,
    #[cfg_attr(not(test), allow(dead_code))]
    pub placement: Placement,
    /// The thief guarding him, by placement, and the flow entry that runs
    /// as she falls and moves her key to her.
    pub thief: Placement,
    pub thief_call: &'static Name,
    /// Whether she also carries her key as a drop, which a seed moving the
    /// keys clears, so the one key she gives is the seed's.
    pub carries: bool,
    /// The key she carries, by actor.
    pub key: &'static Name,
    /// The door's shutter, whose placement keys the cell's door Bool in
    /// [`flag::IS_CHAIN_LOCK_DOOR_OPEN`].
    pub shutter: Placement,
    /// The pot inside the cell.
    pub pot: Check,
    /// True once he's freed; the cell's logic then deletes him, and the
    /// valley camp shows his escaped copy.
    pub saved: &'static Name,
    /// True once his thief is beaten; she never spawns again.
    pub beaten: &'static Name,
    /// True once his door first opens.
    pub opened: &'static Name,
    /// Whether reaching the cell takes the Hookshot. The 1 Torch Jail opens
    /// off the fortress floor; the other three are up on the walls.
    pub hookshot: bool,
}

impl Cell {
    /// The Bool the cell's key sets once taken.
    pub fn key_taken(&self) -> String {
        keys::taken(self.n)
    }
}

/// The four cells, numbered as their thieves' keys are.
pub const CELLS: [Cell; 4] = [
    Cell {
        n: 1,
        carpenter: actor::NPC_HYLIA_013_ADULT,
        placement: placement!(9866222048459639395),
        thief: placement!(3350876166368957251),
        thief_call: flow::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF01,
        carries: true,
        key: actor::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_01,
        shutter: placement!(3863558049542520938),
        pot: Check::GFHideout2TorchJailPot3,
        saved: flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_013_ADULT,
        beaten: flag::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF_NPC_HYLIA_013_ADULT,
        opened: flag::GERUDO_FORTRESS_IS_AFTER_HELP_CARPENTER_NPC_HYLIA_013_ADULT,
        hookshot: false,
    },
    Cell {
        n: 2,
        carpenter: actor::NPC_HYLIA_014_ADULT,
        placement: placement!(7927735019387187870),
        thief: placement!(3233425834948791513),
        thief_call: flow::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF02,
        carries: true,
        key: actor::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_02,
        shutter: placement!(12201947902126135747),
        pot: Check::GFHideout3TorchJailPot,
        saved: flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_014_ADULT,
        beaten: flag::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF_NPC_HYLIA_014_ADULT,
        opened: flag::GERUDO_FORTRESS_IS_AFTER_HELP_CARPENTER_NPC_HYLIA_014_ADULT,
        hookshot: true,
    },
    Cell {
        n: 3,
        carpenter: actor::NPC_HYLIA_015_ADULT,
        placement: placement!(12805708668838722693),
        thief: placement!(18433860338868908771),
        thief_call: flow::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF03,
        carries: false,
        key: actor::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_03,
        shutter: placement!(13654920463841843247),
        pot: Check::GFHideout1TorchJailPot3,
        saved: flag::GERUDO_FORTRESS_SAVED_NPC_HYLIA_015_ADULT,
        beaten: flag::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF_NPC_HYLIA_015_ADULT,
        opened: flag::GERUDO_FORTRESS_IS_AFTER_HELP_CARPENTER_NPC_HYLIA_015_ADULT,
        hookshot: true,
    },
    Cell {
        n: 4,
        carpenter: actor::NPC_HYLIA_016_ADULT,
        placement: placement!(5615021988618946450),
        thief: placement!(13730570727502202323),
        thief_call: flow::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF04,
        carries: true,
        key: actor::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_04,
        shutter: placement!(13796324535605592497),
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

/// The cell Gerudo Fortress Fast leaves jailed, as Ship does: the 1 Torch
/// Jail, the one off the fortress floor.
const ONE_TORCH_JAIL: usize = 1;

/// Whether `cell` starts jailed under `mode`.
pub fn jailed(mode: GerudoFortress, cell: &Cell) -> bool {
    match mode {
        GerudoFortress::Normal => true,
        GerudoFortress::Fast => cell.n == ONE_TORCH_JAIL,
        GerudoFortress::Freed => false,
    }
}

/// How many cells start jailed under `mode`: the thief checks and keys
/// it keeps in the pool.
pub fn jailed_count(mode: GerudoFortress) -> usize {
    CELLS.iter().filter(|c| jailed(mode, c)).count()
}

/// The cell whose thief carries `key`, a Fortress key actor.
pub fn cell_of_key(key: &str) -> Option<&'static Cell> {
    CELLS.iter().find(|c| *c.key == *key)
}

/// Whether Link can hold the card with a carpenter still jailed, or free
/// the four and not get it: in a randomizer, or with the card from the
/// start. Otherwise the four and the card come together, and the fortress
/// and the valley are the game's own.
pub fn apart(new_game: &NewGame) -> bool {
    new_game.randomized || new_game.start.owned().contains(&CARD.get())
}

/// Whether a new game with `on` starts with the card in hand: every cell
/// freed leaves nobody to earn it from. With the gifts shuffled it's in the
/// pool instead ([`pooled`]), as in Ship.
pub fn card_in_hand(on: &BTreeSet<String>) -> bool {
    on.contains(FORTRESS_FREED) && !on.contains(NPC_GIFTS)
}

/// The card, when `on` shuffles it with no clear event to check: an item of
/// the pool with no check of its own.
pub fn pooled(on: &BTreeSet<String>) -> Option<&'static str> {
    (on.contains(FORTRESS_FREED) && on.contains(NPC_GIFTS)).then(|| CARD.get())
}

/// The flow edits a seed makes once they're [`apart`]: the card stands the guards down, the
/// valley's talk follows the clear event, and the head carpenter's intro
/// never puts the guards back on watch. The intro's ask comes after the
/// valley's, which points his flow's every read of the quest elsewhere.
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites, drops: &DropMap) -> Result<()> {
    guards::stand_down(romfs, rewrites, drops)?;
    valley::flows(romfs, rewrites)?;
    guards::never_back(romfs, rewrites)
}

/// The files a seed writes once they're [`apart`], beside the flows and maps: the carpenters
/// in every quest step, and the valley's bridge, navmesh, schedule and map
/// picture.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    rescue::write(builder)?;
    valley::write(romfs, builder)
}

type DropMap = std::collections::HashMap<u64, Drop>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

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
            start: crate::starting::Start::of(&["gerudo-card"]),
            ..NewGame::default()
        }));
    }

    #[test]
    fn each_mode_jails_its_cells() {
        let carpenters = |mode| -> Vec<&Name> {
            CELLS
                .iter()
                .filter(|c| jailed(mode, c))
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
            .map(jailed_count),
            [4, 1, 0]
        );
    }

    #[test]
    fn the_cells_are_numbered_in_order() {
        for (i, c) in CELLS.iter().enumerate() {
            assert_eq!(c.n, i + 1);
        }
    }

    #[test]
    fn every_cell_holds_its_own_carpenter() {
        for c in &CELLS {
            assert_eq!(c.placement.actor, c.carpenter.0, "cell {}", c.n);
        }
    }

    /// Each placement in `CELLS` is what it says, in the adult fortress:
    /// the thief, the door and the pot, and the door and pot within a few
    /// metres of the carpenter.
    #[test]
    fn every_cell_names_its_own_placements() {
        let Some(romfs) = dev_dump() else { return };
        let placed =
            crate::warp::placements_in(&romfs, crate::known::map::GERUDO_FORTRESS_ADULT).unwrap();
        let at = |hash: u64| {
            let p = placed.iter().find(|p| p.hash == Some(hash));
            p.unwrap_or_else(|| panic!("no placement {hash}"))
        };
        let apart = |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).hypot(a[2] - b[2]);
        for c in &CELLS {
            let carpenter = at(c.placement.hash);
            assert!(
                at(c.thief.hash)
                    .name
                    .starts_with(actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF.get()),
                "{}",
                c.n
            );
            // Neither a door nor a pot has a known name of its own.
            assert!(at(c.shutter.hash).name.contains("SwitchShutter"), "{}", c.n);
            assert!(at(c.pot.hash()).name.contains("Pot"), "{}", c.n);
            for near in [c.shutter.hash, c.pot.hash()] {
                let d = apart(carpenter.pose.at, at(near).pose.at);
                assert!(d < 6.0, "cell {}: {} is {d} m from him", c.n, near);
            }
        }
    }
}

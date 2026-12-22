//! The new game's state for each cell its mode frees: what the vanilla
//! rescue leaves behind, nothing invented.
//!
//! | State | What it does |
//! |---|---|
//! | `beaten` | his thief never spawns, and her floor key only with it unset |
//! | the key taken | her key never spawns on the floor |
//! | `opened` | the cell's logic sees the door already opened |
//! | `saved` | the cell's logic deletes him, and the valley camp shows his escaped copy |
//! | the door Bool | the lock is gone on load and the door pushes open |
//!
//! The counts follow: freed cells helped, and the rest still to free, so
//! the last rescue plays the clear event as in the game. Gerudo Fortress
//! Freed also starts with the clear event's results, and with the head
//! carpenter's intro played: it asks Link to free the four.

use std::collections::BTreeSet;

use anyhow::{Context, Result};

use super::{CELLS, CLEARED, Cell, card_in_hand, jailed};
use crate::gamedata::GameData;
use crate::known::{Name, field, flag, flow};
use crate::presets::all;
use crate::settings::GerudoFortress;

/// The carpenters counted freed, and those still to free.
const HELPED: &Name = field::GERUDO_FORTRESS_MEET_FOUR_CARPENTER_NUM_OF_CARPENTER_HELPED;
const LEFT: &Name = field::GERUDO_FORTRESS_MEET_FOUR_CARPENTER_NUM_OF_CARPENTER_HELPED_02;

/// The edits a new game under `mode` makes: each freed cell's state, the
/// counts, and under Freed the clear event's results and the head
/// carpenter's intro. Nothing under Normal.
pub fn edits(gd: &GameData, mode: GerudoFortress) -> Result<Vec<String>> {
    let freed: Vec<&Cell> = CELLS.iter().filter(|c| !jailed(mode, c)).collect();
    if freed.is_empty() {
        return Ok(Vec::new());
    }
    let mut edits = Vec::new();
    for cell in &freed {
        edits.extend(all([cell.beaten, cell.opened, cell.saved], "true"));
        edits.push(format!("{}=true", cell.key_taken()));
        edits.push(format!("#{:08x}=true", door(gd, cell)?));
    }
    edits.push(format!("{HELPED}={}", freed.len()));
    edits.push(format!("{LEFT}={}", CELLS.len() - freed.len()));
    if freed.len() == CELLS.len() {
        edits.extend(cleared());
        edits.extend(introduced());
    }
    Ok(edits)
}

/// The quest steps a new game with `on` moves, as `(challenge, step)`: with
/// the card in hand, the step the clear event moves it to. A step moved by
/// the opening, not a save edit, stands the guards down with it. With the
/// card in the pool they watch until Link finds it ([`super::guards`]).
pub fn progress(on: &BTreeSet<String>) -> Vec<(String, String)> {
    match card_in_hand(on) {
        true => vec![(flow::SAGE_OF_SPIRIT.to_string(), CLEARED.name().to_owned())],
        false => Vec::new(),
    }
}

/// What the clear event leaves beside the quest step: the first guard off
/// her post, the event played, and each spot the guards throw Link from
/// passed.
fn cleared() -> Vec<String> {
    let mut edits = vec![
        format!(
            "{}=false",
            field::GERUDO_FORTRESS_NPC_GERUDO_001_IS_IN_FIRST_PLACE
        ),
        format!("{}=true", super::valley::played()),
    ];
    edits.extend(all(
        [
            flag::GERUDO_FORTRESS_WARP_POINT01_CLEAR_EVENT,
            flag::GERUDO_FORTRESS_WARP_POINT02_CLEAR_EVENT,
            flag::GERUDO_FORTRESS_WARP_POINT03_CLEAR_EVENT,
            flag::GERUDO_FORTRESS_WARP_POINT04_CLEAR_EVENT,
        ],
        "true",
    ));
    edits
}

/// What the head carpenter's intro, stopping Link in front of the fortress,
/// leaves: the valley's logic deletes the area that starts it once he has
/// introduced the Gerudo, and his reaction to Cojiro is on. Its own played
/// flag doesn't stop it.
fn introduced() -> [String; 2] {
    [
        format!(
            "{}=true",
            flag::GERUDO_VALLEY_NPC_HYLIA_012_ADULT_GARUDO_INTRODUCE
        ),
        format!(
            "{}=false",
            flag::GET_SWORD_BIG_GORON_OYAKATA_ADULT_UNREACT_COJIRO
        ),
    ]
}

/// `cell`'s door Bool, which the game sets as its lock breaks: its
/// shutter's open flag.
fn door(gd: &GameData, cell: &Cell) -> Result<u32> {
    crate::keys::doors::open_flag(gd, cell.shutter.hash).with_context(|| format!("cell {}", cell.n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::settings::{FORTRESS_FAST, FORTRESS_FREED, NPC_GIFTS};

    fn load() -> Option<GameData> {
        dev_dump().map(|romfs| GameData::load(&romfs).unwrap())
    }

    #[test]
    fn normal_starts_with_nothing_freed() {
        let Some(gd) = load() else { return };
        assert!(edits(&gd, GerudoFortress::Normal).unwrap().is_empty());
    }

    #[test]
    fn fast_frees_all_but_the_one_torch_jail() {
        let Some(gd) = load() else { return };
        let edits = edits(&gd, GerudoFortress::Fast).unwrap();
        for cell in &CELLS {
            let freed = edits.contains(&format!("{}=true", cell.saved));
            assert_eq!(freed, !jailed(GerudoFortress::Fast, cell), "{}", cell.n);
        }
        assert!(edits.contains(&format!("{HELPED}=3")));
        assert!(edits.contains(&format!("{LEFT}=1")));
        assert!(!edits.contains(&format!("{}=true", super::super::valley::played())));
        assert!(introduced().iter().all(|e| !edits.contains(e)));
    }

    #[test]
    fn freed_frees_every_cell_and_plays_the_clear_event() {
        let Some(gd) = load() else { return };
        let edits = edits(&gd, GerudoFortress::Freed).unwrap();
        for cell in &CELLS {
            for f in [cell.beaten, cell.opened, cell.saved] {
                assert!(edits.contains(&format!("{f}=true")), "{f}");
            }
            assert!(edits.contains(&format!("{}=true", cell.key_taken())));
        }
        assert!(edits.contains(&format!("{HELPED}=4")));
        assert!(edits.contains(&format!("{LEFT}=0")));
        assert!(edits.contains(&format!("{}=true", super::super::valley::played())));
        assert!(introduced().iter().all(|e| edits.contains(e)));
    }

    #[test]
    fn the_guards_stand_down_from_the_start_only_with_the_card_in_hand() {
        needs_names!();
        let moved = |on: &[&str]| progress(&on.iter().map(|&i| i.to_owned()).collect());
        assert!(moved(&[]).is_empty() && moved(&[FORTRESS_FAST]).is_empty());
        let cleared = [(flow::SAGE_OF_SPIRIT.to_string(), CLEARED.name().to_owned())];
        assert_eq!(moved(&[FORTRESS_FREED]), cleared);
        assert!(moved(&[FORTRESS_FREED, NPC_GIFTS]).is_empty());
    }

    /// Each door Bool is its own, found by its shutter, and they're the
    /// ones the cells were seen opening by live (2026-11-28).
    #[test]
    fn each_door_flag_is_found_by_its_shutter() {
        let Some(gd) = load() else { return };
        let doors: Vec<u32> = CELLS.iter().map(|c| door(&gd, c).unwrap()).collect();
        assert_eq!(doors, [0xd19eea2d, 0x8521f437, 0x14c93196, 0x5048b586]);
        for d in doors {
            assert_eq!(gd.kind(d), Some("Bool"), "{d:08x}");
        }
    }

    #[test]
    fn the_start_edits_apply_to_the_game() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc =
            ounce_formats::BymlDoc::parse(&romfs.read(crate::gamedata::PATH).unwrap()).unwrap();
        for mode in [GerudoFortress::Fast, GerudoFortress::Freed] {
            crate::presets::apply(&gd, &mut doc.root, &edits(&gd, mode).unwrap()).unwrap();
        }
    }

    /// A freed cell's `saved` and `beaten` are what the rescue flow sets
    /// for him (it names each by an argument, so the flag map resolves
    /// them): a start never invents a state of its own.
    #[test]
    fn a_freed_cell_is_left_as_the_rescue_leaves_it() {
        let Some(g) = crate::flagmap::Graph::dev() else {
            return;
        };
        let rescue = flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER.get();
        for cell in &CELLS {
            for f in [cell.saved, cell.beaten] {
                let node = g.find(&format!("state:{f}")).unwrap();
                let writers = g.writers(node);
                assert!(
                    writers.edges.iter().any(|e| e.file.contains(rescue)),
                    "the rescue never sets {f}"
                );
            }
        }
    }

    /// The intro's edits are values the head carpenter's own flow writes:
    /// a start never invents a state of its own.
    #[test]
    fn the_intro_is_left_as_the_head_carpenter_leaves_it() {
        let Some(g) = crate::flagmap::Graph::dev() else {
            return;
        };
        let carpenter = crate::known::actor::NPC_HYLIA_012_ADULT.get();
        for edit in introduced() {
            let (name, value) = edit.split_once('=').unwrap();
            let node = g.find(&format!("state:{name}")).unwrap();
            let writers = g.writers(node);
            assert!(
                writers.edges.iter().any(|e| e.file.contains(carpenter)
                    && e.label.ends_with(&format!("= {value}"))),
                "the head carpenter never sets {edit}"
            );
        }
    }
}

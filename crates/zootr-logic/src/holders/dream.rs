//! The Dream World's checks: the Boss Rush rest room's ten chests, and what
//! breaks in the rooms the Hall of Fallen Foes fights its rematches in.
//! Each is a check only with its own setting.

use crate::checks::{ItemCheck, is_chest};
use crate::holders::pickups::{CRATES, GRASS, Kind, POTS, REMIX};
use crate::known::map;
use crate::placed;
use crate::settings::{GerudoFortress, NewGame, Setting};

/// The kinds whose Dream World placements are checks.
pub const KINDS: [&Kind; 3] = [&POTS, &CRATES, &GRASS];

/// Whether Banc file `file` is the Dream World's.
pub fn is_file(file: &str) -> bool {
    file.starts_with(REMIX)
}

/// Whether `check` is in the Dream World.
pub fn is_check(check: &ItemCheck) -> bool {
    is_file(&check.file)
}

/// Whether `check`, a placed actor that holds a drop, stays the game's: an
/// enemy of the Dream World, or a pot there no kind counts.
pub fn is_left(check: &ItemCheck) -> bool {
    is_check(check) && !is_chest(&check.holder)
}

/// Whether `new_game` deals `check`, as far as the Dream World goes: every
/// check elsewhere, the rest room's chests with Boss Rush Chests, and what
/// breaks with Dream World Breakables (its kind's own setting is
/// [`crate::holders::pickups::dealt`]'s to ask). The Gerudo Thief's room
/// opens once Link has beaten a thief outside, so with every cell freed
/// nobody stands to beat and its room never opens.
pub fn dealt(check: &ItemCheck, new_game: &NewGame) -> bool {
    if !is_check(check) {
        return true;
    }
    if is_chest(&check.holder) {
        return new_game.on.has(Setting::BossRushChests);
    }
    let thieves = *map::GERUDO_THIEF_STAGE == *placed::map_of(&check.file);
    new_game.on.has(Setting::DreamBreakables)
        && !(thieves && new_game.gerudo_fortress == GerudoFortress::Freed)
}

/// Whether `kind` counts its placements in Banc file `file`: outside the
/// Dream World every kind does, in it only [`KINDS`].
pub fn counts(kind: &Kind, file: &str) -> bool {
    !is_file(file) || KINDS.contains(&kind)
}

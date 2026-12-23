//! The hook patch: our code in the game, written as the files a mod is made of
//! ([`patch`]), and its offsets carried to another build of the game ([`port`]).

use zootr_content::menu_slots;
#[cfg(test)]
use zootr_game::known;
use zootr_game::{game, gamedata};
use zootr_ids::progressive;
use zootr_logic::return_start;

pub mod patch;
pub mod port;

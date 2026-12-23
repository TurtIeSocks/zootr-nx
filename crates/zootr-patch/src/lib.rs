//! The hook patch: our code in the game, written as the files a mod is made of
//! ([`patch`]), and its offsets carried to another build of the game ([`port`]).

use zootr_content::menu_slots;
use zootr_game::{game, gamedata, known};
use zootr_ids::{progressive, settings};
use zootr_logic::return_start;

pub mod patch;
pub mod port;

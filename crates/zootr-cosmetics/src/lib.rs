//! How the game sounds and looks beyond what a seed deals: its music and
//! sound effects, the colors the player picks, and the models a player brings.

use zootr_content::{ageless, paint};
#[cfg(test)]
use zootr_game::actors;
use zootr_game::{copies, game, known, n, paths, pictures, progress, rng, textures, vision};

pub mod audio;
pub mod colors;
pub mod model;
pub mod season;

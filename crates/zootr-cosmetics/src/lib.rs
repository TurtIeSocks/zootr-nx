//! How the game sounds and looks beyond what a seed deals: its music and
//! sound effects, the colors the player picks, and the models a player brings.

use zootr_content::{ageless, paint};
use zootr_game::{
    actors, checks, copies, game, known, n, paths, pictures, progress, rng, textures, vision,
};

pub mod audio;
pub mod colors;
pub mod lights;
mod modded;
pub mod model;
pub mod season;

/// Whether a name a mod's or a model's file gives (a texture, a model) is a
/// plain file name, so the path made from it stays in its folder.
fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':', '\0'])
}

/// A spoiler's section: `title`, then a line for each of `rows`, its key and
/// what it says, the keys as wide as the widest. Nothing without rows.
fn section<'a>(title: &str, rows: impl Iterator<Item = (&'a str, String)>) -> String {
    let rows: Vec<_> = rows.collect();
    let width = rows.iter().map(|(key, _)| key.len()).max().unwrap_or(0);
    let lines = (rows.iter()).map(|(key, says)| format!("  {key:<width$}  {says}\n"));
    match rows.is_empty() {
        true => String::new(),
        false => format!("\n{title}\n{}", lines.collect::<String>()),
    }
}

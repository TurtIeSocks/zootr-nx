//! The overnight sweep: every spot of a seed triggered on a target with a bridge,
//! each given a verdict, round after round.

mod clock;
pub mod drills;
pub mod gauntlet;
pub mod judge;
pub mod ledger;
mod mates;
pub mod melody;
pub mod night;
pub mod photo;
pub mod plan;
pub mod report;
pub mod resume;
mod rows;
mod shop;
pub mod spot;
mod ticks;
pub mod verdict;
mod watch;
mod wield;

use anyhow::Result;
use ounce_romfs::Romfs;
use zootr_content::hunt::piece;
use zootr_content::made::Wanted;
use zootr_edits::silver;
use zootr_game::gamedata::{self, GameData, got_flag};
use zootr_game::known;
use zootr_ids::settings::{Hunt, SilverRupees};

/// The game's GameData by name, and what a seed adds to it for each item of
/// our own ([`with_ours`]).
pub fn game_data(romfs: &Romfs) -> Result<GameData> {
    with_ours(GameData::named(romfs)?, romfs)
}

/// `gd` with the flag or count the save keeps each item of our own under,
/// by name. A seed holds only those it deals.
fn with_ours(mut gd: GameData, romfs: &Romfs) -> Result<GameData> {
    let mut counts = silver::ints(SilverRupees::Shuffled);
    let hunt = Hunt::new(Hunt::TOTAL, Hunt::NEEDED)?;
    counts.extend(piece::ints(Some(hunt)));
    gd.adopt(GameData::edited(romfs, |root| {
        Wanted::every().game_data(root)?;
        gamedata::add_valued_ints(root, &counts)
    })?);
    known::ours().for_each(|item| gd.learn(&got_flag(item)));
    counts.iter().for_each(|(count, _)| gd.learn(count));
    Ok(gd)
}

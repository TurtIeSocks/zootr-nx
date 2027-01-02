//! The randomizer's options, described once so any UI can render them.

use std::collections::BTreeSet;

use anyhow::Result;
use serde_json::Value;
use zootr_game::worded::Worded;

use crate::known::ItemName;
use crate::starting;
use crate::vocab::Item;

mod access;
mod ammo;
mod archipelago;
mod choices;
mod def;
mod difficulty;
mod drops;
mod effective;
mod every;
pub mod favorites;
mod filler;
mod fit;
mod gives;
mod goal_choices;
mod hunt;
mod ids;
mod needs;
mod new_game;
mod number;
mod pick;
mod saved;
mod schema;
mod silver;
pub mod skip;
mod trials;
pub mod tricks;
mod upgrade;
pub mod words;
pub use access::past_rauru;
pub use access::{
    AdultJabu, AdultStory, CELLS, ChildStory, DoorOfTime, GerudoFortress, OpenForest,
};
pub use ammo::{Sizes, StandInRupee, UnusableAmmo};
pub use archipelago::Archipelago;
pub use choices::{
    Beans, Bombchus, BossEntrances, BossKeys, ChestSize, Dogs, DungeonEntrances, DungeonKeys,
    DungeonRewards, Enemies, EnemyOdds, FortressKeys, Frogs, HintClarity, HintDistribution,
    IceTrapNames, IceTraps, KEYED, KeyMode, KeyRings, LinksPocket, Logic, MapsCompasses, SHOPS,
    Scrubs, ShopSlots, SilverRupees, StartingAge, StoneHints,
};
pub(crate) use def::pick_of;
pub use def::{Choice, Given, Kind, SettingDef};
pub use difficulty::{Difficulty, Percent};
pub(crate) use drops::{BREAKABLE_WEIGHTS, DROP_AMMO, ENEMY_WEIGHTS};
pub use drops::{DropPick, Drops, Source};
pub(crate) use effective::with_picks;
use effective::{chosen, chosen_or, randomized_in};
pub use effective::{forced, randomized, roll_age};
pub use every::every_shuffle;
pub use filler::{Brings, Fillers};
pub use fit::{barred, fit_bottles, fit_start};
use gives::gives;
pub use gives::{ABILITIES, unshuffled};
pub use goal_choices::{Bridge, GanonsBossKey, GoalPreset, Trials, WinCondition};
pub use hunt::{Hunt, PIECE_WORD};
pub use ids::{FILLERS, PACKS, Setting, TOKEN_REWARDS};
pub use needs::{Requires, Subject};
use needs::{and_unless, any_of, in_randomizer, requires, short, unless, waits};
pub use new_game::{DoorSong, NewGame};
pub use number::{BIG_POES, CUCCOS, snap};
pub(crate) use number::{number_moved, number_of};
pub(crate) use pick::picks;
pub use pick::{At, Pick};
pub use saved::{Id, Settings};
pub use schema::ENEMY_KINDS;
pub use schema::place::{self, GROUPS, Place, Role};
pub use schema::{BOTH_AGES_PLACE, ENEMY_SOULS_PLACE, NPC_SOULS_PLACE, def, schema};
pub use silver::{SILVER_PUZZLES, SilverMode, SilverModes};
pub use skip::{Skip, Skips};
pub use trials::Trial;
pub use tricks::{TrickAt, TrickItem, TrickScope};
pub use upgrade::SettingsVersion;
#[cfg(any(test, feature = "fixture"))]
pub use upgrade::before_vanilla;
pub use upgrade::{
    OLD_PRESETS, boss_moat, dropped, frogs_with_gifts, keep_deal, old_keys, old_skips, old_toggles,
    songless_door, was_toggle,
};
pub use upgrade::{OLD_TOGGLES, renamed, renamed_as, upgrade};
pub use words::Words;
pub(crate) use words::is_on;
pub use words::value_word;
pub use words::{rule_words, valued, words_on};
#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::{Mode, Part, Pricing, Seller};
    #[test]
    fn the_running_race_and_the_hundred_token_reward_start_off() {
        let on = words_on(&Settings::new());
        assert!(!on.has(Setting::RunningRace));
        for (tokens, id) in TOKEN_REWARDS {
            assert_eq!(on.has(id), tokens != 100, "{id}");
        }
    }
    #[test]
    fn a_new_game_reads_each_seller_s_prices() {
        let mut settings = Settings::new();
        settings.set(Seller::Scrub.id(Part::Mode), Mode::Range);
        settings.set(Seller::Scrub.id(Part::Low), 300);
        settings.set(Seller::Scrub.id(Part::High), 300);
        settings.set(Seller::Merchant.id(Part::Mode), Mode::Fixed);
        settings.set(Seller::Merchant.id(Part::Fixed), 905);
        let prices = NewGame::from_settings(&settings).unwrap().prices;
        assert_eq!(prices.scrubs.mode, Mode::Range);
        assert_eq!(prices.scrubs.of(1, 2, 0), 300);
        assert_eq!(prices.merchants.of(1, 2, 10), 905);
        assert_eq!(prices.shops, Pricing::default().shops);
    }
}

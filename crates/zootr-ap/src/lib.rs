//! Archipelago: the data the `znx` world loads, exported from our logic so
//! the Python side only evaluates it. Everything in it is named by us,
//! never by the game's text or ids. What plays a seed in a room is here too:
//! the [`client`], the [`room`] a test hosts and its [`bench`]. What a seed
//! file is lives in `zootr-seed`, which makes a seed from one.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use oot_api::{DefeatGanon, Step};
use ounce_romfs::Romfs;

use zootr_game::progress::Run;
use zootr_ids::settings::{GerudoFortress, Setting};

pub mod bench;
pub mod client;
pub mod compat;
pub mod death;
pub mod export;
mod game;
mod golden;
pub mod names;
mod note;
mod notice;
mod presets;
mod priced;
#[cfg(test)]
mod released;
pub mod room;
mod room_state;
mod rule;
mod seed;
pub mod there;
pub mod timing;
mod trouble;
mod when;

pub use seed::short_case;
pub use zootr_seed::ap_seed::no_row::*;
pub use zootr_seed::ap_seed::options::*;
pub use zootr_seed::ap_seed::{AP_COMPAT, ApSeed, GAME, Placed, RECEIVED, Resolved, check_room};
use zootr_seed::ap_seed::{deal, ids};
use zootr_seed::generate::{self, Extras, Report};

/// The step Ganon's defeat reaches once his last fight is over.
pub const GOAL_DONE: Step = DefeatGanon::Complete;

/// The save's step for Ganon's defeat, the AP goal at [`GOAL_DONE`].
pub fn goal() -> String {
    zootr_ids::steps::saved(zootr_ids::steps::quest(GOAL_DONE))
}

/// Exposed options that change the checks or the pool together, beyond
/// what each changes alone, so the export builds each group's
/// combinations whole: NPC Gifts with Met Zelda (Zelda's Letter ✅ stays
/// put, no Weird Egg), with Gerudo Fortress (Freed has no check
/// for the membership card, and leaves Fortress Keys nothing to deal), with Cows and
/// Merchants (the gifts' bottles and Granny's fill the pouch's five, so
/// the cows' milk deals as rupees) and with King Zora Moved (either
/// makes Ruto's Letter ✅ a check). And Progressive Items with the
/// settings that start a line a level lower (a starter bag shuffled, the
/// Magic Meter pooled): which levels a line's name stands for depends on
/// all four. And Dungeon Entrances with Boss Entrances: either lets both
/// ages beat a boss. And Masks with Mask Quest Done, whose masks
/// then leave the pool. And Dungeon Keys with Ganon's Boss Key: either
/// frees the castle's boss key chest. And Dungeon Rewards with Link's
/// Pocket, whose reward picks are a check only once the rewards move.
pub const JOINT: &[&[Setting]] = &[
    &[
        Setting::ShuffleDungeonEntrances,
        Setting::ShuffleBossEntrances,
    ],
    &[
        Setting::NpcGifts,
        Setting::MetZelda,
        Setting::GerudoFortress,
        Setting::FortressKeys,
        Setting::Cows,
        Setting::Merchants,
        Setting::KingZoraMoved,
    ],
    &[
        Setting::ProgressiveItems,
        Setting::ShuffleNutBag,
        Setting::ShuffleStickBag,
        Setting::ShuffleKokiriWallet,
        Setting::ShuffleLift,
        Setting::ShuffleSwim,
        Setting::ShuffleMagicMeter,
    ],
    &[Setting::ShuffleMasks, Setting::MaskQuestDone],
    &[Setting::Keys, Setting::GanonsBossKey],
    &[Setting::DungeonRewards, Setting::LinksPocket],
];

/// The settings that change what another deals, beside those options. Alone
/// such a setting changes nothing, so the export varies it from each one's
/// seed: Merge Child and Adult Checks folds what each deals, and Dream World
/// Breakables adds the Dream World's own of a kind. Its pots come of the
/// setting it `requires` first, which the export varies like any other.
pub const OVER: &[(Setting, &[Setting])] = &[
    (Setting::MergeAges, MERGED),
    (Setting::DreamBreakables, &[Setting::Crates, Setting::Grass]),
];

/// The option value that takes back some of what a setting of [`OVER`]
/// deals, and the kinds it does so for: with every carpenter freed no
/// Gerudo Thief stands to beat, so its rematch room never opens.
pub const SHUT: (Setting, GerudoFortress, &[Setting]) = (
    Setting::DreamBreakables,
    GerudoFortress::Freed,
    &[Setting::Pots, Setting::Crates],
);

/// The options that deal a check Merge Child and Adult Checks folds.
const MERGED: &[Setting] = &[
    Setting::Pots,
    Setting::Crates,
    Setting::Rocks,
    Setting::Grass,
    Setting::TallGrass,
    Setting::FieldGrass,
    Setting::Bushes,
    Setting::Trees,
    Setting::Hives,
    Setting::ButterflyFairies,
    Setting::LooseFairies,
    Setting::FairyFountainFairies,
    Setting::GossipStoneFairies,
    Setting::BeanSproutFairies,
    Setting::SongSpotFairies,
    Setting::LooseItems,
    Setting::Signs,
    Setting::Fishsanity,
    Setting::EnemyDropsSmall,
    Setting::EnemyDropsTough,
];

/// This crate's folder in the repo. Cargo's run-time `CARGO_MANIFEST_DIR`
/// comes first: CI's test binary can be another job's build, whose baked-in
/// checkout is gone.
fn crate_dir() -> PathBuf {
    crate_dir_from(std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from))
}

/// [`crate_dir`] from the folder of the crate cargo runs, when it runs one:
/// `cargo run` names the command line's.
fn crate_dir_from(run: Option<PathBuf>) -> PathBuf {
    let here = || env!("CARGO_MANIFEST_DIR").into();
    run.map_or_else(here, |dir| dir.join("../../crates/zootr-ap"))
}

/// Where the world's data lives in the repo.
pub fn data_dir() -> PathBuf {
    crate_dir().join("../../ap/znx/data")
}

/// Export into `dir`, keeping the ids its `ids.json` already gave out.
pub fn write(romfs: &Romfs, dir: &Path) -> Result<()> {
    let files = export::export(romfs, &kept_ids(dir)?)?;
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    for (name, text) in files {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}

/// What `seed`'s slot makes of the game, its mod written nowhere for good.
fn opened(romfs: &Romfs, seed: &ApSeed) -> Result<Report> {
    let (settings, extras) = (seed.full_settings(), Extras::ap(seed.clone()));
    let run = Run::silent();
    generate::throwaway(|dir| generate::generate(romfs, dir, seed.seed, &settings, &extras, &run))
}

/// The ids `dir` already gave out, or for a folder without them the ones
/// the world ships, so a new folder never hands an old id to a new check.
fn kept_ids(dir: &Path) -> Result<String> {
    let path = dir.join("ids.json");
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ids::IDS.to_owned()),
        read => read.with_context(|| format!("reading {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::{crate_dir, crate_dir_from, data_dir, described, kept_ids};
    use zootr_ids::settings::{OpenForest, Setting, Words, def};

    #[test]
    fn a_folder_without_ids_carries_on_from_the_world_s() {
        let dir = data_dir();
        let held = std::fs::read_to_string(dir.join("ids.json")).unwrap();
        assert_eq!(kept_ids(&dir).unwrap(), held);
        let fresh = dir.join("fake-no-such-folder");
        assert_eq!(kept_ids(&fresh).unwrap(), super::ids::IDS);
    }

    /// `ap compat --write` under `cargo run` still finds the contract.
    #[test]
    fn another_crate_s_run_still_finds_this_one() {
        let cli = crate_dir().join("../zootr-cli");
        let found = crate_dir_from(Some(cli));
        assert!(
            found.join("src/testdata/compat.json").is_file(),
            "{found:?}"
        );
    }

    /// The adult's forest preset reads as Archipelago's Open Forest: its
    /// words in a rule, its word left open in the export, and what it does
    /// in the option's text.
    #[test]
    fn the_adult_forest_follows_open_forest() {
        let words = Words::of([Setting::OpenForestAdult]);
        for word in words.iter() {
            assert_eq!(super::followed(word), OpenForest::Open.at().word());
        }
        assert_eq!(
            super::followed("open-forest-adultfake"),
            "open-forest-adultfake"
        );
        assert_eq!(super::followed("kakariko-gate"), "kakariko-gate");
        let open = super::seed::open();
        assert!(words.is_subset(&open));
        let defs = zootr_ids::settings::schema();
        let forest = defs.iter().find(|d| d.id == Setting::OpenForest).unwrap();
        let adult = def(Setting::OpenForestAdult);
        let text = described(Setting::OpenForest, forest.description);
        assert!(text.ends_with(adult.description), "{text}");
    }

    #[test]
    fn the_exported_world_carries_the_contract() {
        let world = std::fs::read_to_string(data_dir().join("world.json")).unwrap();
        let world: serde_json::Value = serde_json::from_str(&world).unwrap();
        assert_eq!(world["compat"], super::AP_COMPAT);
    }

    #[test]
    fn the_world_version_is_the_app_version() {
        let manifest = data_dir().join("../archipelago.json");
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
        assert_eq!(manifest["world_version"], env!("CARGO_PKG_VERSION"));
    }
}

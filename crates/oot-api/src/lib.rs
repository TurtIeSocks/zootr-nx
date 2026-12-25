//! The game as Rust, made from your own dump: its names, tables and maps, its
//! quest steps, and the randomizer's checks.
//!
//! ```no_run
//! use oot_api::known::{item, map};
//! use oot_api::{Check, Game};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let cow = Check::KFLinksHouseCow; // needs no dump
//! assert_eq!(cow.item(), Some(item::BOTTLE_MILK));
//! assert_eq!(cow.maps(), [map::KOKIRI_FOREST_ADULT]);
//!
//! let game = Game::open("mine/oot.nup")?;
//! let bomb = game.item(item::BOMB)?;
//! let placed = game.map(map::KOKIRI_FOREST_CHILD)?.placements();
//! # Ok(())
//! # }
//! ```
//!
//! `examples/outside` in the repository is a whole project that does this.
//!
//! [`game::prepare`] opens a release you pick, and tells what it's doing: the
//! first time it extracts about 640 MB.
//!
//! ```no_run
//! use oot_api::game::{self, Release};
//! use oot_api::Game;
//! use oot_api::progress::{Run, print};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let run = Run::silent().with(print);
//! let romfs = game::prepare("mine/oot.nup".as_ref(), Some(Release::V100), &run)?;
//! let game = Game::from(romfs);
//! # Ok(())
//! # }
//! ```
//!
//! # Writing a mod
//!
//! Edits of the game's flows gather in a [`Rewrites`](flows::Rewrites), a table
//! of paths and bytes. A [`ModBuilder`] writes those, and any other file.
//!
//! ```no_run
//! use oot_api::flows::{self, Rewrites};
//! use oot_api::known::flow;
//! use oot_api::{Game, ModBuilder};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let game = Game::open("mine/oot.nup")?;
//! let mut edits = Rewrites::new(&game);
//! edits.edit(flow::GET_STONE_OF_FIRE, |flow| flows::step_over(flow, 3))?;
//!
//! let mut out = ModBuilder::new(&game, "my-mod".as_ref())?;
//! for (path, bytes) in edits.iter() {
//!     out.write(path, bytes)?;
//! }
//! out.finish()?; // my-mod/romfs, in place of any my-mod there was
//! # Ok(())
//! # }
//! ```
//!
//! # In your project
//!
//! ```toml
//! [dependencies]
//! oot-api = { git = "https://github.com/TurtIeSocks/zootr-nx" }
//! ```
//!
//! # Your dump
//!
//! The build scripts read one to make the names, so your editor completes every
//! item, map and flag the game has. Say where yours is in your project's
//! `.cargo/config.toml`: a `.nup` with the 1.1.1 update, or a folder with one as
//! `oot.nup`.
//!
//! ```toml
//! [env]
//! OOT_DUMP = { value = "mine/oot.nup", relative = true }
//! ```
//!
//! For none, it's `OOT_DUMP = ""`: with `relative`, cargo makes a path of it.
//! Then only the names and quest steps our own code uses are there. For yours,
//! run this in a checkout of ours with `OOT_DUMP` set, and commit the `oot.lock`
//! it writes in your project:
//!
//! ```sh
//! cargo run -p zootr-cli -- api lock --project /path/to/your/project
//! ```
//!
//! ```toml
//! OOT_LOCK = { value = "oot.lock", relative = true }
//! ```
//!
//! It finds the names as they're written, `item::BOMB`, so no `*` and no `as`.
//! Run it again after using a new one: a build with no dump says it can't find a
//! name the lock is missing, and may offer you another item in its place.
//!
//! That's only for the build. Your program opens its dump itself, with
//! [`Game::open`], and a name of the game's has no text before that: `{:?}`
//! shows its hash, and `{}` panics.
//!
//! # What's here
//!
//! - [`known`]: the game's names, a module for each kind (`known::item::BOMB`).
//! - [`Game`] opens a dump, and answers for its items, maps, flows and exits.
//!   It's a [`Romfs`] too, the dump's files. More that reads them is in
//!   [`items`], [`placed`], [`flows`] and [`gamedata`], and takes `&game`.
//!   [`saved`] and [`savefile`] read a save.
//! - [`ModBuilder`] and [`ActorPack`] write a mod's files, and [`formats`] has
//!   the types those take.
//! - A quest step is a const of its quest: `SageOfSpirit::Step02`, a [`Step`].
//! - A check is a [`Check`], by its name for players: `Check::KFLinksHouseCow`.
//!   It knows its vanilla item and its maps.
//! - Any other placement is a [`Placement`], by its name in this crate's
//!   `placements.toml`: `Placement::GohmaBox`.
//! - What the randomizer's rules say Link can do is an [`Ability`], by its word
//!   in the logic data: `Ability::Hookshot` for `hookshot`.
//! - A folder of the logic data is an [`Area`]: `Area::DekuTree`.
//!
//! The checks' names are stable. Those in `known` follow the game's, and what a
//! function takes can still change.
//!
//! # In this repository
//!
//! The dump is `dump/oot.nup`, unless `OOT_DUMP` says otherwise. After using a
//! new step or name, run `zootr api lock` on a machine with it. A new placement
//! needs only its line in `placements.toml`.
//!
//! This crate's build script finds every `checks.toml` by itself and runs again
//! when one of them changes. Cargo can't tell it of a new one without watching
//! the whole folder, which every edited room link would rebuild. A new one that
//! came with no other change fails a test here that says so. Nor does cargo see
//! a dump that wasn't there at the last build, or an older one put in its place:
//! `touch crates/oot-api/build.rs`, and `crates/zootr-game/build.rs` for the
//! names in [`known`].

pub use ounce_formats as formats;
pub use ounce_romfs::{ActorPack, ModBuilder, Romfs};
pub use zootr_game::game::Game;
pub use zootr_game::placed::Map;
pub use zootr_game::world::Exit;
pub use zootr_game::{flows, game, gamedata, items, known, placed, progress, saved, savefile};

use known::{ItemName, MapName};

include!(concat!(env!("OUT_DIR"), "/api.rs"));

/// One step of one quest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    quest: u64,
    /// What the save holds at each of the quest's steps, in order.
    saved: &'static [u32],
    at: usize,
    name: &'static str,
}

impl Step {
    #[doc(hidden)]
    pub const fn new(quest: u64, saved: &'static [u32], at: usize, name: &'static str) -> Self {
        Self {
            quest,
            saved,
            at,
            name,
        }
    }

    /// The game's name for the step, as its flows and edits write it.
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// The game's name for the quest, by its FNV-1a hash.
    pub const fn quest(self) -> u64 {
        self.quest
    }

    /// Whether it's the quest's last step, which ends it.
    pub const fn is_last(self) -> bool {
        self.at + 1 == self.saved.len()
    }

    /// Whether a save holding `saved` is at this step or past it. `false`
    /// for a value the quest doesn't have.
    pub fn reached(self, saved: u32) -> bool {
        self.place(saved).is_some_and(|at| at >= self.at)
    }

    /// Whether a save holding `saved` is at a step before this one. `false`
    /// for a value the quest doesn't have.
    pub fn still_before(self, saved: u32) -> bool {
        self.place(saved).is_some_and(|at| at < self.at)
    }

    /// Where `saved` comes in the quest.
    fn place(self, saved: u32) -> Option<usize> {
        self.saved.iter().position(|s| *s == saved)
    }
}

/// What an enum worth its hashes answers.
macro_rules! worth_its_hash {
    ($($name:ident: $hash:literal),+) => {$(
        impl $name {
            #[doc = $hash]
            pub const fn hash(self) -> u64 {
                self as u64
            }
        }

        impl PartialEq<u64> for $name {
            fn eq(&self, hash: &u64) -> bool {
                self.hash() == *hash
            }
        }

        impl PartialEq<$name> for u64 {
            fn eq(&self, one: &$name) -> bool {
                one == self
            }
        }
    )+};
}

worth_its_hash! {
    Check: "Its hash: its placement's, or our own id for one with none, like a song.",
    Placement: "Its own hash in the map files."
}

/// What a [`Check`] answers with no dump.
struct Row {
    name: &'static str,
    area: Area,
    item: Option<&'static ItemName>,
    maps: &'static [&'static MapName],
}

impl Check {
    /// Its name for players, as the tracker and the spoiler log have it.
    pub const fn name(self) -> &'static str {
        self.row().name
    }

    /// Where it is, by its folder of the logic data.
    pub const fn area(self) -> Area {
        self.row().area
    }

    /// The item it holds in the vanilla game. `None` where that's a random drop,
    /// small change or nothing (a plain pot, a frog's song, a sign), and for a
    /// silver rupee, which isn't one of the game's items.
    pub const fn item(self) -> Option<&'static ItemName> {
        self.row().item
    }

    /// Each map it's on. A place has a map for each age, and a chest placed on
    /// both is on both, even if Link gets to it at one age only. A gift is on
    /// the map its rule names.
    pub const fn maps(self) -> &'static [&'static MapName] {
        self.row().maps
    }

    /// The check called `name`, or `None` when there isn't one.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|check| check.name() == name)
    }

    /// The check with this [`hash`](Self::hash), or `None` when there isn't one.
    pub fn from_hash(hash: u64) -> Option<Self> {
        Self::ALL.iter().copied().find(|check| *check == hash)
    }
}

/// What an enum of our own words answers.
macro_rules! says_its_word {
    ($($name:ident),+) => {$(
        impl $name {
            /// Its word, as a file spells it.
            pub const fn word(self) -> &'static str {
                Self::WORDS[self as usize]
            }

            pub fn from_word(word: &str) -> Option<Self> {
                let at = Self::WORDS.iter().position(|w| *w == word)?;
                Some(Self::ALL[at])
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str(self.word())
            }
        }

        /// Its word: a rule of one word is a rule.
        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.word()
            }
        }
    )+};
}

says_its_word!(Ability, Area);

/// A list of checks or placements, asked by a plain hash.
pub trait Holds {
    /// Whether `hash` is one of them.
    fn holds(&self, hash: u64) -> bool;
}

impl<T: PartialEq<u64>> Holds for [T] {
    fn holds(&self, hash: u64) -> bool {
        self.iter().any(|one| *one == hash)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const SAVED: &[u32] = &[70, 50, 90];
    const MIDDLE: Step = Step::new(0xab, SAVED, 1, "Step01");

    #[test]
    fn a_saved_value_is_before_a_step_or_has_reached_it() {
        assert_eq!([70, 50, 90].map(|v| MIDDLE.reached(v)), [false, true, true]);
        assert_eq!(
            [70, 50, 90].map(|v| MIDDLE.still_before(v)),
            [true, false, false]
        );
    }

    #[test]
    fn a_value_the_quest_does_not_have_is_neither() {
        assert!(!MIDDLE.reached(1) && !MIDDLE.still_before(1));
    }

    #[test]
    fn only_a_quest_s_last_step_is_its_end() {
        let end = Step::new(0xab, SAVED, 2, "Complete");
        assert!(end.is_last() && !MIDDLE.is_last());
    }

    #[test]
    fn a_placement_is_its_hash() {
        let placed = Placement::GohmaBox;
        assert_eq!(placed.hash(), 1077111507546134363);
        assert!(placed == placed.hash() && placed.hash() == placed && placed != 335);
        assert!([placed].holds(placed.hash()) && ![placed].holds(335));
        assert_eq!(format!("{placed:?}"), "GohmaBox");
    }

    #[test]
    fn a_check_is_its_hash() {
        let check = Check::KFLinksHouseCow;
        assert_eq!(check.hash(), 11142894434822030727);
        assert!(check == check.hash() && check.hash() == check && check != 335);
        assert!([check].holds(check.hash()) && ![check].holds(335));
        assert_eq!(format!("{check:?}"), "KFLinksHouseCow");
    }

    #[test]
    fn a_check_with_no_placement_has_its_name_too() {
        assert_eq!(Check::GCMedigoron.hash(), 16722769607033707959);
    }

    #[test]
    fn a_check_goes_to_its_name_and_hash_and_back() {
        let cow = Check::KFLinksHouseCow;
        assert_eq!(cow.name(), "KF Links House Cow");
        assert_eq!(Check::from_name("FH Fake Cow"), None);
        assert_eq!(Check::from_name(cow.name()), Some(cow));
        assert_eq!(Check::from_hash(335), None);
        assert_eq!(Check::from_hash(cow.hash()), Some(cow));
        let names: HashSet<_> = Check::ALL.iter().map(|check| check.name()).collect();
        assert_eq!(names.len(), Check::ALL.len(), "two checks share a name");
    }

    #[test]
    fn a_check_is_in_the_area_whose_file_names_it() {
        assert_eq!(Check::KFLinksHouseCow.area(), Area::KokiriForest);
        assert_eq!(Check::DekuTree2FMapChest.area(), Area::DekuTree);
    }

    #[test]
    fn a_check_of_each_kind_has_its_item_and_its_maps() {
        use known::item::*;
        use known::map::{HYRULE_FIELD_ADULT, KOKIRI_FOREST_ADULT, KOKIRI_FOREST_CHILD};
        let both = &[KOKIRI_FOREST_ADULT, KOKIRI_FOREST_CHILD][..];
        for (check, item, maps) in [
            (Check::KFKokiriSwordChest, Some(SWORD_KOKIRI), both),
            (Check::KFDekuScrubNearBridge, Some(STICK_BAG_MEDIUM), both),
            (Check::KFShopItem1, Some(OBJ_HEART), both),
            (Check::KFLinksHouseCow, Some(BOTTLE_MILK), &both[..1]),
            (Check::KFShopkeeperGift, Some(OBJ_SHIELD_DEKU), &both[1..]),
            (Check::KFNearHouseOfTwinsChildSign, None, &both[1..]),
            (
                Check::LHSongFromBonooru,
                Some(MELODY_SCARECROW_SONG),
                &[HYRULE_FIELD_ADULT],
            ),
        ] {
            assert_eq!((check.item(), check.maps()), (item, maps), "{check:?}");
        }
    }

    /// A build takes a check the table lacks as holding nothing.
    #[test]
    fn the_table_has_each_check_and_no_other() {
        let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let root = oot_dump::root(here.as_ref()).unwrap();
        let run = "run `zootr api lock`";
        let table = oot_dump::ChecksLock::committed(&root, false).expect(run).0;
        for check in Check::ALL {
            let held = table.get(&check.hash());
            assert!(held.is_some_and(|h| !h.maps.is_empty()), "{check:?}: {run}");
        }
        assert_eq!(
            table.len(),
            Check::ALL.len(),
            "it has a check that's gone: {run}"
        );
    }

    #[test]
    fn a_word_goes_to_its_variant_and_back() {
        assert_eq!(Ability::Hookshot.word(), "hookshot");
        assert_eq!(
            Ability::KillGoldSkulltulaFar.to_string(),
            "kill-gold-skulltula-far"
        );
        assert_eq!(Ability::from_word("hookshot"), Some(Ability::Hookshot));
        assert_eq!(Ability::from_word("fake-hop"), None);
        assert_eq!(Area::DekuTree.word(), "deku-tree");
        for ability in Ability::ALL {
            assert_eq!(Ability::from_word(ability.word()), Some(*ability));
        }
        for area in Area::ALL {
            assert_eq!(Area::from_word(area.word()), Some(*area));
        }
    }

    #[test]
    fn every_checks_file_is_in_this_build() {
        let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let root = oot_dump::root(here.as_ref()).unwrap();
        assert_eq!(
            CHECKS_FILES,
            oot_dump::names::checks(&root).unwrap().files,
            "cargo missed a new file: touch crates/oot-api/build.rs and build again"
        );
    }
}

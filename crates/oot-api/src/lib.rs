//! The game's quest steps, checks and placements, and our rules' abilities and
//! areas, as types.
//!
//! The build script makes them. The steps come from the dump, or on a machine
//! with none from `oot-api.lock`: one the game doesn't have doesn't compile.
//! The names of the rest are ours, so every machine has them.
//!
//! The dump is this workspace's `dump/oot.nup`, unless `OOT_DUMP` names another
//! or, empty, none. A project of your own sets it in `.cargo/config.toml`, to a
//! `.nup` with the 1.1.1 update or a folder with one as `oot.nup`:
//!
//! ```toml
//! [env]
//! OOT_DUMP = { value = "mine/oot.nup", relative = true }
//! ```
//!
//! For none, it's `OOT_DUMP = ""`: with `relative`, cargo makes a path of it.
//!
//! - A quest step is a const of its quest: `SageOfSpirit::Step02`, a [`Step`].
//! - A check is a [`Check`], by its name for players: `Check::KFLinksHouseCow`.
//! - Any other placement is a [`Placement`], by its name in this crate's
//!   `placements.toml`: `Placement::GohmaBox`.
//! - What the rules say Link can do is an [`Ability`], by its word in the
//!   logic data: `Ability::Hookshot` for `hookshot`.
//! - A folder of the logic data is an [`Area`]: `Area::DekuTree`.
//!
//! After using a new step, run `zootr api lock` on a machine with the dump. A
//! new placement needs only its line in `placements.toml`.
//!
//! The script finds every `checks.toml` by itself and runs again when one of
//! them changes. Cargo can't tell it of a new one without watching the whole
//! folder, which every edited room link would rebuild. A new one that came with
//! no other change fails a test here that says so. Nor does cargo see a dump
//! that wasn't there at the last build, or an older one put in its place:
//! `touch crates/oot-api/build.rs`, and `crates/zootr-game/build.rs` for the
//! names in `zootr_game::known`.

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

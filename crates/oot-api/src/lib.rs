//! The game's quest steps, checks and placements, as types.
//!
//! [`dump!`](oot_api_macros::dump) makes them as this crate compiles. The
//! steps and placements come from the dump, or on a machine with none from
//! `oot-api.lock`: one the game doesn't have doesn't compile. The checks come
//! from the logic data's `checks.toml` files, which every machine has.
//!
//! - A quest step is a const of its quest: `SageOfSpirit::Step02`, a [`Step`].
//! - A check is a [`Check`], by its name for players: `Check::KFLinksHouseCow`.
//! - Any other placement is `placement!(HASH)`, a [`Placement`].
//!
//! After using a new step or placement, run `zootr api lock` on a machine with
//! the dump.

pub use oot_api_macros::__actor;

oot_api_macros::dump!("dump/oot.nup");

// A changed lock rebuilds this crate and every crate that uses it.
const _: &str = include_str!("../oot-api.lock");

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

impl Check {
    /// Its hash: its placement's, or our own id for one with none, like a
    /// song.
    pub const fn hash(self) -> u64 {
        self as u64
    }
}

impl PartialEq<u64> for Check {
    fn eq(&self, hash: &u64) -> bool {
        self.hash() == *hash
    }
}

impl PartialEq<Check> for u64 {
    fn eq(&self, check: &Check) -> bool {
        check == self
    }
}

/// One actor placed in the game's maps that is no named check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// Its own hash in the map files.
    pub hash: u64,
    /// Its actor's name, by its FNV-1a hash.
    pub actor: u64,
}

impl Placement {
    /// A placement our own edits add. The game's are `placement!(HASH)`,
    /// which checks them.
    pub const fn new(hash: u64, actor: u64) -> Self {
        Self { hash, actor }
    }
}

impl PartialEq<u64> for Placement {
    fn eq(&self, hash: &u64) -> bool {
        self.hash == *hash
    }
}

impl PartialEq<Placement> for u64 {
    fn eq(&self, placed: &Placement) -> bool {
        placed == self
    }
}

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
    fn a_placement_compares_with_a_plain_hash_from_either_side() {
        let placed = Placement::new(335, 0xab);
        assert!(placed == 335 && 335 == placed && placed != 336);
    }

    #[test]
    fn a_list_of_placements_holds_the_plain_hashes_in_it() {
        let list = [335, 336].map(|hash| Placement::new(hash, 0xab));
        assert!(list.holds(335) && list[1..].holds(336) && !list[1..].holds(335));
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
}

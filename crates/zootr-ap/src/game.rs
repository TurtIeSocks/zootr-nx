//! The client's game side: what the core needs of the running game. The
//! real one is a layer up, and tests run the core against a fake.

use std::collections::BTreeSet;

use anyhow::Result;

use zootr_content::notice::Shown;
use zootr_game::known::ItemName;

/// Marks an error that came after a give reached Link: it counts as given.
#[derive(Debug)]
pub struct Landed;

impl std::fmt::Display for Landed {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "the give landed")
    }
}

/// What the core needs of the running game.
pub trait Game {
    /// Link is in play: no load and no event.
    fn ready(&mut self) -> Result<bool>;
    /// The spots Link has checked.
    fn checked(&mut self) -> Result<BTreeSet<u64>>;
    /// Link has reached the goal.
    fn goal(&mut self) -> Result<bool>;
    /// How many received items Link has been given, from the save.
    fn given(&mut self) -> Result<usize>;
    /// Give Link `item`. Says what he got: a progressive item's level.
    /// An error marked [`Landed`] came after the item reached him.
    fn give(&mut self, item: &ItemName) -> Result<ItemName>;
    /// Save that `given` received items have been given.
    fn count(&mut self, given: usize) -> Result<()>;
    /// Show a received item's notice.
    fn notice(&mut self, shown: &Shown) -> Result<()>;
    /// Link died since the last look.
    fn died(&mut self) -> Result<bool>;
    /// Drop Link's hearts to zero, as a last hit would.
    fn kill(&mut self) -> Result<()>;
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[derive(Default)]
    pub(crate) struct Fake {
        pub busy: bool,
        pub checked: BTreeSet<u64>,
        pub goal: bool,
        /// What Link got, give by give.
        pub given: Vec<ItemName>,
        /// The save's count of received items given.
        pub counted: usize,
        /// Each give lands, then fails.
        pub fail_landed: bool,
        /// Saving the count fails.
        pub fail_count: bool,
        /// Showing a notice fails.
        pub fail_notice: bool,
        /// Link died since the last look.
        pub died: bool,
        pub kills: usize,
        pub notices: Vec<Shown>,
    }

    impl Game for Fake {
        fn ready(&mut self) -> Result<bool> {
            Ok(!self.busy)
        }
        fn checked(&mut self) -> Result<BTreeSet<u64>> {
            Ok(self.checked.clone())
        }
        fn goal(&mut self) -> Result<bool> {
            Ok(self.goal)
        }
        fn given(&mut self) -> Result<usize> {
            Ok(self.counted)
        }
        fn give(&mut self, item: &ItemName) -> Result<ItemName> {
            self.given.push(*item);
            match self.fail_landed {
                true => Err(anyhow::anyhow!("FakeWait timed out").context(Landed)),
                false => Ok(*item),
            }
        }
        fn count(&mut self, given: usize) -> Result<()> {
            anyhow::ensure!(!self.fail_count, "FakeWrite failed");
            self.counted = given;
            Ok(())
        }
        fn notice(&mut self, shown: &Shown) -> Result<()> {
            anyhow::ensure!(!self.fail_notice, "FakeMailbox is full");
            self.notices.push(shown.clone());
            Ok(())
        }
        fn died(&mut self) -> Result<bool> {
            Ok(std::mem::take(&mut self.died))
        }
        fn kill(&mut self) -> Result<()> {
            self.kills += 1;
            Ok(())
        }
    }
}

//! Which checks hold filler: an item that's our choice, since the game puts
//! nothing there, or nothing the pool can hold.

/// What kind of check holds the filler, in the settings' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Filler {
    /// A fish in the pond.
    Fish,
    Signs,
    /// A bush, or a tree with no item of its own.
    Plants,
    /// A boulder, a silver rock, a gold rock or a cracked wall.
    Rocks,
    /// A pot, crate, small rock, shrub or beehive with no set drop.
    Drops,
    /// The Beggar's and the pond owner's thanks, and each of the frogs' songs.
    Thanks,
    /// A shop's bottle refill, and a scrub that sells forever.
    Refills,
    /// A key's or a silver rupee's own check, once the seed deals those.
    Keys,
    /// The check of an item Link starts with, or of a bottle past his last.
    Started,
}

impl Filler {
    /// How many sources there are.
    pub const SOURCES: usize = Self::Started as usize + 1;
}

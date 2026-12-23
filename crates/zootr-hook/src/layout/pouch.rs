//! Link's pouch.

use super::actor::Text;
use super::{At, Pointers};

super::layout! {
    /// What holds Link's items. In the Hall of Fallen Foes it keeps his own
    /// ones in a stash.
    Pouch {
        /// How many the stash holds now.
        STASHED: u32 = 0xb28,
        STASH_ROOM: u32 = 0xb2c,
        STASH: At<Pointers<StashNode>> = 0xb30,
        /// The first node free to use.
        STASH_FREE: At<StashNode> = 0xb38,
    }

    /// An item in the stash: its name and how many.
    StashNode {
        /// While it's free, the next free one.
        NEXT: At<StashNode> = 0x0,
        /// While it's in use, where its name is.
        NAMED: At<Text> = 0x0,
        NAME_ROOM: i32 = 0x8,
        NAME: Text = 0xc,
        /// Under 1 is owned with no stock.
        HELD: i32 = 0x50,
    }
}

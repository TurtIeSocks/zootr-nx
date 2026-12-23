//! What a chest is made of: how its placement says what it holds, the
//! holder its content is made in, and the pickup it becomes.

use super::actor::{Actor, Component, Node, Text};
use super::{At, Pointers};

super::layout! {
    /// What an actor holds for Link, a slot for each name.
    Holder {
        OWNER: At<Owner> = 0x18,
        NAMES: At<HolderName> = 0x28,
        COUNT: u32 = 0x34,
    }

    /// Who a holder's actors are made for.
    Owner {}

    HolderName [0x20] {
        HASH: u32 = 0x0,
        COUNT: u32 = 0x10,
        SLOTS: At<Pointers<HolderSlot>> = 0x18,
    }

    HolderSlot {
        VTABLE: usize = 0x0,
        /// Create waits for the old actor to die unless this is -1.
        REQUEST: i32 = 0x38,
    }

    /// What its placement sets on an actor, each a name and a value.
    Params {
        COUNT: i32 = 0x0,
        NAMES: At<Pointers<Text>> = 0x8,
        VALUES: At<Pointers<Text>> = 0x18,
    }

    /// The AI node that makes a holder's content. Its inputs are bound:
    /// their low 2 bits are flags ([`At::unbound`]).
    ContentNode {
        NODE: Node = 0x0,
        SLOT: At<Pointers<Text>> = 0x20,
        INDEX: At<u32> = 0x30,
        ACTOR: At<Pointers<Text>> = 0x38,
    }

    /// The node a pickup window opens from, its input bound too.
    WindowNode {
        ACTOR: At<Pointers<Text>> = 0x20,
    }

    /// What a pickup puts in the pouch.
    PouchContent {
        PART: Component = 0x0,
        STATE: u32 = 0x40,
    }

    /// What an actor is made from.
    CreateParams {
        /// Link, for his equipment.
        OWNER: At<Actor> = 0x70,
    }
}

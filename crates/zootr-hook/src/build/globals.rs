//! Where `main` keeps the pointers to what the game makes once: its
//! managers and systems, each with the struct it points at.

use super::typed::{Global, typed};
use crate::layout::Pointers;
use crate::layout::actor::ActorTable;
use crate::layout::data::GameData;
use crate::layout::heap::ActorSystem;
use crate::layout::menu::{Challenges, Messages, PouchMenu, Screens};
use crate::layout::pouch::Pouch;
use crate::layout::world::{Effects, EventManager, Systems, World};

typed! {
    /// The slots in the GOT that hold the address of a manager.
    Got {
        events: Global<Pointers<EventManager>>;
        gamedata: Global<Pointers<GameData>>;
        world: Global<Pointers<World>>;
        pouch_menu: Global<Pointers<PouchMenu>>;
        /// It holds the heap every actor's own is cut from. Only the host
        /// reads it, as the heaps' vtables.
        actors: Global<Pointers<ActorSystem>>;
        /// It finds a system by its number.
        systems: Global<Pointers<Systems>>;
    }
}

typed! {
    /// Globals in bss.
    Bss {
        manager: Global<Pouch>;
        /// It holds the effect file the ice's `Look` sizes.
        effects: Global<Effects>;
        /// The live actor table and its slot count, which the host reads.
        actors_table: Global<ActorTable>;
        actors_capacity: u32;
        /// They say whether Threads of Time is open, and find a message.
        challenges: Global<Challenges>;
        messages: Global<Messages>;
        /// It finds a screen by its name's hash.
        screens: Global<Screens>;
    }
}

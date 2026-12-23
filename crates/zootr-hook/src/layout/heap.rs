//! The game's memory heaps, which only the live tools read.

use super::At;
use super::actor::Text;

super::layout! {
    ActorSystem {
        /// The heap every actor's own heap is cut from.
        HEAP: At<Heap> = 0x28,
    }

    /// Any heap.
    Heap {
        VTABLE: usize = 0x0,
        /// Its place in its parent's list.
        LINK: Link = 0x10,
        NAME: At<Text> = 0x20,
        BYTES: u64 = 0x30,
        PARENT: At<Heap> = 0x38,
        CHILDREN: Link = 0x68,
    }

    /// One of a ring: the last leads back to the list's own.
    Link {
        NEXT: At<Link> = 0x0,
        PREVIOUS: At<Link> = 0x8,
    }

    /// Its free bytes lie between two pointers.
    FrameHeap {
        FREE: u64 = 0xb0,
        FREE_END: u64 = 0xb8,
    }

    /// Its free blocks hang on a list.
    ListHeap {
        FREE: Link = 0xb0,
        /// Where a block keeps its link.
        LINK_AT: i32 = 0xc4,
    }

    FreeBlock {
        BYTES: u64 = 0x18,
    }

    /// One of the game's big ones, which counts its free bytes itself.
    GeneralHeap {
        INNER: At<GeneralInner> = 0xb0,
    }

    GeneralInner {
        FREE: u64 = 0x1ee8,
    }
}

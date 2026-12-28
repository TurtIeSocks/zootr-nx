//! Fairy checks (`fairies`): a fairy's take runs no event and, with the
//! first pickup texts off, no window, so nothing it runs gives. Its take
//! sets its `Touched` Bool instead (the known poll, by its copy's key).
//! Every seed adds [`FAIRY_DUE`](crate::saved::FAIRY_DUE), false unless a touched fairy hasn't given.
//! Once it holds, Link's update asks for [`EVENT`], which gives each
//! touched fairy's item with its get window. See `game/ask.rs`.

/// The seed's event that gives each touched fairy's item, in the map
/// change flow.
pub const EVENT: &[u8] = b"Rando_FairyGive\0";

/// The Fairy's name, hashed, and its length.
pub const FAIRY: u32 = 0x95a6_1ae4;
const LEN: usize = 9;

/// Whether `name` is a fairy's, wild ones included: each starts with the
/// Fairy's.
pub fn is_fairy(name: &[u8]) -> bool {
    name.get(..LEN)
        .is_some_and(|start| crate::fnv(start) == FAIRY)
}

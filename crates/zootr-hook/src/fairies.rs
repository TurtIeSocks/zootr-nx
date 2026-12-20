//! Fairy checks (`fairies`): a fairy's take runs no event and, with the
//! first pickup texts off, no window, so nothing it runs gives. Its take
//! sets its `Touched` Bool instead (the known poll, by its copy's key).
//! Every seed adds [`DUE`], false unless a touched fairy hasn't given.
//! Once it holds, Link's update asks for [`EVENT`], which gives each
//! touched fairy's item with its get window. See `game/ask.rs`.

/// The seed's event that gives each touched fairy's item, in the map
/// change flow.
pub const EVENT: &[u8] = b"Rando_FairyGive\0";
/// The BoolExp that holds once a fairy is touched and hasn't given: its
/// name and murmur3.
pub const DUE: (&str, u32) = ("Rando_FairyDue", 0x1fe2_ecf1);

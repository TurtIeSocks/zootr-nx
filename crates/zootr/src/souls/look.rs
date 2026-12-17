//! The file the souls' icons are drawn from, spelled out: it's extracted
//! before a dump's names can be read. The guard lets this file name it.

/// The bottled Poe's icon: its spirit, out of the bottle, is a soul's.
pub(super) const ICON: &str = "UI/Tex/Icon/Item_Bottle_Poe.bntx.zs";

/// The files the souls are made from besides the spirit's, which
/// [`crate::foreign::FILES`] lists.
pub const FILES: [&str; 1] = [ICON];

//! What the Triforce piece's look is made from, by the game's names. The guard lets this
//! file spell them out.

/// The Temple of Time's Triforce relief: three gold triangles, brushed.
pub(super) const RELIEF: &str = "Tex/toki_try_01_Alb.bntx.zs";
/// The Light Medallion's base, which takes the piece's mesh, and its glass,
/// hidden.
pub(super) const BASE: &str = "Medal_Base__Mt_Item_Medal_Light";
pub(super) const GLASS: [&str; 3] = [
    "Glass_Back__Mt_Medal_Glass_Back",
    "Glass__Mt_Medal_Glass",
    "Glaze__Mt_Medal_Glaze",
];

//! The files the Triforce piece's look is made from, spelled out: they're
//! extracted before a dump's names can be read. The guard lets this file
//! name them.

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

/// The files the look is made from, spelled out like
/// [`crate::key_tints::FILES`]: extracted before a dump's names are read.
pub const FILES: [&str; 8] = [
    "Model/Item_Medal_Light.Item_Medal_Light.bfres.zs",
    "Tex/Mt_Item_Medal_Light_Alb.bntx.zs",
    "Tex/Mt_Item_Medal_Light_AO.bntx.zs",
    "Tex/Mt_Item_Medal_Light_Emc.bntx.zs",
    "Tex/Mt_Item_Medal_Light_Mtl.bntx.zs",
    "Tex/Mt_Item_Medal_Light_Nrm.bntx.zs",
    "Tex/Mt_Item_Medal_Light_Rgh.bntx.zs",
    RELIEF,
];

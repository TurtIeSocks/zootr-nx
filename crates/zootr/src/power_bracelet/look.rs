//! The files the Power Bracelet's look is made from, spelled out: they're
//! extracted before a dump's names can be read. The guard lets this file
//! name them.

/// The Goron Bracelet's icon, which the copy's is painted from.
pub(super) const ICON: &str = "UI/Tex/Icon/Armor_Child_Gauntlet_Goron.bntx.zs";

/// The files the look is made from, spelled out like
/// [`crate::key_tints::FILES`]: extracted before a dump's names are read.
pub const FILES: [&str; 8] = [
    "Model/Item_Gauntlet_Goron.Item_Gauntlet_Goron.bfres.zs",
    "Tex/Mt_Item_Gauntlet_Goron_Alb.bntx.zs",
    "Tex/Mt_Item_Gauntlet_Goron_AO.bntx.zs",
    "Tex/Mt_Item_Gauntlet_Goron_Emc.bntx.zs",
    "Tex/Mt_Item_Gauntlet_Goron_Mtl.bntx.zs",
    "Tex/Mt_Item_Gauntlet_Goron_Nrm.bntx.zs",
    "Tex/Mt_Item_Gauntlet_Goron_Rgh.bntx.zs",
    ICON,
];

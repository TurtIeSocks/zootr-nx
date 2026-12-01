//! The files the Bronze Scale's look is made from, spelled out: they're
//! extracted before a dump's names can be read. The guard lets this file
//! name them.

/// The Silver Scale's icon, which the copy's is painted from.
pub(super) const ICON: &str = "UI/Tex/Icon/Item_Scale_Silver.bntx.zs";

/// The files the look is made from, spelled out like
/// [`crate::key_tints::FILES`]: extracted before a dump's names are read.
pub const FILES: [&str; 8] = [
    "Model/Item_Scale_Silver.Item_Scale_Silver.bfres.zs",
    "Tex/Mt_Item_Scale_Silver_Alb.bntx.zs",
    "Tex/Mt_Item_Scale_Silver_AO.bntx.zs",
    "Tex/Mt_Item_Scale_Silver_Emc.bntx.zs",
    "Tex/Mt_Item_Scale_Silver_Nrm.bntx.zs",
    "Tex/Mt_Item_Scale_Silver_Rgh.bntx.zs",
    "Tex/Mt_Item_Scale_Silver_2_Emc.bntx.zs",
    ICON,
];

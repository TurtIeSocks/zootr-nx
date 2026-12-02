//! The files Roc's Feather's look is made from, spelled out: they're
//! extracted before a dump's names can be read. The guard lets this file
//! name them.

/// The Stone of Agony's icon: the copy's is drawn over it, its size.
pub(super) const ICON: &str = "UI/Tex/Icon/Item_AgonyStone.bntx.zs";
/// Kaepora Gaebora's feather, drawn with its own transparency: its splits
/// and frayed base cut out.
pub(super) const FEATHER_TEXTURE: &str = "Tex/Dm_Shape_Feather_Kaepora_00_Fca.bntx.zs";
/// The Stone of Agony's two shapes.
pub(super) const STONE: &str = "Stone__Mt_Item_AgonyStone";
pub(super) const FRAME: &str = "Frame__Mt_Item_AgonyStone_Metal";

/// The files the look is made from, spelled out like
/// [`crate::key_tints::FILES`]: extracted before a dump's names are read.
pub const FILES: [&str; 10] = [
    "Model/Item_AgonyStone.Item_AgonyStone.bfres.zs",
    "Tex/Mt_Item_AgonyStone_Alb.bntx.zs",
    "Tex/Mt_Item_AgonyStone_AO.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Emc.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Mtl.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Nrm.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Rgh.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Inner_Nrm.bntx.zs",
    ICON,
    FEATHER_TEXTURE,
];

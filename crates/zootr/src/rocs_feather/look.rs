//! The files Roc's Feather's look is made from, spelled out: they're
//! extracted before a dump's names can be read. The guard lets this file
//! name them.

/// The Stone of Agony's icon: the copy's is drawn over it, its size.
pub(super) const ICON: &str = "UI/Tex/Icon/Item_AgonyStone.bntx.zs";
/// The Graveyard house whose desk holds the game's one feather mesh, a
/// quill, and the quill's texture.
pub(super) const QUILL_MODEL: &str =
    "Model/Land_Graveyard_Building_A.Land_Graveyard_Interior_A_05.bfres.zs";
pub(super) const QUILL_TEXTURE: &str = "Tex/CmnTex_Animal_Graveyard_Feather_A_Alb.bntx.zs";
/// The quill's shape, and the Stone of Agony's two.
pub(super) const QUILL: &str = "pasted__polySurface5698__Mt_CmnTex_Animal_Graveyard_Feather_A";
pub(super) const STONE: &str = "Stone__Mt_Item_AgonyStone";
pub(super) const FRAME: &str = "Frame__Mt_Item_AgonyStone_Metal";

/// The files the look is made from, spelled out like
/// [`crate::key_tints::FILES`]: extracted before a dump's names are read.
pub const FILES: [&str; 11] = [
    "Model/Item_AgonyStone.Item_AgonyStone.bfres.zs",
    "Tex/Mt_Item_AgonyStone_Alb.bntx.zs",
    "Tex/Mt_Item_AgonyStone_AO.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Emc.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Mtl.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Nrm.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Rgh.bntx.zs",
    "Tex/Mt_Item_AgonyStone_Inner_Nrm.bntx.zs",
    ICON,
    QUILL_MODEL,
    QUILL_TEXTURE,
];

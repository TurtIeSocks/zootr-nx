//! The files the front of Impa's house needs from the extracted dump,
//! besides its subtrees.

/// The house's model.
pub(super) const MODEL: &str = "Model/Land_Kakariko_Building_A.Land_Kakariko_House_A_01.bfres.zs";
/// Its walls.
pub(super) const WALLS: &str =
    "Phive/Shape/Dcc/Land_Kakariko_House_A_01__Physical.Nin_Ounce_NVN2.bphsh.zs";
/// The piece of each village's baked collision the house stands in.
pub(super) const BAKED: [&str; 3] = [
    "Phive/StaticCompoundBody/KakarikoVillage/KakarikoVillage_Child_X3_Z4.Nin_Ounce_NVN2.bphsc.zs",
    "Phive/StaticCompoundBody/KakarikoVillage/KakarikoVillage_Adult_X3_Z4.Nin_Ounce_NVN2.bphsc.zs",
    "Phive/StaticCompoundBody/KakarikoVillage/KakarikoVillage_Adult_Alternative_X3_Z4.Nin_Ounce_NVN2.bphsc.zs",
];

pub const FILES: [&str; 5] = [MODEL, WALLS, BAKED[0], BAKED[1], BAKED[2]];

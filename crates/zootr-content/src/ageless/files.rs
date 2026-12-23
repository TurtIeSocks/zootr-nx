//! The files gear for both ages reads, as text.

use crate::paint::Hues;

/// The child's model: the materials the boots' and tunics' groups name,
/// and the cloth his tunics copy.
pub const MODEL: &str = "Model/Player_Child.Player_Child.bfres.zs";
/// The textures of his cloth, which his tunics copy in their color: the
/// leather's holds his headband's green.
pub const CLOTH: [&str; 4] = [
    "Tex/Angin_Tile_A_Alb.bntx.zs",
    "Tex/Angin_Tile_A_Dark_Alb.bntx.zs",
    "Tex/Mt_Cloth_Parts_Player_Child_Alb.bntx.zs",
    "Tex/Mt_Leather_Player_Child_Alb.bntx.zs",
];
/// The texture of his vest, which his tunics copy in their vest's color.
pub const VEST: &str = "Tex/Mt_Vest_Player_Child_Alb.bntx.zs";
/// Link's green, his vest's yellower stripes among it. His vest's brown
/// patch keeps its color.
pub const GREEN: Hues = (0.15, 0.5);

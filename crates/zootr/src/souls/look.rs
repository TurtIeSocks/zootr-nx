//! The files the souls are made from, spelled out: they're extracted
//! before a dump's names can be read. The guard lets this file name them.

/// The bottled Poe's icon: its spirit, out of the bottle, is a soul's.
pub(super) const ICON: &str = "UI/Tex/Icon/Item_Bottle_Poe.bntx.zs";

/// The files the souls are made from: the icon, and each boss's model with
/// the archives its dictionary pose and hidden bones come from
/// ([`super::mini`]).
pub const FILES: [&str; 15] = [
    ICON,
    "Model/EnemyDictionary.anim.bfres.zs",
    "Model/Enemy_DungeonBoss_Barinade.Enemy_DungeonBoss_Barinade.bfres.zs",
    "Model/Enemy_DungeonBoss_Barinade_Animation.anim.bfres.zs",
    "Model/Enemy_DungeonBoss_BongoBongo.Enemy_DungeonBoss_BongoBongo.bfres.zs",
    "Model/Enemy_DungeonBoss_Dodongo.Enemy_DungeonBoss_Dodongo.bfres.zs",
    "Model/Enemy_DungeonBoss_Ganon.Enemy_DungeonBoss_Ganon.bfres.zs",
    "Model/Enemy_DungeonBoss_Ganon_Animation.anim.bfres.zs",
    "Model/Enemy_DungeonBoss_Gohma.Enemy_DungeonBoss_Gohma.bfres.zs",
    "Model/Enemy_DungeonBoss_Morpha.Enemy_DungeonBoss_Morpha.bfres.zs",
    "Model/Enemy_DungeonBoss_Twinrova.Enemy_DungeonBoss_Twinrova.bfres.zs",
    "Model/Enemy_DungeonBoss_Twinrova.anim.bfres.zs",
    "Model/Enemy_DungeonBoss_Volvagia.Enemy_DungeonBoss_Volvagia.bfres.zs",
    "Model/Enemy_DungeonBoss_Volvagia_Animation.anim.bfres.zs",
    "Model/Npc_DungeonBoss_PhantomGanon.Npc_DungeonBoss_PhantomGanon.bfres.zs",
];

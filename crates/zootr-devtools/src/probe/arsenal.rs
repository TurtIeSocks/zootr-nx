//! `probe arsenal`: the numbers the game keeps for how Link moves and how
//! far his gear reaches, adult beside child, for the room logic.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_romfs::{ActorPack, Romfs};

use super::or_dash;
use zootr_game::items::show;
use zootr_game::known::{ActorName, actor, item};
pub(super) use zootr_logic::damage::file;

/// Link's own files, by the folder they sit in.
const LINK: &[&str] = &["PlayerGameParam", "CctComponentPlayerClimbParam"];

/// Each piece of gear: what to call it, the pack, and the folder of the
/// file that holds its numbers.
const GEAR: &[(&str, &ActorName, &str)] = &[
    ("Hookshot", actor::WEAPON_RANGE_HOOKSHOT, "HookshotParam"),
    ("Hookshot tip", actor::SHOOTABLE_HOOK, "ShootableParam"),
    ("Longshot", actor::WEAPON_RANGE_LONGSHOT, "HookshotParam"),
    ("Longshot tip", actor::SHOOTABLE_HOOK_LONG, "ShootableParam"),
    (
        "Hover Boots",
        item::HOVER_BOOT.actor(),
        "PlayerEquipmentActor",
    ),
    (
        "Iron Boots",
        item::HEAVY_BOOT.actor(),
        "PlayerEquipmentActor",
    ),
    ("Bow", item::WEAPON_RANGE_BOW.actor(), "BowParam"),
    (
        "Slingshot",
        item::WEAPON_RANGE_SLING_SHOT.actor(),
        "BowParam",
    ),
    ("Boomerang", item::BOOMERANG.actor(), "Boomerang"),
    ("Bomb", item::BOMB.actor(), "AttackParam"),
    ("Bombchu", item::BOMBCHU.actor(), "BombchuParam"),
    (
        "Silver Scale",
        item::SCALE_SILVER.actor(),
        "ExpansionAbilityActor",
    ),
    (
        "Golden Scale",
        item::SCALE_GOLD.actor(),
        "ExpansionAbilityActor",
    ),
    (
        "Goron Bracelet",
        item::GAUNTLET_GORON.actor(),
        "ExpansionAbilityActor",
    ),
    (
        "Silver Gauntlets",
        item::GAUNTLET_SILVER.actor(),
        "ExpansionAbilityActor",
    ),
    (
        "Golden Gauntlets",
        item::GAUNTLET_GOLD.actor(),
        "ExpansionAbilityActor",
    ),
    ("Magic", item::DIN_FIRE.actor(), "ExpansionAbilityActor"),
    (
        "Bunny Hood",
        item::ARMOR_CHILD_MASK_BUNNY.actor(),
        "MaskParam",
    ),
    (
        "Lens of Truth",
        item::ARMOR_GLASS_TRUTH.actor(),
        "MaskParam",
    ),
    (
        "Hylian Shield",
        item::WEAPON_SHIELD_HYLIAN.actor(),
        "ShieldParam",
    ),
    (
        "Mirror Shield",
        item::WEAPON_SHIELD_MIRROR.actor(),
        "ShieldParam",
    ),
];

/// `file`'s values in `pack`, key and shown value, keys sorted.
fn values(pack: &ActorPack, name: &str, folder: &str) -> Result<Vec<(String, String)>> {
    let Some(path) = file(pack, name, folder) else {
        return Ok(vec![]);
    };
    let map = pack.resolve(&path)?.unwrap_or_default();
    let mut out: Vec<_> = map.iter().map(|(k, v)| (k.to_string(), show(v))).collect();
    out.sort();
    Ok(out)
}

fn wanted(key: &str, grep: Option<&str>) -> bool {
    grep.is_none_or(|g| key.to_lowercase().contains(&g.to_lowercase()))
}

pub(super) fn arsenal(romfs: &Romfs, grep: Option<&str>) -> Result<()> {
    let (adult, child) = (actor::PLAYER_ADULT, actor::PLAYER_CHILD);
    let packs = [adult, child].map(|a| ActorPack::load(romfs, a).with_context(|| a.to_string()));
    let [adult_pack, child_pack] = packs;
    let (adult_pack, child_pack) = (adult_pack?, child_pack?);
    for folder in LINK {
        println!("== Link: {folder} (adult, child; = where the same)");
        let a = values(&adult_pack, adult, folder)?;
        let c = values(&child_pack, child, folder)?;
        let keys: BTreeSet<&String> = a.iter().chain(&c).map(|(k, _)| k).collect();
        let of = |vs: &[(String, String)], k: &str| {
            let hit = vs.iter().find(|(key, _)| key == k);
            or_dash(hit.map(|(_, v)| v))
        };
        for k in keys.into_iter().filter(|k| wanted(k, grep)) {
            let (av, cv) = (of(&a, k), of(&c, k));
            let cv = if av == cv { "=".to_string() } else { cv };
            println!("  {k}\t{av}\t{cv}");
        }
    }
    for (label, name, folder) in GEAR {
        let pack = ActorPack::load(romfs, name).with_context(|| name.to_string())?;
        let shown: Vec<_> = (values(&pack, name, folder)?.into_iter())
            .filter(|(k, _)| wanted(k, grep))
            .collect();
        if shown.is_empty() && grep.is_some() {
            continue;
        }
        println!("== {label} ({name}, {folder})");
        for (k, v) in shown {
            println!("  {k}\t{v}");
        }
    }
    Ok(())
}

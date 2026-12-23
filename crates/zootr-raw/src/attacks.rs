//! The hit an attack entry lists, and the power of the gear that deals it.

use anyhow::Result;
use ounce_formats::BymlMap;
use ounce_romfs::ActorPack;

use crate::damage::{Hit, file, hash, hashes};

/// The folders holding a piece of gear's numbers.
const GEAR_FOLDERS: [&str; 3] = ["WeaponParam/", "BowParam/", "HookshotParam/"];

/// Gear's `BaseAttack` and its weapon sub-types, which carry over to its
/// hits as attributes.
pub fn gear(pack: &ActorPack) -> Result<(Option<i64>, Vec<u32>)> {
    let mut files: Vec<String> = (pack.files().into_iter())
        .filter(|f| GEAR_FOLDERS.iter().any(|g| f.contains(g)))
        .collect();
    // Its own file first: a pack may hold another's too.
    let own = format!("/{}.", pack.name);
    files.sort_by_key(|f| !f.contains(&own));
    for f in files {
        let Some(map) = pack.resolve(&f)? else {
            continue;
        };
        if let Some(power) = map.get("BaseAttack").and_then(|p| p.as_int::<i64>().ok()) {
            return Ok((Some(power), hashes(map.get("SubType"))));
        }
    }
    Ok((None, vec![]))
}

/// The entry of `attack` in `pack`'s attack file, and the file's
/// `BaseAttackPower`.
pub fn entry(pack: &ActorPack, name: &str, attack: u32) -> Result<Option<(BymlMap, i64)>> {
    let Some(path) = file(pack, name, "AttackParam") else {
        return Ok(None);
    };
    let map = pack.resolve(&path)?.unwrap_or_default();
    let base = (map.get("BaseAttackPower"))
        .and_then(|p| p.as_int::<i64>().ok())
        .unwrap_or(0);
    let all = map.get("AttackParams").and_then(|a| a.as_array().ok());
    let hit = (all.into_iter().flatten())
        .filter_map(|e| e.as_map().ok())
        .find(|e| e.get("AttackType").and_then(hash) == Some(attack));
    Ok(hit.map(|e| (e.clone(), base)))
}

/// The hit `entry` lists, dealt with `power` by gear of `sub_types`.
pub fn hit_of(entry: &BymlMap, power: Option<i64>, sub_types: Vec<u32>) -> Hit {
    let mut attributes = hashes(entry.get("DamageAttributres"));
    attributes.extend(sub_types);
    Hit {
        ty: entry.get("DamageType").and_then(hash).unwrap_or(0),
        attributes,
        elements: hashes(entry.get("DamageElements")),
        power,
        multiplier: (entry.get("DamageMultiplier"))
            .and_then(|m| m.as_float().ok())
            .unwrap_or(1.0),
    }
}

#[cfg(test)]
mod tests {
    use ounce_formats::Byml;

    use super::*;
    use crate::fake::{fields, pack};

    #[test]
    fn gear_reads_its_own_file_before_one_it_shares() {
        let power = |n| fields([("BaseAttack", Byml::I32(n))]);
        let gear_pack = pack(
            "FakeLongHook",
            [
                ("HookshotParam/FakeHook.bgyml", power(1)),
                ("HookshotParam/FakeLongHook.bgyml", power(2)),
            ],
        );
        assert_eq!(gear(&gear_pack).unwrap(), (Some(2), vec![]));
        assert_eq!(gear(&pack("FakeHook", [])).unwrap(), (None, vec![]));
    }

    #[test]
    fn an_entry_is_found_by_its_attack_and_read_as_a_hit() {
        let swing = |attack, ty| {
            let carried = Byml::Array(vec![Byml::U32(5)]);
            fields([
                ("AttackType", Byml::U32(attack)),
                ("DamageType", Byml::U32(ty)),
                ("DamageAttributres", carried),
            ])
        };
        let all = Byml::Array(vec![swing(1, 10), swing(2, 20)]);
        let file = fields([("BaseAttackPower", Byml::I32(3)), ("AttackParams", all)]);
        let pack = pack("FakeSword", [("AttackParam/FakeSword.bgyml", file)]);
        let (e, base) = entry(&pack, "FakeSword", 2).unwrap().unwrap();
        let hit = hit_of(&e, Some(base), vec![6]);
        assert_eq!(
            (hit.ty, hit.attributes, hit.power),
            (20, vec![5, 6], Some(3))
        );
        assert_eq!(hit.multiplier, 1.0);
        assert!(entry(&pack, "FakeSword", 9).unwrap().is_none());
    }
}

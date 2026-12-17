//! The Difficulty settings that are data: Link's damage table, and each
//! enemy's health, speed and waits between attacks. Every number is worked
//! out from the dump's, so nothing scales twice. One-Hit KO is the hook's.
//!
//! A file can serve several kinds, each with a copy in its pack. Every copy
//! gets the same edit, a boss's copy of a spawn's file among them.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::{ActorPack, Byml, BymlDoc, ModBuilder, Romfs, files_with_suffix};
use roead::byml::Map;

use crate::enemies::ENEMY;
use crate::known::{Name, actor, field};
use crate::settings::Difficulty;

/// Link's packs, each with a copy of his damage table.
const LINK: [&Name; 3] = [actor::PLAYER_BASE, actor::PLAYER_CHILD, actor::PLAYER_ADULT];

/// Link's damage table, by its path in the pack.
const LINK_HURT: &str = "Life/DamageParameters/Player.game__life__DamageParameters.bgyml";

/// What a dungeon boss's files are named by. Some keep their health in
/// several actors, so all of them stay the game's.
const BOSS: &str = "DungeonBoss";

/// The files of what isn't beaten by its health: scrubs give up, flying
/// pots and false doors break like objects, Meg's copies are illusions, and
/// Dark Link takes Link's own health as the fight starts.
const LEFT: [&Name; 5] = [
    actor::ENEMY_FLYING_POT,
    actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
    actor::ENEMY_MIDDLE_BOSS_POE_MEG_DUMMY,
    actor::ENEMY_SCRUB_DEKU,
    actor::ENEMY_TRICKY_DOOR,
];

/// The waits most enemies share, which Link, horses and bosses read too.
const SHARED: &str = "Default";

/// Writes what `difficulty` changes, nothing at 1x.
pub fn write(builder: &mut ModBuilder, difficulty: Difficulty) -> Result<()> {
    let Difficulty {
        damage,
        health,
        speed,
    } = difficulty;
    let (damage, health, speed) = (damage.factor(), health.factor(), speed.factor());
    if damage != 1.0 {
        change(builder, &LINK.map(|p| &**p), LINK_HURT, |m| hurt(m, damage))?;
    }
    if health == 1.0 && speed == 1.0 {
        return Ok(());
    }
    for (path, packs) in files(builder.romfs())? {
        let packs: Vec<&str> = packs.iter().map(String::as_str).collect();
        let factor = match path.split('/').nth(1) {
            Some("LifeParameters") => health,
            _ => speed,
        };
        if factor != 1.0 {
            change(builder, &packs, &path, |m| scale(m, factor))?;
        }
    }
    Ok(())
}

/// Every enemy file a setting scales, by its path in the packs holding it.
fn files(romfs: &Romfs) -> Result<BTreeMap<String, Vec<String>>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in files_with_suffix(&romfs.root().join("Pack/Actor"), ".pack.zs")? {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let name = file.trim_end_matches(".pack.zs");
        if !name.starts_with(ENEMY) {
            continue;
        }
        for file in ActorPack::load(romfs, name)?.files() {
            if scaled(&file) {
                out.entry(file).or_default().push(name.to_owned());
            }
        }
    }
    Ok(out)
}

/// Whether a setting scales the pack file at `path`.
fn scaled(path: &str) -> bool {
    let mut parts = path.split('/').skip(1);
    let (Some(folder), Some(file)) = (parts.next(), parts.next()) else {
        return false;
    };
    let stem = file.split('.').next().unwrap_or_default();
    ["LifeParameters", "MovementParam", "AttackInterval"].contains(&folder)
        && !stem.contains(BOSS)
        && stem != SHARED
        && !LEFT.iter().any(|l| ***l == *stem)
}

/// Rewrites what `edit` changes of the dump's `param`, in each of `packs`.
/// Whatever else the seed wrote there stays.
fn change(
    builder: &mut ModBuilder,
    packs: &[&str],
    param: &str,
    edit: impl Fn(&mut Map) -> Result<()>,
) -> Result<()> {
    let first = packs.first().context("no pack to edit")?;
    let pack = ActorPack::load(builder.romfs(), first)?;
    let vanilla = Byml::from_binary(pack.raw(param).context("no such param")?)?.into_map()?;
    let mut wanted = vanilla.clone();
    edit(&mut wanted)?;
    wanted.retain(|k, v| vanilla.get(k) != Some(v));
    if wanted.is_empty() {
        return Ok(());
    }
    builder.edit_param(packs, param, |now| {
        let mut doc = BymlDoc::parse(now)?;
        doc.root.as_mut_map()?.extend(wanted.clone());
        Ok(doc.to_binary())
    })
}

/// Link's damage table with every rate `n` times the game's.
fn hurt(table: &mut Map, n: f32) -> Result<()> {
    let outside = table
        .get_mut(&**field::EXTERNAL_DAMAGE_PARAMETERS)
        .context("no outside damage")?;
    let rates = outside
        .as_mut_map()?
        .get_mut(&**field::DAMAGE_RATES)
        .context("no damage rates")?;
    for rate in rates.as_mut_hash_map()?.values_mut() {
        *rate = Byml::Float(rate.as_float()? * n);
    }
    Ok(())
}

/// An enemy file with its numbers scaled by `n`: health and speeds times
/// it, waits divided by it.
fn scale(param: &mut Map, n: f32) -> Result<()> {
    for (key, value) in param.iter_mut() {
        let (by, least) = match key.as_str() {
            "MaxLife" => (n, 1),
            k if k.ends_with("Speed") => (n, 0),
            k if k.contains("Interval") => (1.0 / n, 0),
            _ => continue,
        };
        match value {
            // `round` takes a half up, away from zero.
            Byml::I32(v) => *v = ((*v as f32 * by).round() as i32).max(least),
            Byml::Float(v) => *v *= by,
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::ValueEnum;
    use ounce_formats::pack_file;

    use crate::settings::{DamageMultiplier, EnemyHealth, EnemySpeed};

    /// `param` of `pack` as `dir`'s mod has it, or the dump without one.
    fn built(romfs: &Romfs, dir: &std::path::Path, pack: &str, param: &str) -> Map {
        let data = crate::game::read_built(romfs, dir, &pack_file(pack));
        let pack = ActorPack::from_bytes(pack, data).unwrap();
        Byml::from_binary(pack.raw(param).unwrap())
            .unwrap()
            .into_map()
            .unwrap()
    }

    fn vanilla(romfs: &Romfs, pack: &str, param: &str) -> Map {
        let pack = ActorPack::load(romfs, pack).unwrap();
        Byml::from_binary(pack.raw(param).unwrap())
            .unwrap()
            .into_map()
            .unwrap()
    }

    #[test]
    fn vanilla_and_one_hit_ko_write_no_pack() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for damage in [DamageMultiplier::One, DamageMultiplier::OneHitKo] {
            let dir = scratch::dir("zootr-difficulty-off");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            let picked = Difficulty {
                damage,
                ..Default::default()
            };
            write(&mut builder, picked).unwrap();
            assert_eq!(builder.written().len(), 0, "{damage:?}");
        }
    }

    #[test]
    fn link_s_rates_scale_in_every_pack_and_nothing_else_does() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for damage in DamageMultiplier::value_variants() {
            if damage.factor() == 1.0 {
                continue;
            }
            let dir = scratch::dir("zootr-difficulty-damage");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            let picked = Difficulty {
                damage: *damage,
                ..Default::default()
            };
            write(&mut builder, picked).unwrap();
            builder.finish().unwrap();
            for pack in LINK {
                let was = vanilla(&romfs, pack, LINK_HURT);
                let mut now = built(&romfs, &dir, pack, LINK_HURT);
                assert_ne!(now, was, "{pack} {damage:?}");
                hurt(&mut now, 1.0 / damage.factor()).unwrap();
                assert_eq!(now, was, "{pack} {damage:?}");
            }
        }
    }

    fn life(n: i32) -> Map {
        Map::from_iter([("MaxLife".into(), Byml::I32(n))])
    }

    #[test]
    fn health_rounds_to_the_nearest_and_never_to_nothing() {
        let at = |n, factor| {
            let mut param = life(n);
            scale(&mut param, factor).unwrap();
            param
        };
        assert_eq!(at(9, 0.5), life(5));
        assert_eq!(at(18, 0.5), life(9));
        assert_eq!(at(1, 0.5), life(1));
        assert_eq!(at(18, 4.0), life(72));
    }

    #[test]
    fn bosses_and_what_health_doesn_t_beat_stay_the_game_s() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = files(&romfs).unwrap();
        let has = |name: &str| {
            (all.keys()).any(|p| p.contains("LifeParameters") && p.contains(&format!("/{name}.")))
        };
        for kind in [actor::ENEMY_STALFOS, actor::ENEMY_SKULLTULA_GOLD] {
            assert!(has(kind), "{kind}");
        }
        for kind in LEFT.iter().chain(&[actor::ENEMY_DUNGEON_BOSS_GOHMA]) {
            assert!(!has(kind), "{kind}");
        }
        assert!(all.keys().all(|p| !p.contains("/Default.")));
        // Every copy is the same file, so one set of numbers fits them all.
        for (path, packs) in &all {
            let first = vanilla(&romfs, &packs[0], path);
            for pack in packs {
                assert_eq!(vanilla(&romfs, pack, path), first, "{pack} {path}");
            }
        }
    }

    #[test]
    fn enemies_scale_once_and_beside_the_day_skulltulas() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-difficulty-enemies");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        crate::day_skulltulas::write(&romfs, &mut builder).unwrap();
        let gold = pack_file(actor::ENEMY_SKULLTULA_GOLD);
        let awake = ActorPack::from_bytes("day", builder.read(&gold).unwrap()).unwrap();
        let picked = Difficulty {
            health: EnemyHealth::Four,
            speed: EnemySpeed::Two,
            ..Default::default()
        };
        // Twice: the second write starts from the dump's numbers too.
        write(&mut builder, picked).unwrap();
        write(&mut builder, picked).unwrap();
        builder.finish().unwrap();
        for (path, packs) in files(&romfs).unwrap() {
            let n = match path.contains("LifeParameters") {
                true => 4.0,
                false => 2.0,
            };
            let mut want = vanilla(&romfs, &packs[0], &path);
            scale(&mut want, n).unwrap();
            for pack in &packs {
                assert_eq!(built(&romfs, &dir, pack, &path), want, "{pack} {path}");
            }
        }
        let data = crate::game::read_built(&romfs, &dir, &gold);
        let both = ActorPack::from_bytes("both", data).unwrap();
        for file in awake.files().iter().filter(|f| !scaled(f)) {
            assert_eq!(both.raw(file), awake.raw(file), "{file}");
        }
    }
}
